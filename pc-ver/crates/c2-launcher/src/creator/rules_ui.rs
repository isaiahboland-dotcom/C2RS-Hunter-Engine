//! C2RS sidecar rules editor (`_RULES.TXT`, `_BEHAVIOR.TXT`, `_PREDATION.TXT`,
//! `_FLEE.TXT`, and map rules `_WORLD.TXT`).

use c2_mods::creator::branding::{
    TEMPLATE_BEHAVIOR_TXT, TEMPLATE_FLEE_TXT, TEMPLATE_MAP_RULES_TXT, TEMPLATE_PREDATION_TXT,
    TEMPLATE_RULES_TXT,
};
use eframe::egui::{self, RichText};

use super::{Action, SidecarTab, State};
use crate::theme;

pub(super) fn ui(state: &mut State, ui: &mut egui::Ui, _actions: &mut Vec<Action>) {
    ui.label(
        RichText::new("C2RS Sidecar Rules")
            .size(20.0)
            .color(theme::sand())
            .strong(),
    );
    ui.add_space(4.0);

    // Clear C2RS-only compatibility banner.
    crate::app::panel(ui, |ui| {
        ui.label(
            RichText::new("C2RS-only feature: ")
                .color(theme::warn())
                .strong(),
        );
        ui.label(
            RichText::new(
                "These sidecar scripts (_RULES.TXT, _BEHAVIOR.TXT, _PREDATION.TXT, _FLEE.TXT, and map rules _WORLD.TXT) are supported by C2RS and automatically stripped when exporting to MEE or Vanilla C2.",
            )
            .color(theme::text()),
        );
    });
    ui.add_space(6.0);

    let Some(proj) = &mut state.project else {
        ui.label(
            RichText::new("Open or create a project on the Creator Home page first.")
                .color(theme::dim()),
        );
        return;
    };

    ui.horizontal_wrapped(|ui| {
        let tabs = [
            (SidecarTab::Rules, "_RULES.TXT"),
            (SidecarTab::Behavior, "_BEHAVIOR.TXT"),
            (SidecarTab::Predation, "_PREDATION.TXT"),
            (SidecarTab::Flee, "_FLEE.TXT"),
            (SidecarTab::MapRules, "Map Rules (_WORLD.TXT)"),
        ];
        for (tab, label) in tabs {
            let sel = state.sidecar_tab == tab;
            let col = if sel { theme::gold() } else { theme::text() };
            if ui
                .selectable_label(sel, RichText::new(label).color(col))
                .clicked()
            {
                state.sidecar_tab = tab;
            }
        }
    });
    ui.separator();

    let (title, template, text) = match state.sidecar_tab {
        SidecarTab::Rules => (
            "HUNTDAT/_RULES.TXT",
            TEMPLATE_RULES_TXT,
            &mut proj.sidecars.rules_txt,
        ),
        SidecarTab::Behavior => (
            "HUNTDAT/_BEHAVIOR.TXT",
            TEMPLATE_BEHAVIOR_TXT,
            &mut proj.sidecars.behavior_txt,
        ),
        SidecarTab::Predation => (
            "HUNTDAT/_PREDATION.TXT",
            TEMPLATE_PREDATION_TXT,
            &mut proj.sidecars.predation_txt,
        ),
        SidecarTab::Flee => (
            "HUNTDAT/_FLEE.TXT",
            TEMPLATE_FLEE_TXT,
            &mut proj.sidecars.flee_txt,
        ),
        SidecarTab::MapRules => (
            "HUNTDAT/_WORLD.TXT (Map Rules)",
            TEMPLATE_MAP_RULES_TXT,
            &mut proj.sidecars.map_rules_txt,
        ),
    };

    crate::app::panel(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(title).color(theme::section()).strong());
            if ui.button("Insert Starter Template").clicked() {
                if text.trim().is_empty() {
                    *text = template.to_string();
                } else {
                    if !text.ends_with('\n') {
                        text.push('\n');
                    }
                    text.push_str(template);
                }
            }
            if !text.is_empty() && ui.button("Clear").clicked() {
                text.clear();
            }
        });
        ui.add_space(4.0);
        ui.add(
            egui::TextEdit::multiline(text)
                .desired_rows(16)
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Monospace),
        );
    });
}
