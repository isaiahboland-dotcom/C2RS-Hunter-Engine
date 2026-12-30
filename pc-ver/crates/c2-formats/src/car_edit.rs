//! High-level editing helpers for `.CAR` character models.
//!
//! All functions work in `no_std` + `alloc` environments (using `libm` for
//! floating-point trigonometry).

use crate::car::{Car, Sound, ANIFX_SLOTS};
use crate::error::{FormatError, FormatErrorKind};
use crate::model::{StaticModel, TEXTURE_WIDTH};
use alloc::vec::Vec;
use core::f32::consts::PI;

/// Non-destructive colour adjustments applied to an RGBA8 texture image.
///
/// [`Default`] is the identity transform.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextureAdjust {
    /// Additive offset in `-1.0..=1.0` applied after contrast.
    pub brightness: f32,
    /// Contrast multiplier centred at `0.5` (`1.0` = unchanged).
    pub contrast: f32,
    /// Hue rotation in degrees (`0.0` = unchanged).
    pub hue_deg: f32,
    /// Saturation multiplier (`1.0` = unchanged, `0.0` = greyscale).
    pub saturation: f32,
    /// Linear RGB tint colour (`0.0..=1.0` per channel).
    pub tint: [f32; 3],
    /// Blend strength toward `tint` (`0.0` = none, `1.0` = full multiply).
    pub tint_strength: f32,
}

impl Default for TextureAdjust {
    fn default() -> Self {
        Self {
            brightness: 0.0,
            contrast: 1.0,
            hue_deg: 0.0,
            saturation: 1.0,
            tint: [1.0; 3],
            tint_strength: 0.0,
        }
    }
}

/// Convert a [`Car`]'s RGB555 texture into an RGBA8 buffer.
///
/// Returns `(TEXTURE_WIDTH as u32, height, rgba8)` where
/// `height = (car.mesh.texture.len() / TEXTURE_WIDTH).max(1) as u32`. Missing
/// texels (when the texture is short or empty) are padded with opaque black.
pub fn texture_to_rgba8(car: &Car) -> (u32, u32, Vec<u8>) {
    let height = (car.mesh.texture.len() / TEXTURE_WIDTH).max(1);
    let total = TEXTURE_WIDTH * height;
    let mut out = Vec::with_capacity(total * 4);
    for i in 0..total {
        let px = car.mesh.texture.get(i).copied().unwrap_or(0);
        let expand = |shift: u16| -> u8 {
            let v = (px >> shift) & 31;
            ((v << 3) | (v >> 2)) as u8
        };
        out.extend_from_slice(&[expand(10), expand(5), expand(0), 255]);
    }
    (TEXTURE_WIDTH as u32, height as u32, out)
}

