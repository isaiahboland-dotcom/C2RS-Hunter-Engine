//! The phone's file chooser: the browser (`browser.rs`) drawn as a page of
//! touch rows. It stands in for the system dialogs the Android build lacks.
//! It lists only the app's files folder and Download, so it needs no
//! storage permission. Built everywhere so the host compiles it; only the
//! Android launcher opens it.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use std::path::{Path, PathBuf};

use eframe::egui::{self, RichText};

use crate::browser::{self, Browser, Want};
use crate::pick::{Intent, Spec};
use crate::theme;

/// Where the phone keeps downloads.
pub const DOWNLOAD: &str = "/sdcard/Download";

/// The widest the buttons and rows are drawn.
const MAX_WIDTH: f32 = 720.0;
/// The room kept right of them, clear of the screen's edge.
const EDGE: f32 = 16.0;

/// The buttons' and rows' width in `room` points.
fn row_width(room: f32) -> f32 {
    (room - EDGE).clamp(0.0, MAX_WIDTH)
}

/// The app's files folder: the parent of the launcher's data folder
/// (`files/c2rs`), where the game app keeps its own files.
pub fn files_dir() -> PathBuf {
    let data = crate::config::data_dir();
    data.parent().map_or(data.clone(), Path::to_path_buf)
}

/// What the chooser answers: the picks, or none when it is cancelled.
pub enum Done {
    Picked(Intent, Vec<PathBuf>),
    /// The system file picker, for the same request.
    Storage(Intent, Spec),
    Cancelled,
}

pub struct Chooser {
    intent: Intent,
    spec: Spec,
    title: String,
    browser: Browser,
}

impl Chooser {
    pub fn open(intent: Intent, spec: Spec) -> Self {
        let files = files_dir();
        // The folders a player copies into over USB are made for them.
        for d in ["c2rs/import", "game", "addons"] {
            let _ = std::fs::create_dir_all(files.join(d));
        }
        let roots = browser::roots(&files, Path::new(DOWNLOAD));
        let title = match (spec.want, spec.exts) {
            (Want::File, [e, ..]) => format!("Choose a .{e} file"),
            (Want::File, []) => "Choose a file".into(),
            (Want::Folder, _) => "Choose a folder".into(),
            (Want::Folders, _) => "Choose folders".into(),
        };
        let browser = Browser::new(roots, spec.want, spec.exts, spec.start.as_deref());
        Self {
            intent,
            spec,
            title,
            browser,
        }
    }

