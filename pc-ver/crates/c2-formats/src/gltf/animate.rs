//! Animated `.glb` baking into [`Car`] vertex animations.
//!
//! Supports glTF 2.0 node hierarchy (`translation`, `rotation`, `scale`, or
//! `matrix`), skeletal skinning (`skin`, `joints`, `inverseBindMatrices`,
//! `JOINTS_0`, `WEIGHTS_0`), morph targets (`primitive.targets` `POSITION`
//! deltas, `mesh.weights`, node `weights`, animation `weights` channel), and
//! rigid node animations.
//!
//! Channels support `LINEAR`, `STEP`, and `CUBICSPLINE` (value component)
//! interpolation. Quaternions interpolate with normalized slerp.

use super::accessors::{floats, floats_any, indices, item, joints4, uint, view_bytes, weights4};
use super::bad;
use super::convert::{
    car_from_glb_hd, mul, nums, primitive_image, Mat, Options, IDENTITY, MAX_DEPTH, MAX_NODES,
};
use super::image::decode_png;
use super::parse::parse_glb;
use crate::car::{Animation, Car, ANIFX_SLOTS};
use crate::error::FormatError;
use crate::hd_skin::{bucket_side, resample_square, HdSkin};
use crate::limits::{MAX_GLTF_FACES, MAX_GLTF_VERTICES};
use crate::mobile::car_texture;
use crate::model::{Face, Mesh, Vertex, TEXTURE_WIDTH};
use serde_json::Value;

const MAX_JOINTS: usize = 1024;
const MAX_KEYFRAMES: usize = 100_000;
const MAX_MORPH_TARGETS: usize = 64;
const MAX_ANIMS: usize = ANIFX_SLOTS;

/// Settings for baking animated `.glb` clips into `.CAR` vertex animations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BakeOptions {
    /// Multiplier from glTF metres to model units, applied before the `z` flip.
    pub scale: f32,
    /// Keyframes per second when sampling glTF animations (clamped to `1..=60`).
    pub fps: u32,
    /// Maximum frames baked per animation clip (clamped to `1..=512`).
    pub max_frames_per_anim: usize,
    /// Maximum number of animation clips to bake (capped at `64`).
    pub max_anims: usize,
}

impl Default for BakeOptions {
    fn default() -> Self {
        Self {
            scale: 1.0,
            fps: 15,
            max_frames_per_anim: 120,
            max_anims: 64,
        }
    }
}

#[derive(Clone, Copy)]
struct Trs {
    t: [f32; 3],
    r: [f32; 4],
    s: [f32; 3],
}

impl Default for Trs {
    fn default() -> Self {
        Self {
            t: [0.0; 3],
            r: [0.0, 0.0, 0.0, 1.0],
            s: [1.0; 3],
        }
    }
}

impl Trs {
    fn to_mat(self) -> Mat {
        let [x, y, z, w] = norm_quat(self.r);
        let s = self.s;
        let t = self.t;
        #[rustfmt::skip]
        let m = [
            (1.0 - 2.0 * (y * y + z * z)) * s[0], (2.0 * (x * y + z * w)) * s[0], (2.0 * (x * z - y * w)) * s[0], 0.0,
            (2.0 * (x * y - z * w)) * s[1], (1.0 - 2.0 * (x * x + z * z)) * s[1], (2.0 * (y * z + x * w)) * s[1], 0.0,
            (2.0 * (x * z + y * w)) * s[2], (2.0 * (y * z - x * w)) * s[2], (1.0 - 2.0 * (x * x + y * y)) * s[2], 0.0,
            t[0], t[1], t[2], 1.0,
        ];
        m
    }
}

