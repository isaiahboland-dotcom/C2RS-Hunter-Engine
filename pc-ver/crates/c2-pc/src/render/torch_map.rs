//! The flashlight's shadow map (docs/DECISIONS.md, "Overhauled graphics: the
//! flashlight casts shadows"): one perspective depth map drawn from a torch held
//! beside the eye, read by `torch_seen` in `common.wgsl`.
//!
//! A map drawn from the eye itself would hide every shadow behind what casts
//! it. The beam's cone stays centred on the view, so the light falls where it
//! did; only its shadows are taken from the held torch.

use super::shadow_map::{ShadowData, ShadowMap};
use super::Globals;
use crate::gpu::{Gpu, DEPTH_FORMAT};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

/// Where the torch is held from the eye, world units: to the right and below.
/// 25 in all, about 0.4 m.
const HELD_RIGHT: f32 = 20.0;
const HELD_DOWN: f32 = 15.0;

/// Half the map's angle, degrees. `surface_light_n` ends the beam's cone at
/// 28.4 (broad) and 14.1 (narrow) from the eye; the rest covers the torch's
/// offset from it, down to about 400 units away, and the map's faded edge.
const HALF_ANGLE_BROAD: f32 = 33.0;
const HALF_ANGLE_NARROW: f32 = 18.5;

/// Nearer than the camera's own near plane (16), so nothing the frame shows is
/// cut out of the map.
const NEAR: f32 = 8.0;

/// How far things cast, world units: the broad beam's whole reach. The narrow
/// one reaches twice as far, but what stands past this hides its own shadow
/// (it shows by at most 25 units for every such distance behind it). Ground
/// further off still takes the shadows of what is within.
const FAR: f32 = 5120.0;

/// [`FAR`] in map cells, and one more for the camera's place in its own.
pub const REACH_CELLS: u32 = (FAR / c2_core::CELL) as u32 + 1;

/// The cascade slot whose buffers the pass draws with. The pass has its own
/// submission after the cascades', so they are free again.
const SLOT: usize = 0;

/// What the shaders read (the end of `Shadow` in `common.wgsl`).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct TorchData {
    pub vp: [[f32; 4]; 4],
    pub pos: [f32; 4],
    pub map: [f32; 4],
}

/// The torch as its map is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Beam {
    pub pos: Vec3,
    /// Along the view.
    pub forward: Vec3,
    pub narrow: bool,
}

impl Beam {
    pub fn view(&self) -> Mat4 {
        glam::camera::rh::view::look_to_mat4(self.pos, self.forward, Vec3::Y)
    }

    pub fn proj(&self) -> Mat4 {
        let fov = 2.0 * self.half_angle();
        glam::camera::rh::proj::directx::perspective(fov, 1.0, NEAR, FAR)
    }

    fn half_angle(&self) -> f32 {
        if self.narrow {
            HALF_ANGLE_NARROW
        } else {
            HALF_ANGLE_BROAD
        }
        .to_radians()
    }

    fn data(&self, size: u32) -> TorchData {
        let texel = 1.0 / size as f32;
        TorchData {
            vp: (self.proj() * self.view()).to_cols_array_2d(),
            pos: self.pos.extend(1.0).to_array(),
            map: [2.0 * self.half_angle().tan() * texel, texel, 0.0, 0.0],
        }
    }
}

/// From the eye to the held torch, looking along `forward` (unit).
pub fn held_at(forward: Vec3) -> Vec3 {
    let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
    right * HELD_RIGHT - right.cross(forward) * HELD_DOWN
}

pub fn map_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Depth,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

/// A square map: the view it is drawn through and the one it is read through.
/// In the frame's depth format, which the shadow pipelines are built for.
pub(super) fn texture(gpu: &Gpu, label: &str, size: u32) -> (wgpu::TextureView, wgpu::TextureView) {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let read = texture.create_view(&wgpu::TextureViewDescriptor {
        aspect: wgpu::TextureAspect::DepthOnly,
        ..Default::default()
    });
    (texture.create_view(&Default::default()), read)
}

/// The map a [`ShadowMap`] holds once a flashlight needed one.
pub(super) struct Target {
    view: wgpu::TextureView,
    size: u32,
}

