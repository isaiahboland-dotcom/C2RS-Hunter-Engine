//! Export & Compatibility Validator sub-page for Creator Suite.

use c2_mods::creator::export::{ExportTarget, Severity};
use eframe::egui::{self, RichText};

use super::{Action, State};
use crate::pick::{Intent, Spec, Want};
use crate::{theme, Mode};

const TARGETS: &[(ExportTarget, &str, &str)] = &[
    (
        ExportTarget::StandaloneCar,
        "Standalone .CAR",
        "Export the active .CAR model as a single file.",
    ),
    (
        ExportTarget::C2rsAddonFolder,
        "C2RS Add-on Folder",
        "Folder with mod.toml and HUNTDAT/ ready for C2RS.",
    ),
    (
        ExportTarget::C2rsAddonZip,
        "C2RS Add-on .zip",
        "Compressed add-on archive with mod.toml and HUNTDAT/.",
    ),
    (
        ExportTarget::HuntdatC2rs,
        "HUNTDAT (C2RS)",
        "Standalone HUNTDAT keeping modern C2RS sidecars and assets.",
    ),
    (
        ExportTarget::HuntdatMee,
        "HUNTDAT (MEE)",
        "Strips C2RS sidecars and normalizes .glb/.wav/.tga for Modder's Edition Engine.",
    ),
    (
        ExportTarget::HuntdatVanillaC2,
        "HUNTDAT (Vanilla C2)",
        "Strict compatibility for original Carnivores 2 (<=1024 verts/faces, vanilla _RES.TXT).",
    ),
];

pub(super) fn ui(state: &mut State, ui: &mut egui::Ui, mode: Mode, actions: &mut Vec<Action>) {
    ui.label(
        RichText::new("Validate & Export")
            .size(20.0)
            .color(theme::sand())
            .strong(),
    );
    ui.add_space(6.0);

    if state.project.is_none() {
        ui.label(
            RichText::new("Open or create a project from < Projects first.").color(theme::dim()),
        );
        return;
    }

    crate::app::panel(ui, |ui| {
        ui.label(
            RichText::new("Export Target")
                .color(theme::section())
                .strong(),
        );
        ui.add_space(4.0);
        let mut changed = false;
        for &(target, label, tip) in TARGETS {
            if ui
                .radio_value(&mut state.export_target, target, label)
                .on_hover_text(tip)
                .changed()
            {
                changed = true;
            }
        }
        if changed || state.export_report.is_none() {
            state.refresh_report();
        }
        ui.add_space(4.0);
        if ui.button("Refresh Validation").clicked() {
            state.refresh_report();
        }
    });

    ui.add_space(8.0);

    let errors = state.export_report.as_ref().map_or(0, |r| r.errors());
    let warnings = state.export_report.as_ref().map_or(0, |r| r.warnings());

    crate::app::panel(ui, |ui| {
        ui.label(
            RichText::new("Validation Report")
                .color(theme::section())
                .strong(),
        );
        ui.add_space(4.0);
        if let Some(report) = &state.export_report {
            if report.issues.is_empty() {
                ui.label(
                    RichText::new("OK — no issues found.")
                        .color(theme::gold())
                        .strong(),
                );
            } else {
                let summary_col = if errors > 0 {
                    theme::red()
                } else {
                    theme::warn()
                };
                ui.label(
                    RichText::new(format!("{errors} error(s), {warnings} warning(s)"))
                        .color(summary_col)
                        .strong(),
                );
                ui.add_space(4.0);
                for issue in &report.issues {
                    let (tag, col) = match issue.severity {
                        Severity::Error => ("[ERROR]", theme::red()),
                        Severity::Warning => ("[WARN]", theme::warn()),
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(tag).color(col).strong());
                        ui.label(RichText::new(&issue.code).color(theme::dim()).small());
                        ui.label(&issue.message);
                    });
                }
            }
        }
    });

    ui.add_space(8.0);

    ui.horizontal_wrapped(|ui| {
        let can_export = errors == 0;
        let export_btn = ui.add_enabled(
            can_export,
            egui::Button::new(RichText::new("Export...").size(16.0).color(if can_export {
                theme::gold()
            } else {
                theme::dim()
            })),
        );
        if export_btn
            .on_hover_text(if can_export {
                "Choose a destination folder to export."
            } else {
                "Fix validation errors before exporting."
            })
            .clicked()
        {
            actions.push(Action::Pick(
                Intent::CreatorExportPath,
                Spec::new(Want::Folder),
            ));
        }
        if mode.plays()
            && ui
                .button(RichText::new("Test in C2RS").size(16.0))
                .on_hover_text("Save project and launch c2-pc")
                .clicked()
        {
            actions.push(Action::TestInC2rs);
        }
    });
}