fn norm_quat(q: [f32; 4]) -> [f32; 4] {
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if n > 1e-6 {
        q.map(|c| c / n)
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

fn slerp(a: [f32; 4], b: [f32; 4], u: f32) -> [f32; 4] {
    let a = norm_quat(a);
    let mut b = norm_quat(b);
    let mut dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if dot < 0.0 {
        b = b.map(|c| -c);
        dot = -dot;
    }
    let dot = dot.clamp(-1.0, 1.0);
    if dot > 0.9995 {
        return norm_quat([
            a[0] + (b[0] - a[0]) * u,
            a[1] + (b[1] - a[1]) * u,
            a[2] + (b[2] - a[2]) * u,
            a[3] + (b[3] - a[3]) * u,
        ]);
    }
    let theta = dot.acos();
    let sin_theta = theta.sin();
    if sin_theta.abs() < 1e-6 {
        return a;
    }
    let w0 = ((1.0 - u) * theta).sin() / sin_theta;
    let w1 = (u * theta).sin() / sin_theta;
    norm_quat([
        a[0] * w0 + b[0] * w1,
        a[1] * w0 + b[1] * w1,
        a[2] * w0 + b[2] * w1,
        a[3] * w0 + b[3] * w1,
    ])
}

struct NodeRest {
    matrix: Option<Mat>,
    trs: Trs,
    parent: Option<usize>,
    children: Vec<usize>,
    mesh: Option<usize>,
    skin: Option<usize>,
    weights: Option<Vec<f32>>,
}

struct SkinData {
    joints: Vec<usize>,
    inverse_bind: Vec<Mat>,
}

struct PrimPart {
    node: usize,
    skin: Option<usize>,
    base_pos: Vec<[f32; 3]>,
    morph_deltas: Vec<Vec<[f32; 3]>>,
    default_weights: Vec<f32>,
    joints: Vec<[u16; 4]>,
    weights: Vec<[f32; 4]>,
    vert_start: usize,
}

#[derive(Clone, Copy)]
enum Interp {
    Linear,
    Step,
    CubicSpline,
}

enum ChannelValues {
    Translation(Vec<[f32; 3]>),
    Rotation(Vec<[f32; 4]>),
    Scale(Vec<[f32; 3]>),
    Weights(Vec<Vec<f32>>),
}

struct Channel {
    node: usize,
    times: Vec<f32>,
    interp: Interp,
    values: ChannelValues,
}

fn parse_nodes(doc: &Value) -> Result<(Vec<NodeRest>, Vec<usize>), FormatError> {
    let arr = doc
        .get("nodes")
        .and_then(Value::as_array)
        .ok_or_else(|| bad(0, "nodes", "the file has no nodes"))?;
    if arr.len() > MAX_NODES {
        return Err(bad(0, "nodes", "too many nodes"));
    }
    let err = || bad(0, "node", "transform is not a list of finite numbers");
    let mut nodes = Vec::with_capacity(arr.len());
    for node in arr {
        let matrix = if node.get("matrix").is_some() {
            Some(nums::<16>(node.get("matrix")).ok_or_else(err)?)
        } else {
            None
        };
        let t = match node.get("translation") {
            Some(_) => nums::<3>(node.get("translation")).ok_or_else(err)?,
            None => [0.0; 3],
        };
        let r = match node.get("rotation") {
            Some(_) => nums::<4>(node.get("rotation")).ok_or_else(err)?,
            None => [0.0, 0.0, 0.0, 1.0],
        };
        let s = match node.get("scale") {
            Some(_) => nums::<3>(node.get("scale")).ok_or_else(err)?,
            None => [1.0; 3],
        };
        let mut children = Vec::new();
        for c in node
            .get("children")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let ci = c
                .as_u64()
                .and_then(|v| usize::try_from(v).ok())
                .filter(|&v| v < arr.len())
                .ok_or_else(|| bad(0, "node.children", "bad child index"))?;
            children.push(ci);
        }
        let weights = match node.get("weights").and_then(Value::as_array) {
            Some(w) if w.len() <= MAX_MORPH_TARGETS => {
                let mut out = Vec::with_capacity(w.len());
                for v in w {
                    let f = v
                        .as_f64()
                        .filter(|f| f.is_finite())
                        .ok_or_else(|| bad(0, "node.weights", "weight is not finite"))?;
                    out.push(f as f32);
                }
                Some(out)
            }
            Some(_) => return Err(bad(0, "node.weights", "too many morph weights")),
            None => None,
        };
        nodes.push(NodeRest {
            matrix,
            trs: Trs { t, r, s },
            parent: None,
            children,
            mesh: uint(node, "mesh"),
            skin: uint(node, "skin"),
            weights,
        });
    }

    // Determine scene roots and validate hierarchy (no cycles, bounded depth).
    let roots: Vec<usize> = match doc.get("scenes").and_then(Value::as_array) {
        Some(scenes) if !scenes.is_empty() => {
            let s = item(doc, "scenes", uint(doc, "scene").unwrap_or(0))?;
            s.get("nodes")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|n| n.as_u64().and_then(|v| usize::try_from(v).ok()))
                        .collect()
                })
                .unwrap_or_default()
        }
        _ => {
            let mut is_child = vec![false; nodes.len()];
            for n in &nodes {
                for &c in &n.children {
                    if let Some(f) = is_child.get_mut(c) {
                        *f = true;
                    }
                }
            }
            (0..nodes.len()).filter(|&i| !is_child[i]).collect()
        }
    };

    let mut order = Vec::with_capacity(nodes.len());
    let mut visited = vec![false; nodes.len()];
    let mut stack: Vec<(usize, Option<usize>, usize)> =
        roots.iter().rev().map(|&r| (r, None, 0)).collect();
    while let Some((ni, parent, depth)) = stack.pop() {
        if ni >= nodes.len() {
            return Err(bad(0, "scenes.nodes", "node index out of range"));
        }
        if depth > MAX_DEPTH || order.len() >= MAX_NODES {
            return Err(bad(0, "nodes", "the node tree is too large or deep"));
        }
        if visited[ni] {
            return Err(bad(0, "nodes", "node hierarchy contains a cycle"));
        }
        visited[ni] = true;
        nodes[ni].parent = parent;
        order.push(ni);
        for &c in nodes[ni].children.iter().rev() {
            stack.push((c, Some(ni), depth + 1));
        }
    }

    Ok((nodes, order))
}

