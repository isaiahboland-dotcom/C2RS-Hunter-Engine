//! Fixtures shared by the viewer's tests.

use c2_formats::car::{Animation, Car};
use c2_formats::model::{Mesh, TEXTURE_WIDTH};
use eframe::egui;

/// A model without geometry that has the named animations.
pub(super) fn car(anims: &[&str]) -> Car {
    Car {
        name_raw: [0; 32],
        mesh: Mesh {
            vertices: Vec::new(),
            faces: Vec::new(),
            texture: vec![0; TEXTURE_WIDTH],
        },
        animations: anims
            .iter()
            .map(|name| {
                let mut name_raw = [0; 32];
                name_raw[..name.len()].copy_from_slice(name.as_bytes());
                Animation {
                    name_raw,
                    kps: 10,
                    frames: 1,
                    data: Vec::new(),
                }
            })
            .collect(),
        sounds: Vec::new(),
        anim_sounds: None,
        trailing: Vec::new(),
    }
}

/// Every text painted in a frame.
pub(super) fn texts(out: &egui::FullOutput) -> Vec<String> {
    out.shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
            _ => None,
        })
        .collect()
}