    /// Draws the page; the answer, once there is one.
    pub fn ui(&mut self, ui: &mut egui::Ui) -> Option<Done> {
        let mut done = None;
        let mut go: Option<PathBuf> = None;
        let mut tick: Option<PathBuf> = None;
        let (mut up, mut refresh) = (false, false);
        let b = &self.browser;
        ui.label(
            RichText::new(&self.title)
                .size(20.0)
                .color(theme::section()),
        );
        // The real path, so a player knows where to copy files to.
        match b.cwd() {
            Some(c) => ui.label(RichText::new(c.display().to_string()).color(theme::path())),
            None => ui.label(RichText::new("Choose where to look.").color(theme::dim())),
        };
        let h = 48.0;
        let w = row_width(ui.available_width());
        ui.horizontal(|ui| {
            let b2 = |t: &str| egui::Button::new(t).min_size(egui::vec2(96.0, h));
            if ui.add_enabled(b.cwd().is_some(), b2("Up")).clicked() {
                up = true;
            }
            if ui.add_enabled(b.cwd().is_some(), b2("Refresh")).clicked() {
                refresh = true;
            }
            if ui.add(b2("Cancel")).clicked() {
                done = Some(Done::Cancelled);
            }
        });
        if self.spec.want == Want::File {
            let btn = egui::Button::new("Pick a file from storage...").min_size(egui::vec2(w, h));
            if ui.add(btn).clicked() {
                done = Some(Done::Storage(self.intent.clone(), self.spec.clone()));
            }
        }
        if b.want != Want::File {
            let n = b.selected.len();
            let label = match n {
                0 => "Use this folder".to_string(),
                n => format!("Use {n} selected"),
            };
            let ok = !b.use_folder().is_empty();
            let btn = egui::Button::new(RichText::new(label).strong()).min_size(egui::vec2(w, h));
            if ui.add_enabled(ok, btn).clicked() {
                done = Some(Done::Picked(self.intent.clone(), b.use_folder()));
            }
        }
        ui.separator();
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                // The rows' width inside the scroll bar, not the page's.
                let w = row_width(ui.available_width());
                // Long names are cut short at the rows' width too.
                ui.set_max_width(w);
                match b.cwd() {
                    None => {
                        for r in &b.roots {
                            let tag = if r.read_only { " (read only)" } else { "" };
                            let text = format!("{}{tag}\n{}", r.label, r.path.display());
                            // Left-aligned, like the folder rows below.
                            let btn = egui::Button::new(text)
                                .right_text("")
                                .min_size(egui::vec2(w, h))
                                .wrap_mode(egui::TextWrapMode::Wrap);
                            if ui.add(btn).clicked() {
                                go = Some(r.path.clone());
                            }
                            if let Some(why) = &r.unreadable {
                                ui.label(RichText::new(why).color(theme::dim()));
                            }
                        }
                    }
                    Some(_) => {
                        if let Some(e) = &b.error {
                            ui.label(RichText::new(e).color(theme::red()));
                        } else if let Some(hint) = b.empty_hint() {
                            ui.label(RichText::new(hint).color(theme::dim()));
                        } else if b.entries.is_empty() {
                            ui.label(RichText::new("Nothing to pick here.").color(theme::dim()));
                        }
                        for e in &b.entries {
                            let name = if e.is_dir {
                                format!("{}/", e.name)
                            } else {
                                e.name.clone()
                            };
                            let ticked = (e.is_dir && b.want != Want::File)
                                .then(|| b.selected.contains(&e.path));
                            let row = entry_row(ui, name, ticked, egui::vec2(w, h));
                            if row.tick.is_some_and(|r| r.changed()) {
                                tick = Some(e.path.clone());
                            }
                            if row.name.clicked() {
                                if e.is_dir {
                                    go = Some(e.path.clone());
                                } else {
                                    done = Some(Done::Picked(
                                        self.intent.clone(),
                                        vec![e.path.clone()],
                                    ));
                                }
                            }
                        }
                    }
                }
            });
        if up {
            self.browser.up();
        }
        if refresh {
            self.browser.refresh();
        }
        if let Some(d) = go {
            self.browser.open(&d);
        }
        if let Some(t) = tick {
            self.browser.toggle(&t);
        }
        done
    }
}

/// The widgets of one listed row.
struct Row {
    tick: Option<egui::Response>,
    name: egui::Response,
}

/// One row, `size.x` wide: a tick box when `ticked` is given, then the name.
fn entry_row(ui: &mut egui::Ui, name: String, ticked: Option<bool>, size: egui::Vec2) -> Row {
    ui.horizontal(|ui| {
        let mut tw = size.x;
        let tick = ticked.map(|mut on| {
            // A checkbox is at least `interact_size.y` square, which the
            // phone's scale makes larger than a row. A smaller slot would
            // spill left and shift every later row with it.
            let side = size.y.max(ui.spacing().interact_size.y);
            tw -= side + ui.spacing().item_spacing.x;
            let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::hover());
            ui.put(rect, egui::Checkbox::without_text(&mut on))
        });
        let btn = egui::Button::new(name)
            .right_text("")
            .min_size(egui::vec2(tw, size.y))
            .wrap_mode(egui::TextWrapMode::Truncate);
        let name = ui.add(btn);
        Row { tick, name }
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_end_inside_the_window() {
        assert_eq!(row_width(400.0), 400.0 - EDGE);
        assert_eq!(row_width(2000.0), MAX_WIDTH);
        assert_eq!(row_width(0.0), 0.0);
        let ctx = egui::Context::default();
        let mut over = f32::MAX;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_max_width(300.0);
            let right = ui.max_rect().left() + 300.0;
            let size = egui::vec2(300.0, 48.0);
            let row = entry_row(ui, "long name ".repeat(40), Some(false), size);
            over = row.name.rect.right() - right;
        });
        out.textures_delta.clear();
        assert!(over <= 0.5, "{over}");
    }

    #[test]
    fn ticked_rows_stay_aligned_with_large_touch_targets() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|s| s.spacing.interact_size = egui::Vec2::splat(80.0));
        let mut lefts = Vec::new();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let w = ui.available_width();
            let left = ui.max_rect().left();
            for n in ["a/", "b/", "c/"] {
                let row = entry_row(ui, n.into(), Some(false), egui::vec2(w, 48.0));
                lefts.push((row.tick.unwrap().rect.left() - left, row.name.rect.left()));
            }
        });
        out.textures_delta.clear();
        assert!(lefts[0].0 >= 0.0, "{lefts:?}");
        assert!(lefts.iter().all(|l| *l == lefts[0]), "{lefts:?}");
    }
}