fn parse_skin(
    doc: &Value,
    bin: &[u8],
    skin_idx: usize,
    node_count: usize,
) -> Result<SkinData, FormatError> {
    let skin = item(doc, "skins", skin_idx)?;
    let joints_arr = skin
        .get("joints")
        .and_then(Value::as_array)
        .ok_or_else(|| bad(0, "skin.joints", "skin has no joints"))?;
    if joints_arr.is_empty() || joints_arr.len() > MAX_JOINTS {
        return Err(bad(0, "skin.joints", "invalid joint count"));
    }
    let mut joints = Vec::with_capacity(joints_arr.len());
    for j in joints_arr {
        let ni = j
            .as_u64()
            .and_then(|v| usize::try_from(v).ok())
            .filter(|&v| v < node_count)
            .ok_or_else(|| bad(0, "skin.joints", "joint node index out of range"))?;
        joints.push(ni);
    }
    let inverse_bind = match uint(skin, "inverseBindMatrices") {
        Some(acc) => {
            let raw = floats_any(doc, bin, acc, 16, MAX_JOINTS, "skin.inverseBindMatrices")?;
            if raw.len() != joints.len() * 16 {
                return Err(bad(
                    0,
                    "skin.inverseBindMatrices",
                    "matrix count does not match joint count",
                ));
            }
            raw.as_chunks::<16>().0.to_vec()
        }
        None => vec![IDENTITY; joints.len()],
    };
    Ok(SkinData {
        joints,
        inverse_bind,
    })
}