impl ShadowMap {
    /// Makes the flashlight's map, `size` texels a side, unless it is there,
    /// and binds it in `globals`.
    pub fn attach_torch(&mut self, gpu: &Gpu, globals: &mut Globals, size: u32) {
        if self.torch.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let (view, read) = texture(gpu, "torch map", size);
        self.bound.torch = read;
        globals.attach_shadow(gpu, &self.bound);
        self.torch = Some(Target { view, size });
    }

    /// Turns the flashlight's shadows off for the frame.
    pub fn torch_off(&self, gpu: &Gpu) {
        // Without a map the values have never been set.
        if self.torch.is_some() {
            self.write_torch(gpu, &TorchData::default());
        }
    }

    /// Draws the map from `beam` ([`ShadowMap::attach_torch`] first) and turns
    /// its shadows on for the frame. In a submission of its own ([`SLOT`]).
    pub fn draw_torch(
        &self,
        gpu: &Gpu,
        beam: &Beam,
        draw: &mut dyn FnMut(&Gpu, &mut wgpu::RenderPass<'_>),
    ) {
        let Some(target) = &self.torch else { return };
        let mut enc = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("torch map"),
            });
        self.casting.set(Some(SLOT));
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("torch map"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &target.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0),
                        store: wgpu::StoreOp::Discard,
                    }),
                }),
                ..Default::default()
            });
            draw(gpu, &mut pass);
        }
        self.casting.set(None);
        gpu.queue.submit([enc.finish()]);
        self.write_torch(gpu, &beam.data(target.size));
    }

    fn write_torch(&self, gpu: &Gpu, data: &TorchData) {
        let at = std::mem::size_of::<ShadowData>() as u64;
        gpu.queue
            .write_buffer(&self.bound.params, at, bytemuck::bytes_of(data));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EYE: Vec3 = Vec3::new(1.0e5, 3000.0, 1.0e5);

    fn beam(forward: Vec3, narrow: bool) -> Beam {
        Beam {
            pos: EYE + held_at(forward),
            forward,
            narrow,
        }
    }

    #[test]
    fn the_torch_is_held_to_the_lower_right_whatever_the_view() {
        let at = held_at(Vec3::NEG_Z);
        assert_eq!(at, Vec3::new(HELD_RIGHT, -HELD_DOWN, 0.0));
        for forward in [
            Vec3::new(0.4, 0.7, -0.2).normalize(),
            Vec3::new(-0.3, -0.9, 0.1).normalize(),
            Vec3::NEG_Y,
        ] {
            let at = held_at(forward);
            assert!((at.length() - 25.0).abs() < 1e-3, "{forward:?}: {at:?}");
            assert!(at.dot(forward).abs() < 1e-3, "{forward:?}: {at:?}");
        }
    }

    /// The cones of `surface_light_n` (`common.wgsl`), as seen from the eye,
    /// lie within the map clear of its faded edge (`TORCH_EDGE`, 0.04 of UV).
    #[test]
    fn the_map_holds_the_beams_cone() {
        let common = include_str!("../shaders/common.wgsl");
        assert!(common.contains("select(0.88, 0.97, narrow)"));
        assert!(common.contains("const TORCH_EDGE: f32 = 0.04;"));
        for (cos, narrow) in [(0.88f32, false), (0.97, true)] {
            let b = beam(Vec3::NEG_Z, narrow);
            let vp = b.proj() * b.view();
            let sin = (1.0 - cos * cos).sqrt();
            for dist in [450.0, 1000.0, 5000.0] {
                for k in 0..16 {
                    let (s, c) = (k as f32 * std::f32::consts::TAU / 16.0).sin_cos();
                    let p = vp.project_point3(EYE + Vec3::new(c * sin, s * sin, -cos) * dist);
                    let edge = p.x.abs().max(p.y.abs());
                    assert!(edge <= 0.92, "narrow {narrow}, {dist}: {p:?}");
                }
            }
        }
    }

    #[test]
    fn a_texel_is_as_wide_as_the_shader_is_told() {
        let b = beam(Vec3::NEG_Z, false);
        let data = b.data(1024);
        let vp = Mat4::from_cols_array_2d(&data.vp);
        let depth = 2000.0;
        let at = b.pos + b.forward * depth;
        let step = vp.project_point3(at + Vec3::X * data.map[0] * depth).x;
        assert!((step - 2.0 / 1024.0).abs() < 1e-5, "{step}");
        assert_eq!(data.pos[3], 1.0);
    }
}
