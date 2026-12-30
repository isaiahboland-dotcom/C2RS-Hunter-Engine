//! Live engine limit counters for Full Conversion projects and loaded `.CAR` models.

use c2_formats::car::Car;
use c2_mods::creator::ProjectKind;
use eframe::egui::{self, Color32, RichText};

use crate::theme;

pub(crate) const VANILLA_MAX_ANIMALS: usize = 32;
pub(crate) const MEE_MAX_ANIMALS: usize = 128;
pub(crate) const VANILLA_MAX_WEAPONS: usize = 8;
pub(crate) const MEE_MAX_WEAPONS: usize = 10;

pub(crate) const VANILLA_MAX_VERTS: usize = 1024;
pub(crate) const VANILLA_MAX_FACES: usize = 1024;
pub(crate) const MAX_ANIMS: usize = 64;
pub(crate) const MAX_SOUNDS: usize = 64;

/// Color for a count constrained by Vanilla and MEE engine limits.
pub(crate) fn count_color(count: usize, vanilla_max: usize, mee_max: usize) -> Color32 {
    if count > mee_max {
        theme::red()
    } else if count > vanilla_max {
        theme::warn()
    } else {
        theme::dim()
    }
}

/// Color for `.CAR` vertex/face counts (amber advisory when exceeding Vanilla/3DS 1024 limit).
pub(crate) fn car_mesh_color(count: usize) -> Color32 {
    if count > VANILLA_MAX_VERTS {
        theme::warn()
    } else {
        theme::dim()
    }
}

/// Color for `.CAR` animation/sound slot counts (red when exceeding the 64-slot limit).
pub(crate) fn car_slot_color(count: usize) -> Color32 {
    if count > MAX_ANIMS {
        theme::red()
    } else {
        theme::dim()
    }
}

/// Render `Vanilla: X/32 | MEE: X/128 | C2RS: ∞` on Full Conversion projects.
pub(crate) fn animal_limits_ui(ui: &mut egui::Ui, count: usize, kind: ProjectKind) {
    if kind != ProjectKind::FullConversion {
        return;
    }
    let col = count_color(count, VANILLA_MAX_ANIMALS, MEE_MAX_ANIMALS);
    let text = format!(
        "Vanilla: {count}/{VANILLA_MAX_ANIMALS} | MEE: {count}/{MEE_MAX_ANIMALS} | C2RS: ∞"
    );
    let tip = if count > MEE_MAX_ANIMALS {
        "Exceeds MEE (128) and Vanilla C2 (32) dinosaur limits. Target C2RS only or remove entries."
    } else if count > VANILLA_MAX_ANIMALS {
        "Exceeds Vanilla C2 (32) dinosaur limit. Compatible with MEE (128) and C2RS."
    } else {
        "Within Vanilla C2 (32), MEE (128), and C2RS dinosaur limits."
    };
    ui.label(RichText::new(text).color(col).small())
        .on_hover_text(tip);
}

/// Render `Vanilla: X/8 | MEE: X/10 | C2RS: ∞` on Full Conversion projects.
pub(crate) fn weapon_limits_ui(ui: &mut egui::Ui, count: usize, kind: ProjectKind) {
    if kind != ProjectKind::FullConversion {
        return;
    }
    let col = count_color(count, VANILLA_MAX_WEAPONS, MEE_MAX_WEAPONS);
    let text = format!(
        "Vanilla: {count}/{VANILLA_MAX_WEAPONS} | MEE: {count}/{MEE_MAX_WEAPONS} | C2RS: ∞"
    );
    let tip = if count > MEE_MAX_WEAPONS {
        "Exceeds MEE (10) and Vanilla C2 (8) weapon limits. Target C2RS only or remove entries."
    } else if count > VANILLA_MAX_WEAPONS {
        "Exceeds Vanilla C2 (8) weapon limit. Compatible with MEE (10) and C2RS."
    } else {
        "Within Vanilla C2 (8), MEE (10), and C2RS weapon limits."
    };
    ui.label(RichText::new(text).color(col).small())
        .on_hover_text(tip);
}

/// Render live `.CAR` budget counters: verts, faces, anims, and sounds.
pub(crate) fn car_budget_ui(ui: &mut egui::Ui, car: &Car) {
    let v = car.mesh.vertices.len();
    let f = car.mesh.faces.len();
    let a = car.animations.len();
    let s = car.sounds.len();

    let v_tip = if v > VANILLA_MAX_VERTS {
        "Exceeds Vanilla C2 / 3DS vertex budget (1024). Supported in C2RS."
    } else {
        "Vertices within Vanilla C2 / 3DS budget (1024)."
    };
    let f_tip = if f > VANILLA_MAX_FACES {
        "Exceeds Vanilla C2 / 3DS face budget (1024). Supported in C2RS."
    } else {
        "Faces within Vanilla C2 / 3DS budget (1024)."
    };
    let a_tip = if a > MAX_ANIMS {
        "Exceeds standard 64 animation slot limit (ANIFX table)."
    } else {
        "Animations within standard 64 slot limit."
    };
    let s_tip = if s > MAX_SOUNDS {
        "Exceeds standard 64 sound slot limit."
    } else {
        "Sounds within standard 64 slot limit."
    };

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.label(
            RichText::new(format!("{v}/{VANILLA_MAX_VERTS} V"))
                .color(car_mesh_color(v))
                .small(),
        )
        .on_hover_text(v_tip);
        ui.label(RichText::new("|").color(theme::dim()).small());
        ui.label(
            RichText::new(format!("{f}/{VANILLA_MAX_FACES} F"))
                .color(car_mesh_color(f))
                .small(),
        )
        .on_hover_text(f_tip);
        ui.label(RichText::new("|").color(theme::dim()).small());
        ui.label(
            RichText::new(format!("{a}/{MAX_ANIMS} A"))
                .color(car_slot_color(a))
                .small(),
        )
        .on_hover_text(a_tip);
        ui.label(RichText::new("|").color(theme::dim()).small());
        ui.label(
            RichText::new(format!("{s}/{MAX_SOUNDS} S"))
                .color(car_slot_color(s))
                .small(),
        )
        .on_hover_text(s_tip);
    });
}