fn sample_keyframe(times: &[f32], t: f32) -> (usize, usize, f32) {
    if times.len() <= 1 || t <= times[0] {
        return (0, 0, 0.0);
    }
    let last = times.len() - 1;
    if t >= times[last] {
        return (last, last, 0.0);
    }
    let pos = times.partition_point(|&tk| tk <= t);
    let i0 = pos.saturating_sub(1);
    let i1 = pos.min(last);
    let dt = times[i1] - times[i0];
    let u = if dt > 1e-8 {
        ((t - times[i0]) / dt).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (i0, i1, u)
}

fn sample_vec3(vals: &[[f32; 3]], times: &[f32], interp: Interp, t: f32) -> [f32; 3] {
    let (i0, i1, u) = sample_keyframe(times, t);
    match interp {
        Interp::Step => vals[i0],
        Interp::Linear | Interp::CubicSpline => [
            vals[i0][0] + (vals[i1][0] - vals[i0][0]) * u,
            vals[i0][1] + (vals[i1][1] - vals[i0][1]) * u,
            vals[i0][2] + (vals[i1][2] - vals[i0][2]) * u,
        ],
    }
}

fn sample_quat(vals: &[[f32; 4]], times: &[f32], interp: Interp, t: f32) -> [f32; 4] {
    let (i0, i1, u) = sample_keyframe(times, t);
    match interp {
        Interp::Step => norm_quat(vals[i0]),
        Interp::Linear | Interp::CubicSpline => slerp(vals[i0], vals[i1], u),
    }
}

fn sample_weights(vals: &[Vec<f32>], times: &[f32], interp: Interp, t: f32, out: &mut [f32]) {
    let (i0, i1, u) = sample_keyframe(times, t);
    let a = &vals[i0];
    let b = &vals[i1];
    match interp {
        Interp::Step => {
            for (d, &s) in out.iter_mut().zip(a) {
                *d = s;
            }
        }
        Interp::Linear | Interp::CubicSpline => {
            for ((d, &va), &vb) in out.iter_mut().zip(a).zip(b) {
                *d = va + (vb - va) * u;
            }
        }
    }
}

fn parse_animation_channels(
    doc: &Value,
    bin: &[u8],
    anim: &Value,
    nodes: &[NodeRest],
    node_target_counts: &[usize],
) -> Result<(Vec<Channel>, f32), FormatError> {
    let samplers = anim
        .get("samplers")
        .and_then(Value::as_array)
        .ok_or_else(|| bad(0, "animation.samplers", "animation has no samplers"))?;
    let channels_arr = anim
        .get("channels")
        .and_then(Value::as_array)
        .ok_or_else(|| bad(0, "animation.channels", "animation has no channels"))?;

    let mut channels = Vec::with_capacity(channels_arr.len());
    let mut duration = 0.0f32;

    for ch in channels_arr {
        let Some(target) = ch.get("target") else {
            continue;
        };
        let Some(node) = uint(target, "node") else {
            continue;
        };
        if node >= nodes.len() {
            return Err(bad(0, "animation.target.node", "node index out of range"));
        }
        let path = target.get("path").and_then(Value::as_str).unwrap_or("");
        let sampler_idx = uint(ch, "sampler")
            .filter(|&i| i < samplers.len())
            .ok_or_else(|| bad(0, "animation.channel.sampler", "sampler index out of range"))?;
        let sampler = &samplers[sampler_idx];
        let interp = match sampler
            .get("interpolation")
            .and_then(Value::as_str)
            .unwrap_or("LINEAR")
        {
            "LINEAR" => Interp::Linear,
            "STEP" => Interp::Step,
            "CUBICSPLINE" => Interp::CubicSpline,
            other => {
                return Err(bad(
                    0,
                    "animation.sampler.interpolation",
                    format!("interpolation {other:?} is not supported"),
                ))
            }
        };
        let input_acc = uint(sampler, "input")
            .ok_or_else(|| bad(0, "animation.sampler.input", "no input accessor"))?;
        let output_acc = uint(sampler, "output")
            .ok_or_else(|| bad(0, "animation.sampler.output", "no output accessor"))?;
        let times = floats_any(doc, bin, input_acc, 1, MAX_KEYFRAMES, "animation.input")?;
        if times.is_empty() {
            continue;
        }
        let Some(&last_t) = times.last() else {
            continue;
        };
        if last_t > duration {
            duration = last_t;
        }
        let is_cubic = matches!(interp, Interp::CubicSpline);
        let keys = times.len();
        let values = match path {
            "translation" => {
                let expected = if is_cubic { keys * 3 } else { keys };
                let raw = floats_any(doc, bin, output_acc, 3, expected, "animation.translation")?;
                let chunks = raw.as_chunks::<3>().0;
                if chunks.len() != expected {
                    return Err(bad(0, "animation.translation", "output count mismatch"));
                }
                let v = if is_cubic {
                    chunks.as_chunks::<3>().0.iter().map(|c| c[1]).collect()
                } else {
                    chunks.to_vec()
                };
                ChannelValues::Translation(v)
            }
            "rotation" => {
                let expected = if is_cubic { keys * 3 } else { keys };
                let raw = floats_any(doc, bin, output_acc, 4, expected, "animation.rotation")?;
                let chunks = raw.as_chunks::<4>().0;
                if chunks.len() != expected {
                    return Err(bad(0, "animation.rotation", "output count mismatch"));
                }
                let v = if is_cubic {
                    chunks
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .map(|c| norm_quat(c[1]))
                        .collect()
                } else {
                    chunks.iter().copied().map(norm_quat).collect()
                };
                ChannelValues::Rotation(v)
            }
            "scale" => {
                let expected = if is_cubic { keys * 3 } else { keys };
                let raw = floats_any(doc, bin, output_acc, 3, expected, "animation.scale")?;
                let chunks = raw.as_chunks::<3>().0;
                if chunks.len() != expected {
                    return Err(bad(0, "animation.scale", "output count mismatch"));
                }
                let v = if is_cubic {
                    chunks.as_chunks::<3>().0.iter().map(|c| c[1]).collect()
                } else {
                    chunks.to_vec()
                };
                ChannelValues::Scale(v)
            }
            "weights" => {
                let n_targets = node_target_counts[node];
                if n_targets == 0 {
                    continue;
                }
                let per_key = if is_cubic { n_targets * 3 } else { n_targets };
                let expected = keys
                    .checked_mul(per_key)
                    .ok_or_else(|| bad(0, "animation.weights", "weight count overflow"))?;
                let raw = floats_any(doc, bin, output_acc, 1, expected, "animation.weights")?;
                if raw.len() != expected {
                    return Err(bad(0, "animation.weights", "output count mismatch"));
                }
                let mut v = Vec::with_capacity(keys);
                for k in 0..keys {
                    let base = k * per_key + if is_cubic { n_targets } else { 0 };
                    v.push(raw[base..base + n_targets].to_vec());
                }
                ChannelValues::Weights(v)
            }
            _ => continue,
        };
        channels.push(Channel {
            node,
            times,
            interp,
            values,
        });
    }

    Ok((channels, duration.max(0.0)))
}

fn eval_globals(
    nodes: &[NodeRest],
    order: &[usize],
    trs_state: &[Trs],
    animated_trs: &[bool],
    globals: &mut [Mat],
) {
    for &ni in order {
        let local = if animated_trs[ni] {
            trs_state[ni].to_mat()
        } else if let Some(m) = nodes[ni].matrix {
            m
        } else {
            nodes[ni].trs.to_mat()
        };
        globals[ni] = match nodes[ni].parent {
            Some(p) => mul(&globals[p], &local),
            None => local,
        };
    }
}

fn eval_pose(
    parts: &[PrimPart],
    skins: &[Option<SkinData>],
    globals: &[Mat],
    node_weights: &[Vec<f32>],
    joint_buf: &mut [Mat],
    scale: f32,
    out: &mut [[f32; 3]],
) {
    for part in parts {
        let weights = node_weights
            .get(part.node)
            .filter(|w| !w.is_empty())
            .map_or(part.default_weights.as_slice(), Vec::as_slice);
        let skinned = part
            .skin
            .and_then(|si| skins.get(si).and_then(Option::as_ref))
            .filter(|_| !part.joints.is_empty() && part.joints.len() == part.weights.len());

        if let Some(skin) = skinned {
            for (k, (&ji, inv)) in skin.joints.iter().zip(&skin.inverse_bind).enumerate() {
                joint_buf[k] = mul(&globals[ji], inv);
            }
        }
        let rigid_m = &globals[part.node];

        for (vi, &base) in part.base_pos.iter().enumerate() {
            let mut p = base;
            for (ti, delta) in part.morph_deltas.iter().enumerate() {
                let w = weights.get(ti).copied().unwrap_or(0.0);
                if w != 0.0 {
                    p[0] += delta[vi][0] * w;
                    p[1] += delta[vi][1] * w;
                    p[2] += delta[vi][2] * w;
                }
            }
            let world = if skinned.is_some() {
                let jt = part.joints[vi];
                let wt = part.weights[vi];
                let mut acc = [0.0f32; 3];
                for k in 0..4 {
                    let w = wt[k];
                    if w == 0.0 {
                        continue;
                    }
                    let m = &joint_buf[usize::from(jt[k])];
                    acc[0] += (m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12]) * w;
                    acc[1] += (m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13]) * w;
                    acc[2] += (m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14]) * w;
                }
                acc
            } else {
                [
                    rigid_m[0] * p[0] + rigid_m[4] * p[1] + rigid_m[8] * p[2] + rigid_m[12],
                    rigid_m[1] * p[0] + rigid_m[5] * p[1] + rigid_m[9] * p[2] + rigid_m[13],
                    rigid_m[2] * p[0] + rigid_m[6] * p[1] + rigid_m[10] * p[2] + rigid_m[14],
                ]
            };
            out[part.vert_start + vi] = [world[0] * scale, world[1] * scale, -(world[2] * scale)];
        }
    }
}

