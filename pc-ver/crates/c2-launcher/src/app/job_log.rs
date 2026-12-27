//! The current job's log: one line in the main window, with the whole log
//! behind Show log or popped out into its own window. Long logs are drawn
//! row by row, only the rows on screen.

use eframe::egui::{self, RichText};

use crate::jobs::Job;
use crate::theme;

/// Memory key for the popout's filter text.
const FILTER_ID: &str = "launcher-log-filter";

/// The current job as one line (what it is, how it went and its newest
/// line), with its whole log behind Show log. A failed job opens its log.
/// Popped out, the log is in its own window and only the line stays here.
pub(super) fn log_panel(ui: &mut egui::Ui, job: &Job, pop_out: &mut bool) {
    let failed = job.result() == Some(false);
    let id = ui.make_persistent_id(("job-log-open", job.serial));
    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(failed);
    let count = job.with_lines(|l| l.len());
    let last = job.with_lines(|l| l.last().cloned());
    ui.horizontal(|ui| {
        match job.result() {
            None => {
                ui.spinner();
            }
            Some(true) => {
                ui.label(RichText::new("Done").color(theme::text()));
            }
            Some(false) => {
                ui.label(RichText::new("Failed").color(theme::red()));
            }
        }
        ui.label(RichText::new(&job.title).color(theme::sand()).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .small_button(if *pop_out {
                    "Dock"
                } else {
                    crate::touch::LOG_WINDOW.get()
                })
                .clicked()
            {
                *pop_out = !*pop_out;
            }
            if count > 0 && !*pop_out {
                let label = if open { "Hide log" } else { "Show log" };
                if ui.small_button(label).clicked() {
                    open = !open;
                    // Only the player's choice is kept: until then the log
                    // follows the result, which arrives while it shows.
                    ui.data_mut(|d| d.insert_temp(id, open));
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if let Some(last) = last.filter(|_| !open || *pop_out) {
                    ui.add(egui::Label::new(RichText::new(last).color(theme::dim())).truncate());
                }
            });
        });
    });
    if open && !*pop_out {
        draw_rows(ui, job, None, Some(160.0));
    }
}

fn job_status(job: &Job) -> (&'static str, egui::Color32) {
    match job.result() {
        None => ("working...", theme::gold()),
        Some(true) => ("done", theme::text()),
        Some(false) => ("failed", theme::red()),
    }
}

/// The text written by Export: a short header, then every line of the job
/// (the filter does not apply).
fn export_text(job: &Job) -> String {
    let (status, _) = job_status(job);
    let body = job.with_lines(|l| l.join("\n"));
    format!(
        "C2RS launcher log\nJob: {}\nResult: {status}\n\n{body}\n",
        job.title
    )
}

fn export_log(job: &Job) -> Result<(), String> {
    let Some(path) = crate::pick::FileDialog::new()
        .add_filter("Log file", &["log", "txt"])
        .set_file_name("c2rs-launcher.log")
        .save_file()
    else {
        return Ok(());
    };
    std::fs::write(&path, export_text(job)).map_err(|e| format!("{}: {e}", path.display()))
}

/// Indices of the log rows containing `needle` (lower case; empty matches all).
fn matching_rows(job: &Job, needle: &str) -> Vec<usize> {
    job.with_lines(|lines| {
        lines
            .iter()
            .enumerate()
            .filter(|(_, l)| needle.is_empty() || l.to_lowercase().contains(needle))
            .map(|(i, _)| i)
            .collect()
    })
}

/// Draws the log rows `rows` (all rows when `None`), reading and drawing only
/// the rows in view. A log only grows, so the indices stay valid.
fn draw_rows(ui: &mut egui::Ui, job: &Job, rows: Option<&[usize]>, max_height: Option<f32>) {
    let total = rows.map_or_else(|| job.with_lines(|l| l.len()), <[usize]>::len);
    let row_height = ui.text_style_height(&egui::TextStyle::Monospace);
    let mut scroll = egui::ScrollArea::vertical()
        .stick_to_bottom(true)
        .auto_shrink(false);
    if let Some(h) = max_height {
        scroll = scroll.max_height(h);
    }
    scroll.show_rows(ui, row_height, total, |ui, range| {
        let shown: Vec<String> = job.with_lines(|lines| {
            range
                .filter_map(|r| {
                    let i = rows.map_or(Some(r), |rs| rs.get(r).copied())?;
                    lines.get(i).cloned()
                })
                .collect()
        });
        for l in shown {
            ui.label(RichText::new(l).monospace());
        }
    });
}

pub(super) fn log_popout_window(
    ctx: &egui::Context,
    job: &Job,
    open: &mut bool,
    note: &mut Option<(String, egui::Color32)>,
) {
    if !*open {
        return;
    }
    let id = egui::ViewportId::from_hash_of("launcher-log-popout");
    let builder = egui::ViewportBuilder::default()
        .with_title("Launcher Log")
        .with_inner_size([780.0, 500.0]);
    ctx.show_viewport_immediate(id, builder, |ui, _class| {
        if ui.ctx().input(|i| i.viewport().close_requested()) {
            *open = false;
            return;
        }
        egui::CentralPanel::default().show(ui, |ui| {
            let (status, col) = job_status(job);
            ui.horizontal(|ui| {
                ui.label(RichText::new(&job.title).color(theme::sand()).strong());
                ui.label(RichText::new(status).color(col));
                if job.result().is_none() {
                    ui.spinner();
                }
                ui.separator();
                if ui.button("Export log...").clicked() {
                    if let Err(e) = export_log(job) {
                        *note = Some((e, theme::red()));
                    }
                }
                if ui.button("Copy all").clicked() {
                    ui.ctx().copy_text(job.with_lines(|l| l.join("\n")));
                }
                if ui.button("Dock").clicked() {
                    *open = false;
                }
            });
            let filter_id = ui.make_persistent_id(FILTER_ID);
            let mut filter: String = ui.data(|d| d.get_temp(filter_id)).unwrap_or_default();
            ui.horizontal(|ui| {
                ui.label("Filter");
                let edit = ui.add(egui::TextEdit::singleline(&mut filter).desired_width(240.0));
                if edit.changed() {
                    ui.data_mut(|d| d.insert_temp(filter_id, filter.clone()));
                }
            });
            ui.separator();
            let needle = filter.trim().to_lowercase();
            let rows = matching_rows(job, &needle);
            let filtered = !needle.is_empty();
            if filtered {
                let total = job.with_lines(|l| l.len());
                ui.label(
                    RichText::new(format!("{} of {total} lines", rows.len()))
                        .color(theme::dim())
                        .size(12.0),
                );
            }
            draw_rows(ui, job, filtered.then_some(rows.as_slice()), None);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_matches_case_insensitively_and_keeps_row_numbers() {
        let job = Job::with_log(
            "test",
            &["Started.", "wgpu error: lost device", "Error again"],
        );
        assert_eq!(matching_rows(&job, ""), vec![0, 1, 2]);
        assert_eq!(matching_rows(&job, "error"), vec![1, 2]);
        assert!(matching_rows(&job, "missing").is_empty());
    }

    #[test]
    fn export_has_a_header_and_every_line() {
        let job = Job::with_log("test", &["> c2-pc", "one", "two"]);
        let text = export_text(&job);
        assert!(text.starts_with("C2RS launcher log\nJob: test\nResult: working...\n\n"));
        assert!(text.ends_with("> c2-pc\none\ntwo\n"));
    }
}
