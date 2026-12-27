//! The flashlight's shadow map (`render/torch_map.rs`) over synthetic ground
//! at night: a post in the beam shadows the ground behind it, that ground keeps
//! its own light, and nothing else in the frame changes.
//! `cargo test -p c2-pc --lib torch_map -- --ignored --test-threads=1`.

use super::*;
use crate::render::shadow_map::ShadowMap;
use crate::render::torch_map::{held_at, Beam, REACH_CELLS};
use crate::rt::{Look, Tier};
use crate::scene::Scene;
use c2_core::area::Area;
use glam::Quat;

const SIZE: u32 = 256;
const GROUND: u8 = 60;
const MIDDLE: f32 = 512.0 * 256.0;
/// A standing hunter's eye over the ground.
const EYE_HEIGHT: f32 = 220.0;
/// The post: how far ahead, half its width, and its height (under the eye, so
/// that the ground behind it is seen over it).
const POST: (f32, f32, f32) = (400.0, 60.0, 150.0);

#[derive(Clone, Copy)]
struct Shoot {
    look: Look,
    flashlight: bool,
    narrow: bool,
    /// The map: never made, drawn, or drawn once and then turned off.
    map: Map,
    post: bool,
    /// How far the view is turned, radians, and how much the ground rises
    /// per map cell ahead (height steps of 64).
    turn: f32,
    slope: u8,
    /// Seen from here instead of the camera, for the map only by the point
    /// (the water's mirror).
    lift: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Map {
    Never,
    Drawn,
    TurnedOff,
}

fn overhauled() -> Shoot {
    Shoot {
        look: Look::new(true, true, false),
        flashlight: true,
        narrow: false,
        map: Map::Drawn,
        post: true,
        turn: 0.0,
        slope: 0,
        lift: 0.0,
    }
}

fn eye() -> Vec3 {
    // In the middle of a triangle, not on a cell's edge.
    let y = f32::from(GROUND) * 64.0 + EYE_HEIGHT;
    Vec3::new(MIDDLE + 100.0, y, MIDDLE + 60.0)
}

impl Shoot {
    fn forward(&self) -> Vec3 {
        Quat::from_rotation_y(self.turn) * Vec3::new(0.0, -0.1, -1.0).normalize()
    }

    fn view_proj(&self) -> (Mat4, Mat4) {
        let at = eye() + Vec3::Y * self.lift;
        (
            glam::camera::rh::view::look_to_mat4(at, self.forward(), Vec3::Y),
            crate::camera::projection(1.0, 64.0 * 256.0, 1.0),
        )
    }