/// Apply [`TextureAdjust`] to an RGBA8 pixel buffer, preserving alpha.
///
/// Trailing bytes that do not form a complete 4-byte pixel are copied as-is.
pub fn adjust_rgba8(rgba: &[u8], adj: &TextureAdjust) -> Vec<u8> {
    let rad = adj.hue_deg * (PI / 180.0);
    let cos_h = libm::cosf(rad);
    let sin_h = libm::sinf(rad);
    let s = adj.saturation;
    let c = adj.contrast;
    let b = adj.brightness;
    let ts = adj.tint_strength.clamp(0.0, 1.0);

    let mut out = Vec::with_capacity(rgba.len());
    let (chunks, remainder) = rgba.as_chunks::<4>();
    for p in chunks {
        let r0 = f32::from(p[0]) / 255.0;
        let g0 = f32::from(p[1]) / 255.0;
        let b0 = f32::from(p[2]) / 255.0;

        // Luminance (Rec. 601) for saturation scaling.
        let luma = 0.299 * r0 + 0.587 * g0 + 0.114 * b0;
        let mut r = luma + (r0 - luma) * s;
        let mut g = luma + (g0 - luma) * s;
        let mut bl = luma + (b0 - luma) * s;

        // Hue rotation around the (1, 1, 1) luminance axis (Rodrigues' formula).
        if adj.hue_deg != 0.0 {
            let k = 1.0 / 3.0;
            let sq = libm::sqrtf(k);
            let nr = (cos_h + (1.0 - cos_h) * k) * r
                + ((1.0 - cos_h) * k - sq * sin_h) * g
                + ((1.0 - cos_h) * k + sq * sin_h) * bl;
            let ng = ((1.0 - cos_h) * k + sq * sin_h) * r
                + (cos_h + (1.0 - cos_h) * k) * g
                + ((1.0 - cos_h) * k - sq * sin_h) * bl;
            let nb = ((1.0 - cos_h) * k - sq * sin_h) * r
                + ((1.0 - cos_h) * k + sq * sin_h) * g
                + (cos_h + (1.0 - cos_h) * k) * bl;
            r = nr;
            g = ng;
            bl = nb;
        }

        // Contrast & brightness.
        r = (r - 0.5) * c + 0.5 + b;
        g = (g - 0.5) * c + 0.5 + b;
        bl = (bl - 0.5) * c + 0.5 + b;

        // Multiplicative tint blend.
        if ts > 0.0 {
            r = r * (1.0 - ts) + (r * adj.tint[0]) * ts;
            g = g * (1.0 - ts) + (g * adj.tint[1]) * ts;
            bl = bl * (1.0 - ts) + (bl * adj.tint[2]) * ts;
        }

        let to_u8 = |v: f32| -> u8 { (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8 };
        out.extend_from_slice(&[to_u8(r), to_u8(g), to_u8(bl), p[3]]);
    }
    out.extend_from_slice(remainder);
    out
}

/// Replace `car`'s texture from an RGBA8 image, resampling to 256 columns.
///
/// Pixels with `alpha < 128` are written as the colorkey value `0x0000`.
/// Opaque pixels (`alpha >= 128`) are encoded as RGB555 and clamped from
/// `0x0000` to `0x0001` so opaque near-black pixels never become transparent
/// colorkey holes.
pub fn replace_texture_rgba8(car: &mut Car, rgba: &[u8], width: u32, height: u32) {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 {
        car.mesh.texture.clear();
        return;
    }
    let rows = (h.saturating_mul(TEXTURE_WIDTH) / w).max(1);
    let mut out = Vec::with_capacity(rows * TEXTURE_WIDTH);
    for y in 0..rows {
        let sy = (y * h / rows).min(h - 1);
        for x in 0..TEXTURE_WIDTH {
            let sx = (x * w / TEXTURE_WIDTH).min(w - 1);
            let i = (sy * w + sx) * 4;
            let p = rgba.get(i..i + 4).unwrap_or(&[0, 0, 0, 0]);
            let px = if p[3] < 128 {
                0x0000
            } else {
                let rgb = (u16::from(p[0] >> 3) << 10)
                    | (u16::from(p[1] >> 3) << 5)
                    | u16::from(p[2] >> 3);
                // Zero is the CAR transparency key; keep opaque near-black visible.
                rgb.max(1)
            };
            out.push(px);
        }
    }
    car.mesh.texture = out;
}

fn write_nul_padded(dst: &mut [u8], text: &str) {
    dst.fill(0);
    let len = text.len().min(dst.len().saturating_sub(1));
    let mut end = len;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    dst[..end].copy_from_slice(&text.as_bytes()[..end]);
}

/// Set `car`'s name in the first 24 bytes of `name_raw` (NUL-padded).
///
/// Bytes `24..32` (often an editor signature such as `"msc: 3"`) are preserved.
pub fn set_name(car: &mut Car, name: &str) {
    write_nul_padded(&mut car.name_raw[..24], name);
}

/// Set the name of animation `anim_idx`. Returns `false` if out of range.
pub fn set_anim_name(car: &mut Car, anim_idx: usize, name: &str) -> bool {
    let Some(anim) = car.animations.get_mut(anim_idx) else {
        return false;
    };
    write_nul_padded(&mut anim.name_raw, name);
    true
}

/// Set the playback speed (`kps`) of animation `anim_idx`, clamped to `>= 1`.
/// Returns `false` if out of range.
pub fn set_anim_kps(car: &mut Car, anim_idx: usize, kps: i32) -> bool {
    let Some(anim) = car.animations.get_mut(anim_idx) else {
        return false;
    };
    anim.kps = kps.max(1);
    true
}

/// Set the name of sound `sound_idx`. Returns `false` if out of range.
pub fn set_sound_name(car: &mut Car, sound_idx: usize, name: &str) -> bool {
    let Some(sound) = car.sounds.get_mut(sound_idx) else {
        return false;
    };
    write_nul_padded(&mut sound.name_raw, name);
    true
}

/// Assign sound index `sound_idx` (or `-1` for none) to animation slot
/// `anim_idx`. Initializes `car.anim_sounds` to `[-1; ANIFX_SLOTS]` if `None`.
/// Returns `false` if `anim_idx >= ANIFX_SLOTS`.
pub fn set_anim_sound(car: &mut Car, anim_idx: usize, sound_idx: i32) -> bool {
    if anim_idx >= ANIFX_SLOTS {
        return false;
    }
    let table = car.anim_sounds.get_or_insert([-1; ANIFX_SLOTS]);
    table[anim_idx] = sound_idx;
    true
}

/// Replace the PCM payload of sound `sound_idx`. Returns `false` if out of range.
pub fn replace_sound_pcm(car: &mut Car, sound_idx: usize, pcm: Vec<u8>) -> bool {
    let Some(sound) = car.sounds.get_mut(sound_idx) else {
        return false;
    };
    sound.pcm = pcm;
    true
}

/// Append a new sound with `name` and raw PCM bytes, returning its index.
pub fn add_sound_pcm(car: &mut Car, name: &str, pcm: Vec<u8>) -> usize {
    let mut name_raw = [0u8; 32];
    write_nul_padded(&mut name_raw, name);
    let idx = car.sounds.len();
    car.sounds.push(Sound { name_raw, pcm });
    idx
}

/// Remove sound `sound_idx` and remap `car.anim_sounds`: entries equal to
/// `sound_idx` become `-1`, and entries greater than `sound_idx` decrement by 1.
/// Returns `false` if out of range.
pub fn remove_sound(car: &mut Car, sound_idx: usize) -> bool {
    if sound_idx >= car.sounds.len() {
        return false;
    }
    car.sounds.remove(sound_idx);
    if let Some(table) = &mut car.anim_sounds {
        let target = i32::try_from(sound_idx).unwrap_or(i32::MAX);
        for slot in table.iter_mut() {
            if *slot == target {
                *slot = -1;
            } else if *slot > target {
                *slot -= 1;
            }
        }
    }
    true
}

/// Toggle `flag` bits on face `face_idx`. Returns `false` if out of range.
pub fn toggle_face_flag(car: &mut Car, face_idx: usize, flag: u16) -> bool {
    let Some(face) = car.mesh.faces.get_mut(face_idx) else {
        return false;
    };
    face.flags ^= flag;
    true
}

/// Set or clear `flag` bits on face `face_idx`. Returns `false` if out of range.
pub fn set_face_flag(car: &mut Car, face_idx: usize, flag: u16, on: bool) -> bool {
    let Some(face) = car.mesh.faces.get_mut(face_idx) else {
        return false;
    };
    if on {
        face.flags |= flag;
    } else {
        face.flags &= !flag;
    }
    true
}

/// Largest uniform scale factor `>= 0.0` that can be applied before any
/// animation keyframe coordinate overflows `i16` (`32767.0`).
///
/// Returns `f32::INFINITY` when there are no non-zero animation samples.
pub fn max_safe_scale(car: &Car) -> f32 {
    let mut max_abs = 0i32;
    for anim in &car.animations {
        for &v in &anim.data {
            let a = i32::from(v).abs();
            if a > max_abs {
                max_abs = a;
            }
        }
    }
    if max_abs == 0 {
        f32::INFINITY
    } else {
        32_767.0 / (max_abs as f32)
    }
}

/// Uniformly scale `car.mesh.vertices` and every animation keyframe by `factor`.
///
/// Validates that `factor` is finite and `> 0.0`, and verifies that all scaled
/// animation coordinates fit within `-32767.0..=32767.0` *before* mutating `car`.
pub fn rescale(car: &mut Car, factor: f32) -> Result<(), FormatError> {
    if !factor.is_finite() || factor <= 0.0 {
        return Err(FormatError {
            offset: 0,
            context: "car_edit.rescale".into(),
            kind: FormatErrorKind::Syntax("scale factor must be finite and > 0".into()),
        });
    }
    for anim in &car.animations {
        for &v in &anim.data {
            let scaled = f32::from(v) * factor;
            if !scaled.is_finite() || !(-32_767.0..=32_767.0).contains(&scaled) {
                return Err(FormatError {
                    offset: 0,
                    context: "car_edit.rescale".into(),
                    kind: FormatErrorKind::Syntax(
                        "scale factor overflows i16 animation data".into(),
                    ),
                });
            }
        }
    }
    for v in &mut car.mesh.vertices {
        v.x *= factor;
        v.y *= factor;
        v.z *= factor;
    }
    for anim in &mut car.animations {
        for v in &mut anim.data {
            let scaled = libm::roundf(f32::from(*v) * factor).clamp(-32_767.0, 32_767.0);
            *v = scaled as i16;
        }
    }
    Ok(())
}

/// Create a static [`Car`] (no animations, no sounds) from a parsed `.3DF`
/// [`StaticModel`].
pub fn car_from_three_df(name: &str, model: &StaticModel) -> Car {
    let mut name_raw = [0u8; 32];
    write_nul_padded(&mut name_raw[..24], name);
    Car {
        name_raw,
        mesh: model.mesh.clone(),
        animations: Vec::new(),
        sounds: Vec::new(),
        anim_sounds: Some([-1; ANIFX_SLOTS]),
        trailing: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car::Animation;
    use crate::model::{face_flags, Face, Mesh, Vertex};
    use alloc::vec;

    fn sample_car() -> Car {
        let mut name_raw = [0u8; 32];
        name_raw[..5].copy_from_slice(b"hello");
        name_raw[24..30].copy_from_slice(b"msc: 3");
        Car {
            name_raw,
            mesh: Mesh {
                vertices: vec![
                    Vertex {
                        x: 1.0,
                        y: 2.0,
                        z: 3.0,
                        owner: 0,
                        hide: 0,
                    },
                    Vertex {
                        x: -4.0,
                        y: 5.0,
                        z: -6.0,
                        owner: 0,
                        hide: 0,
                    },
                ],
                faces: vec![Face {
                    v: [0, 1, 0],
                    tu: [0, 128, 255],
                    tv: [0, 0, 0],
                    flags: 0,
                    dmask: 0,
                    distant: 0,
                    next: 0,
                    group: 0,
                    reserved: [0; 12],
                }],
                texture: vec![0x0000; TEXTURE_WIDTH * 2],
            },
            animations: vec![Animation {
                name_raw: [0; 32],
                kps: 10,
                frames: 1,
                data: vec![100, -200, 10_000, 0, 0, 0],
            }],
            sounds: vec![
                Sound {
                    name_raw: [0; 32],
                    pcm: vec![1, 2],
                },
                Sound {
                    name_raw: [0; 32],
                    pcm: vec![3, 4],
                },
                Sound {
                    name_raw: [0; 32],
                    pcm: vec![5, 6],
                },
            ],
            anim_sounds: Some([
                0, 1, 2, 1, -1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0, 0, 0, 0,
            ]),
            trailing: Vec::new(),
        }
    }

    #[test]
    fn set_name_preserves_signature() {
        let mut car = sample_car();
        set_name(&mut car, "trex");
        assert_eq!(car.name(), "trex");
        assert_eq!(&car.name_raw[24..30], b"msc: 3");
        assert_eq!(car.name_raw[4], 0);
    }

    #[test]
    fn set_anim_kps_clamps_to_at_least_one() {
        let mut car = sample_car();
        assert!(set_anim_kps(&mut car, 0, 0));
        assert_eq!(car.animations[0].kps, 1);
        assert!(set_anim_kps(&mut car, 0, -5));
        assert_eq!(car.animations[0].kps, 1);
        assert!(set_anim_kps(&mut car, 0, 24));
        assert_eq!(car.animations[0].kps, 24);
        assert!(!set_anim_kps(&mut car, 9, 10));
    }

    #[test]
    fn remove_sound_remaps_anifx() {
        let mut car = sample_car();
        assert!(remove_sound(&mut car, 1));
        assert_eq!(car.sounds.len(), 2);
        assert_eq!(car.sounds[0].pcm, vec![1, 2]);
        assert_eq!(car.sounds[1].pcm, vec![5, 6]);
        if let Some(table) = car.anim_sounds {
            assert_eq!(&table[..5], &[0, -1, 1, -1, -1]);
        }
        assert!(!remove_sound(&mut car, 10));
    }

    #[test]
    fn add_replace_sound_and_set_anim_sound() {
        let mut car = sample_car();
        let idx = add_sound_pcm(&mut car, "roar", vec![9, 9]);
        assert_eq!(idx, 3);
        assert_eq!(car.sounds[idx].name(), "roar");
        assert!(replace_sound_pcm(&mut car, idx, vec![7, 8]));
        assert_eq!(car.sounds[idx].pcm, vec![7, 8]);
        assert!(set_sound_name(&mut car, idx, "growl"));
        assert_eq!(car.sounds[idx].name(), "growl");
        car.anim_sounds = None;
        assert!(set_anim_sound(&mut car, 2, idx as i32));
        assert_eq!(car.anim_sounds.map(|t| t[2]), Some(3));
        assert_eq!(car.anim_sounds.map(|t| t[0]), Some(-1));
        assert!(!set_anim_sound(&mut car, ANIFX_SLOTS, 0));
    }

    #[test]
    fn replace_texture_protects_opaque_black_from_colorkey() {
        let mut car = sample_car();
        // 2x1 RGBA: opaque pure black, transparent white
        let rgba = [0, 0, 0, 255, 255, 255, 255, 0];
        replace_texture_rgba8(&mut car, &rgba, 2, 1);
        assert_eq!(car.mesh.texture.len(), TEXTURE_WIDTH * 128);
        assert_eq!(car.mesh.texture[0], 0x0001);
        assert_eq!(car.mesh.texture[TEXTURE_WIDTH - 1], 0x0000);
    }

    #[test]
    fn adjust_rgba8_identity_and_brightness_preserve_alpha() {
        let src = [100, 150, 200, 42, 10, 20, 30, 255];
        let id = adjust_rgba8(&src, &TextureAdjust::default());
        assert_eq!(id, src);

        let brighter = adjust_rgba8(
            &src,
            &TextureAdjust {
                brightness: 0.2,
                ..TextureAdjust::default()
            },
        );
        assert!(brighter[0] > src[0]);
        assert_eq!(brighter[3], 42);
        assert_eq!(brighter[7], 255);
    }

    #[test]
    fn max_safe_scale_and_rescale_reject_overflow_without_mutating() {
        let mut car = sample_car();
        let max_s = max_safe_scale(&car);
        assert!((max_s - 3.2767).abs() < 0.001);

        let before = car.clone();
        assert!(rescale(&mut car, 4.0).is_err());
        assert_eq!(car, before);

        assert!(rescale(&mut car, 0.0).is_err());
        assert!(rescale(&mut car, -1.0).is_err());
        assert!(rescale(&mut car, f32::NAN).is_err());

        assert!(rescale(&mut car, 2.0).is_ok());
        assert_eq!(car.mesh.vertices[0].x, 2.0);
        assert_eq!(car.animations[0].data[2], 20_000);
    }

    #[test]
    fn toggle_and_set_face_flags() {
        let mut car = sample_car();
        assert!(toggle_face_flag(&mut car, 0, face_flags::OPACITY));
        assert_eq!(car.mesh.faces[0].flags, face_flags::OPACITY);
        assert!(toggle_face_flag(&mut car, 0, face_flags::OPACITY));
        assert_eq!(car.mesh.faces[0].flags, 0);
        assert!(set_face_flag(&mut car, 0, face_flags::DOUBLE_SIDE, true));
        assert_eq!(car.mesh.faces[0].flags, face_flags::DOUBLE_SIDE);
        assert!(set_face_flag(&mut car, 0, face_flags::DOUBLE_SIDE, false));
        assert_eq!(car.mesh.faces[0].flags, 0);
        assert!(!toggle_face_flag(&mut car, 5, face_flags::OPACITY));
    }

    #[test]
    fn car_from_three_df_clones_mesh_with_no_anims_or_sounds() {
        let src = sample_car();
        let model = StaticModel {
            mesh: src.mesh.clone(),
            bones: Vec::new(),
        };
        let car = car_from_three_df("rock", &model);
        assert_eq!(car.name(), "rock");
        assert_eq!(car.mesh, model.mesh);
        assert!(car.animations.is_empty());
        assert!(car.sounds.is_empty());
        assert_eq!(car.anim_sounds, Some([-1; ANIFX_SLOTS]));
    }
}
