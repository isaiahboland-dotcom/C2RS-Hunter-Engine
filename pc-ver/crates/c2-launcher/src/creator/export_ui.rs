//! Export & Compatibility Validator sub-page for Creator Suite.

use std::collections::HashMap;

use c2_mods::creator::export::{CheckIssue, ExportTarget, Severity};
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

    ui.add_space(8.0);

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
                for group in group_issues(&report.issues) {
                    group_ui(ui, &group);
                }
            }
        }
    });
}

/// Warnings of one kind (the same check code) become one group, placed where
/// the first of them is. Each error stays on its own.
fn group_issues(issues: &[CheckIssue]) -> Vec<Vec<&CheckIssue>> {
    let mut groups: Vec<Vec<&CheckIssue>> = Vec::new();
    let mut kinds: HashMap<&str, usize> = HashMap::new();
    for issue in issues {
        if issue.severity == Severity::Warning {
            if let Some(&at) = kinds.get(issue.code.as_str()) {
                groups[at].push(issue);
                continue;
            }
            kinds.insert(&issue.code, groups.len());
        }
        groups.push(vec![issue]);
    }
    groups
}

fn group_ui(ui: &mut egui::Ui, group: &[&CheckIssue]) {
    let Some(first) = group.first() else {
        return;
    };
    let (tag, col) = match first.severity {
        Severity::Error => ("[ERROR]", theme::red()),
        Severity::Warning => ("[WARN]", theme::warn()),
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(tag).color(col).strong());
        ui.label(RichText::new(&first.code).color(theme::dim()).small());
        if group.len() == 1 {
            ui.label(&first.message);
        } else {
            ui.label(format!("x{} warnings of the same kind", group.len()));
        }
    });
    if group.len() > 1 {
        egui::CollapsingHeader::new("Show messages")
            .id_salt(("creator-warnings", &first.code))
            .show(ui, |ui| {
                for issue in group {
                    ui.label(&issue.message);
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_warnings_group_and_errors_stay_apart() {
        let issue = |severity, code: &str, message: &str| CheckIssue {
            severity,
            code: code.into(),
            message: message.into(),
        };
        let issues = [
            issue(Severity::Warning, "budget", "a: too many"),
            issue(Severity::Error, "kps", "a: bad"),
            issue(Severity::Warning, "mortal", "b: none"),
            issue(Severity::Warning, "budget", "c: too many"),
            issue(Severity::Error, "kps", "c: bad"),
        ];
        let shown: Vec<Vec<&str>> = group_issues(&issues)
            .iter()
            .map(|g| g.iter().map(|i| i.message.as_str()).collect())
            .collect();
        assert_eq!(
            shown,
            [
                vec!["a: too many", "c: too many"],
                vec!["a: bad"],
                vec!["b: none"],
                vec!["c: bad"],
            ]
        );
    }
}