fn quantize_i16(v: f32) -> Result<i16, FormatError> {
    if !v.is_finite() {
        return Err(bad(0, "animation", "baked vertex coordinate is not finite"));
    }
    let q = (v * 8.0).round();
    if q < f32::from(i16::MIN) || q > f32::from(i16::MAX) {
        return Err(bad(
            0,
            "animation",
            format!("baked vertex coordinate {v} overflows i16 range"),
        ));
    }
    Ok(q as i16)
}

/// Converts an animated `.glb` into a [`Car`] with baked vertex animations.
pub fn car_from_glb_animated(data: &[u8], opts: &BakeOptions) -> Result<Car, FormatError> {
    car_from_glb_animated_hd(data, opts).map(|(car, _)| car)
}

/// [`car_from_glb_animated`], also keeping an [`HdSkin`] when the embedded PNG
/// is larger than 256 pixels on either side.
///
/// If the `.glb` has no `animations`, delegates directly to
/// [`car_from_glb_hd`] and returns a rest-pose [`Car`] with 0 animations.
pub fn car_from_glb_animated_hd(
    data: &[u8],
    opts: &BakeOptions,
) -> Result<(Car, Option<HdSkin>), FormatError> {
    let glb = parse_glb(data)?;
    let (doc, bin) = (&glb.json, glb.bin);
    if let Some(req) = doc.get("extensionsRequired").and_then(Value::as_array) {
        if let Some(name) = req.first() {
            return Err(bad(
                0,
                "extensionsRequired",
                format!("extension {name} is not supported"),
            ));
        }
    }
    if !opts.scale.is_finite() || opts.scale == 0.0 {
        return Err(bad(0, "options.scale", "scale must be finite and not zero"));
    }
    let anims_opt = doc
        .get("animations")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty());
    let Some(anims_arr) = anims_opt else {
        return car_from_glb_hd(data, &Options { scale: opts.scale });
    };

    let fps = opts.fps.clamp(1, 60);
    let max_frames = opts.max_frames_per_anim.clamp(1, 512);
    let max_anims = opts.max_anims.min(MAX_ANIMS);

    let (nodes, order) = parse_nodes(doc)?;
    let mut skins: Vec<Option<SkinData>> = Vec::new();
    let mut max_skin_joints = 0usize;
    let mut parts: Vec<PrimPart> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut tris: Vec<[usize; 3]> = Vec::new();
    let mut image: Option<usize> = None;
    let mut total_verts = 0usize;
    let mut node_target_counts = vec![0usize; nodes.len()];

    for &ni in &order {
        let Some(mesh_i) = nodes[ni].mesh else {
            continue;
        };
        let skin_i = nodes[ni].skin;
        if let Some(si) = skin_i {
            if si >= skins.len() {
                skins.resize_with(si + 1, || None);
            }
            if skins[si].is_none() {
                let s = parse_skin(doc, bin, si, nodes.len())?;
                max_skin_joints = max_skin_joints.max(s.joints.len());
                skins[si] = Some(s);
            }
        }
        let mesh = item(doc, "meshes", mesh_i)?;
        let mesh_weights: Vec<f32> = match mesh.get("weights").and_then(Value::as_array) {
            Some(w) if w.len() <= MAX_MORPH_TARGETS => w
                .iter()
                .map(|v| v.as_f64().filter(|f| f.is_finite()).unwrap_or(0.0) as f32)
                .collect(),
            _ => Vec::new(),
        };
        for prim in mesh
            .get("primitives")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if uint(prim, "mode").unwrap_or(4) != 4 {
                return Err(bad(
                    0,
                    "primitive.mode",
                    "only triangle lists are supported",
                ));
            }
            let attrs = prim.get("attributes");
            let attr = |n: &str| attrs.and_then(|a| uint(a, n));
            let pos_i = attr("POSITION").ok_or_else(|| bad(0, "primitive", "no POSITION"))?;
            let uv_i = attr("TEXCOORD_0").ok_or_else(|| bad(0, "primitive", "no TEXCOORD_0"))?;
            let room = MAX_GLTF_VERTICES - total_verts;
            let pos = floats(doc, bin, pos_i, 3, room, "primitive.POSITION")?;
            let uv = floats(doc, bin, uv_i, 2, room, "primitive.TEXCOORD_0")?;
            let n = pos.len() / 3;
            if uv.len() / 2 != n {
                return Err(bad(0, "primitive", "POSITION and TEXCOORD_0 counts differ"));
            }
            let img = primitive_image(doc, bin, prim)?;
            if *image.get_or_insert(img) != img {
                return Err(bad(
                    0,
                    "primitive",
                    "more than one texture is not supported",
                ));
            }
            let idx: Vec<u32> = match uint(prim, "indices") {
                Some(i) => indices(doc, bin, i, MAX_GLTF_FACES * 3)?,
                None => (0..n as u32).collect(),
            };
            if !idx.len().is_multiple_of(3) {
                return Err(bad(0, "primitive.indices", "count is not a multiple of 3"));
            }
            if tris.len() + idx.len() / 3 > MAX_GLTF_FACES {
                return Err(bad(0, "primitive", "the model has too many triangles"));
            }

            let mut morph_deltas = Vec::new();
            if let Some(targets) = prim.get("targets").and_then(Value::as_array) {
                if targets.len() > MAX_MORPH_TARGETS {
                    return Err(bad(0, "primitive.targets", "too many morph targets"));
                }
                for target in targets {
                    let delta = match uint(target, "POSITION") {
                        Some(ti) => {
                            let d = floats(doc, bin, ti, 3, n, "target.POSITION")?;
                            if d.len() / 3 != n {
                                return Err(bad(
                                    0,
                                    "target.POSITION",
                                    "morph target count does not match POSITION",
                                ));
                            }
                            d.as_chunks::<3>().0.to_vec()
                        }
                        None => vec![[0.0; 3]; n],
                    };
                    morph_deltas.push(delta);
                }
            }
            node_target_counts[ni] = node_target_counts[ni].max(morph_deltas.len());
            let default_weights = nodes[ni]
                .weights
                .clone()
                .unwrap_or_else(|| mesh_weights.clone());

            let (joints, weights) = match (skin_i, attr("JOINTS_0"), attr("WEIGHTS_0")) {
                (Some(si), Some(ji), Some(wi)) => {
                    let j = joints4(doc, bin, ji, n, "primitive.JOINTS_0")?;
                    let w = weights4(doc, bin, wi, n, "primitive.WEIGHTS_0")?;
                    if j.len() != n || w.len() != n {
                        return Err(bad(
                            0,
                            "primitive",
                            "JOINTS_0/WEIGHTS_0 counts do not match POSITION",
                        ));
                    }
                    let jcount = skins[si].as_ref().map_or(0, |s| s.joints.len());
                    for jt in &j {
                        for &id in jt {
                            if usize::from(id) >= jcount {
                                return Err(bad(
                                    0,
                                    "primitive.JOINTS_0",
                                    format!("joint index {id} is out of range"),
                                ));
                            }
                        }
                    }
                    (j, w)
                }
                _ => (Vec::new(), Vec::new()),
            };

            let vert_start = total_verts;
            total_verts += n;
            uvs.extend(uv.as_chunks::<2>().0.iter().copied());
            for t in idx.as_chunks::<3>().0 {
                let mut f = [0usize; 3];
                for (d, &s) in f.iter_mut().zip(t) {
                    if s as usize >= n {
                        return Err(bad(
                            0,
                            "primitive.indices",
                            format!("index {s} is past {n} vertices"),
                        ));
                    }
                    *d = vert_start + s as usize;
                }
                tris.push([f[0], f[2], f[1]]);
            }
            parts.push(PrimPart {
                node: ni,
                skin: skin_i,
                base_pos: pos.as_chunks::<3>().0.to_vec(),
                morph_deltas,
                default_weights,
                joints,
                weights,
                vert_start,
            });
        }
    }

    let image = image.ok_or_else(|| bad(0, "meshes", "the file has no triangles"))?;
    let img_json = item(doc, "images", image)?;
    let view = uint(img_json, "bufferView").unwrap_or(usize::MAX);
    let (off, len, _) = view_bytes(doc, bin, view)?;
    let rgba = decode_png(&bin[off..off + len])?;
    let texture = car_texture(&rgba)?;
    let rows = texture.len() / TEXTURE_WIDTH;
    let texel = |t: [f32; 2]| {
        let u = (t[0] * TEXTURE_WIDTH as f32)
            .floor()
            .clamp(0.0, (TEXTURE_WIDTH - 1) as f32);
        let v = (t[1] * rows as f32)
            .floor()
            .clamp(0.0, rows.saturating_sub(1) as f32);
        (u as i32, v as i32)
    };
    let faces = tris
        .iter()
        .map(|t| {
            let c = t.map(|i| texel(uvs[i]));
            Face {
                v: t.map(|i| i as i32),
                tu: c.map(|p| p.0),
                tv: c.map(|p| p.1),
                flags: 0,
                dmask: 0,
                distant: 0,
                next: 0,
                group: 0,
                reserved: [0; 12],
            }
        })
        .collect();

    // Evaluate rest pose.
    let mut trs_state: Vec<Trs> = nodes.iter().map(|n| n.trs).collect();
    let mut animated_trs = vec![false; nodes.len()];
    let mut globals = vec![IDENTITY; nodes.len()];
    let mut joint_buf = vec![IDENTITY; max_skin_joints];
    let mut node_weights: Vec<Vec<f32>> = vec![Vec::new(); nodes.len()];
    for part in &parts {
        if node_weights[part.node].is_empty() && !part.default_weights.is_empty() {
            node_weights[part.node] = part.default_weights.clone();
        }
    }
    eval_globals(&nodes, &order, &trs_state, &animated_trs, &mut globals);
    let mut pose_buf = vec![[0.0f32; 3]; total_verts];
    eval_pose(
        &parts,
        &skins,
        &globals,
        &node_weights,
        &mut joint_buf,
        opts.scale,
        &mut pose_buf,
    );
    let vertices: Vec<Vertex> = pose_buf
        .iter()
        .map(|p| Vertex {
            x: p[0],
            y: p[1],
            z: p[2],
            owner: 0,
            hide: 0,
        })
        .collect();

    // Bake animations.
    let mut animations = Vec::new();
    for (ai, anim) in anims_arr.iter().take(max_anims).enumerate() {
        let (channels, duration) =
            parse_animation_channels(doc, bin, anim, &nodes, &node_target_counts)?;
        let frames = if duration <= 0.0 {
            1
        } else {
            ((duration * fps as f32).round() as usize + 1).clamp(1, max_frames)
        };
        let cap = frames
            .checked_mul(total_verts)
            .and_then(|v| v.checked_mul(3))
            .ok_or_else(|| bad(0, "animation", "baked frame buffer size overflow"))?;
        let mut data = Vec::with_capacity(cap);

        for fi in 0..frames {
            let t = if frames <= 1 {
                0.0
            } else {
                (fi as f32 * duration) / (frames - 1) as f32
            };
            // Reset to rest state for this frame.
            for (dst, n) in trs_state.iter_mut().zip(&nodes) {
                *dst = n.trs;
            }
            animated_trs.fill(false);
            for w in &mut node_weights {
                w.clear();
            }
            for part in &parts {
                if node_weights[part.node].is_empty() && !part.default_weights.is_empty() {
                    node_weights[part.node] = part.default_weights.clone();
                }
            }
            for ch in &channels {
                match &ch.values {
                    ChannelValues::Translation(v) => {
                        trs_state[ch.node].t = sample_vec3(v, &ch.times, ch.interp, t);
                        animated_trs[ch.node] = true;
                    }
                    ChannelValues::Rotation(v) => {
                        trs_state[ch.node].r = sample_quat(v, &ch.times, ch.interp, t);
                        animated_trs[ch.node] = true;
                    }
                    ChannelValues::Scale(v) => {
                        trs_state[ch.node].s = sample_vec3(v, &ch.times, ch.interp, t);
                        animated_trs[ch.node] = true;
                    }
                    ChannelValues::Weights(v) => {
                        let n_t = node_target_counts[ch.node];
                        if node_weights[ch.node].len() < n_t {
                            node_weights[ch.node].resize(n_t, 0.0);
                        }
                        sample_weights(
                            v,
                            &ch.times,
                            ch.interp,
                            t,
                            &mut node_weights[ch.node][..n_t],
                        );
                    }
                }
            }
            eval_globals(&nodes, &order, &trs_state, &animated_trs, &mut globals);
            eval_pose(
                &parts,
                &skins,
                &globals,
                &node_weights,
                &mut joint_buf,
                opts.scale,
                &mut pose_buf,
            );
            for p in &pose_buf {
                data.push(quantize_i16(p[0])?);
                data.push(quantize_i16(p[1])?);
                data.push(quantize_i16(p[2])?);
            }
        }

        let mut anim_name = [0u8; 32];
        let label = anim
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty());
        let fallback = format!("anim_{ai}");
        let name_bytes = label.unwrap_or(&fallback).as_bytes();
        let copy_len = name_bytes.len().min(31);
        anim_name[..copy_len].copy_from_slice(&name_bytes[..copy_len]);
        animations.push(Animation {
            name_raw: anim_name,
            kps: fps as i32,
            frames,
            data,
        });
    }

    let mut name_raw = [0u8; 32];
    for (d, s) in name_raw.iter_mut().zip(b"glTF model") {
        *d = *s;
    }
    let skin = (rgba.width.max(rgba.height) > TEXTURE_WIDTH).then(|| {
        let side = bucket_side(rgba.width, rgba.height);
        let mut pixels = resample_square(&rgba.pixels, rgba.width, rgba.height, side);
        for px in pixels.as_chunks_mut::<4>().0 {
            px[3] = 255;
        }
        let uv = |i: usize| uvs[i].map(|c| c.clamp(0.0, 1.0));
        HdSkin {
            side,
            rgba: pixels,
            uvs: tris.iter().map(|t| t.map(uv)).collect(),
        }
    });

    Ok((
        Car {
            name_raw,
            mesh: Mesh {
                vertices,
                faces,
                texture,
            },
            animations,
            sounds: Vec::new(),
            anim_sounds: Some([-1; ANIFX_SLOTS]),
            trailing: Vec::new(),
        },
        skin,
    ))
}