    /// The pixel of the level ground `right` of and `ahead` of the eye.
    fn pixel(&self, right: f32, ahead: f32) -> usize {
        let (view, proj) = self.view_proj();
        let c = (proj * view).project_point3(eye() + Vec3::new(right, -EYE_HEIGHT, -ahead));
        let at = |v: f32| ((v + 1.0) * 0.5 * SIZE as f32) as usize;
        at(-c.y) * SIZE as usize + at(c.x)
    }
}

struct Stage {
    shoot: Shoot,
    terrain: TerrainRenderer,
    models: ModelRenderer,
    post: GpuModel,
    globals: Globals,
    map: Option<ShadowMap>,
}

impl Stage {
    fn world(&mut self, gpu: &Gpu, pass: &mut wgpu::RenderPass<'_>, view: Mat4, proj: Mat4) {
        let s = self.shoot;
        self.globals.write(
            gpu,
            &FrameParams {
                view,
                proj,
                eye: eye() + Vec3::Y * s.lift,
                fog_rgb: [0.0; 3],
                fog: (1.0e9, 2.0e9),
                daylight: [0.0, 0.0, 1.0],
                stars: false,
                night_vision: 0.0,
                ambient: 0.3,
                flashlight: s.flashlight,
                narrow_flashlight: s.narrow,
                time_s: 0.0,
                brightness: 1.0,
                night_grey: 0.0,
                absorb: [1.0; 3],
                sky: Default::default(),
                mirror: None,
                look: s.look,
            },
        );
        let f = Frustum::new(proj * view);
        let (at, r) = ((512, 512), 40);
        if let Some(slot) = self.globals.casting_cascade() {
            let r = r.min(REACH_CELLS);
            self.terrain
                .set_shadow_window(gpu, slot, at, r, false, 1, 0, false, &f);
        } else {
            self.terrain.set_window(gpu, at, r, false, 1, 0, false, &f);
        }
        self.terrain.draw_ground(pass, &self.globals);
        if s.post {
            let post = Instance {
                offset: (eye() + Vec3::new(0.0, -EYE_HEIGHT, -POST.0)).to_array(),
                turns: 0.0,
                light: 1.0,
                layer: 0,
                dither: 0.0,
            };
            self.models
                .draw(gpu, pass, &self.globals, &[(&self.post, &[post])]);
        }
    }
}

impl Scene for Stage {
    fn title(&self) -> String {
        "torch map".into()
    }
    fn update(&mut self, _: &Gpu, _: f32, _: &crate::input::Input) {}
    fn clear_color(&self) -> [f64; 3] {
        [0.0; 3]
    }
    fn prepare(&mut self, gpu: &Gpu, _: (u32, u32)) {
        let Some(mut map) = self.map.take() else {
            return;
        };
        let size = Tier::Standard.torch_map().expect("a map at Standard");
        map.attach_torch(gpu, &mut self.globals, size);
        let forward = self.shoot.forward();
        let beam = Beam {
            pos: eye() + held_at(forward),
            forward,
            narrow: self.shoot.narrow,
        };
        map.draw_torch(gpu, &beam, &mut |gpu, pass| {
            self.world(gpu, pass, beam.view(), beam.proj());
        });
        if self.shoot.map == Map::TurnedOff {
            map.torch_off(gpu);
        }
        self.map = Some(map);
    }
    fn draw(&mut self, gpu: &Gpu, pass: &mut wgpu::RenderPass<'_>, _: (u32, u32)) {
        let (view, proj) = self.shoot.view_proj();
        self.world(gpu, pass, view, proj);
    }
}

fn post() -> PreparedModel {
    let (_, w, h) = POST;
    PreparedModel {
        positions: vec![[-w, 0.0, 0.0], [w, 0.0, 0.0], [w, h, 0.0], [-w, h, 0.0]],
        faces: [[0, 1, 2], [0, 2, 3]]
            .map(|v| PreparedFace {
                v,
                uv: [[0.25, 0.25], [0.75, 0.25], [0.75, 0.75]],
                flags: c2_formats::model::face_flags::DOUBLE_SIDE,
            })
            .to_vec(),
        texture_rgba: Vec::new(),
    }
}

fn render(shoot: Shoot) -> anyhow::Result<Vec<[u8; 4]>> {
    let (gpu, target) = Gpu::offscreen((SIZE, SIZE))?;
    let info = gpu.adapter_info();
    eprintln!("adapter: {} ({:?})", info.name, info.backend);
    let crate::gpu::Target::Offscreen { texture } = target else {
        unreachable!()
    };
    let output = texture.create_view(&Default::default());
    let frame = crate::gpu::Frame::new(&gpu, (SIZE, SIZE));
    let mut area = Area::flat(GROUND);
    area.rsc.textures = vec![vec![0x5ef7; 128 * 128]];
    let size = c2_formats::map::MAP_SIZE;
    for (i, h) in area.map.height.iter_mut().enumerate() {
        // Rising ahead (north) of the camera's cell.
        let ahead = 511usize.saturating_sub(i / size) as u32;
        *h = (u32::from(GROUND) + ahead * u32::from(shoot.slope)).min(255) as u8;
    }
    let mut globals = Globals::new(&gpu);
    let terrain = TerrainRenderer::new(&gpu, &globals, &area);
    let map = (shoot.map != Map::Never).then(|| ShadowMap::new(&gpu, &mut globals));
    let grey = [140u8, 140, 140, 255].repeat(256 * 256);
    let mut scene = Stage {
        shoot,
        models: ModelRenderer::new(&gpu, &globals, &[&grey]),
        post: GpuModel::new(&gpu, &post(), Vec::new()),
        terrain,
        globals,
        map,
    };
    let errors = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    crate::scene::render(&gpu, &mut scene, &output, &frame);
    if let Some(e) = pollster::block_on(errors.pop()) {
        anyhow::bail!("{e}");
    }
    let px = gpu.read_rgba(&texture)?;
    Ok(px.as_chunks::<4>().0.to_vec())
}

/// The pixels the torch's shadows darken in `shoot`, and the picture.
fn darkened(shoot: Shoot) -> anyhow::Result<(Vec<usize>, Vec<[u8; 4]>)> {
    let on = render(shoot)?;
    let off = render(Shoot {
        map: Map::Never,
        ..shoot
    })?;
    let mut dark = Vec::new();
    for (i, (a, b)) in on.iter().zip(&off).enumerate() {
        assert!(a[0] <= b[0], "pixel {i} brighter: {a:?} over {b:?}");
        if a != b {
            dark.push(i);
        }
    }
    Ok((dark, on))
}

/// Ground behind the post that the eye sees past its left side and the torch,
/// held to the right, does not.
const HIDDEN: (f32, f32) = (-230.0, 1370.0);

#[test]
#[ignore = "requires an available wgpu adapter; run with --test-threads=1"]
fn a_post_in_the_beam_shadows_the_ground_behind_it() -> anyhow::Result<()> {
    for narrow in [false, true] {
        let shoot = Shoot {
            narrow,
            ..overhauled()
        };
        let (dark, on) = darkened(shoot)?;
        let unlit = render(Shoot {
            flashlight: false,
            map: Map::Never,
            ..shoot
        })?;
        let (hidden, open) = (
            shoot.pixel(HIDDEN.0, HIDDEN.1),
            shoot.pixel(-HIDDEN.0, HIDDEN.1),
        );
        eprintln!(
            "narrow {narrow}: {} dark, hidden {:?} unlit {:?}, open {:?}",
            dark.len(),
            on[hidden],
            unlit[hidden],
            on[open]
        );
        assert!(on[open][0] > unlit[open][0] + 40, "no beam");
        // In the shadow the ground has its own light: not black.
        assert_eq!(on[hidden], unlit[hidden]);
        assert!(unlit[hidden][0] > 10, "{:?}", unlit[hidden]);
        assert!(!dark.contains(&open), "lit ground darkened");
    }
    Ok(())
}

#[test]
#[ignore = "requires an available wgpu adapter; run with --test-threads=1"]
fn bare_ground_does_not_shadow_itself() -> anyhow::Result<()> {
    for narrow in [false, true] {
        for slope in [0, 1, 3] {
            for turn in [0.0, 0.3, 0.8] {
                let (dark, _) = darkened(Shoot {
                    narrow,
                    slope,
                    turn,
                    post: false,
                    ..overhauled()
                })?;
                let n = dark.len();
                assert_eq!(n, 0, "narrow {narrow}, slope {slope}, turn {turn}");
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires an available wgpu adapter; run with --test-threads=1"]
fn the_shadow_holds_as_the_view_turns_slowly() -> anyhow::Result<()> {
    let mut last: Option<usize> = None;
    for step in 0..12 {
        let shoot = Shoot {
            turn: step as f32 * 0.004,
            ..overhauled()
        };
        let (dark, _) = darkened(shoot)?;
        assert!(
            dark.contains(&shoot.pixel(HIDDEN.0, HIDDEN.1)),
            "step {step}: the shadow is gone"
        );
        assert!(!dark.contains(&shoot.pixel(-HIDDEN.0, HIDDEN.1)));
        eprintln!("step {step}: {} dark", dark.len());
        if let Some(was) = last {
            let (few, many) = (was.min(dark.len()), was.max(dark.len()));
            assert!(many * 4 <= few * 5, "step {step}: {was} to {}", dark.len());
        }
        last = Some(dark.len());
    }
    Ok(())
}

#[test]
#[ignore = "requires an available wgpu adapter; run with --test-threads=1"]
fn another_eye_sees_the_shadow_on_the_same_ground() -> anyhow::Result<()> {
    // As the water's mirror does: the frame's eye is not the map's.
    let shoot = Shoot {
        lift: 150.0,
        ..overhauled()
    };
    let (dark, _) = darkened(shoot)?;
    assert!(dark.contains(&shoot.pixel(HIDDEN.0, HIDDEN.1)));
    assert!(!dark.contains(&shoot.pixel(-HIDDEN.0, HIDDEN.1)));
    Ok(())
}

#[test]
#[ignore = "requires an available wgpu adapter; run with --test-threads=1"]
fn the_map_changes_nothing_with_the_look_the_torch_or_itself_off() -> anyhow::Result<()> {
    let classic = Look::default();
    let look = overhauled().look;
    let cases = [
        ("classic", classic, true, Map::Drawn),
        ("classic, torch off", classic, false, Map::Drawn),
        ("torch off", look, false, Map::Drawn),
        ("map turned off", look, true, Map::TurnedOff),
    ];
    for (name, look, flashlight, map) in cases {
        for narrow in [false, true] {
            let shoot = Shoot {
                look,
                flashlight,
                narrow,
                map,
                ..overhauled()
            };
            let (dark, _) = darkened(shoot)?;
            assert!(dark.is_empty(), "{name}: {} pixels", dark.len());
        }
    }
    Ok(())
}
