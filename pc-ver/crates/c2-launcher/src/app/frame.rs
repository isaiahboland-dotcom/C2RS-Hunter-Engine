//! Drawing one frame of the window: what happens before the panels are
//! drawn, the panels themselves, the windows over them, the page for the
//! current tab and the top bar.

use std::path::PathBuf;

use eframe::egui::{self, RichText};

use super::*;

impl eframe::App for Launcher {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        screen::fit_screen(&ctx, self.cfg.ui_scale);
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        self.window_events(&ctx);
        crate::pick::set_context(&ctx);
        self.poll_job();
        self.open_chooser();
        self.back_key(&ctx);
        self.handle_picks();
        self.route_dropped(&ctx, dropped);
        self.fix_step();
        self.lan_follow_outputs();
        self.recipe_page_step(&ctx);
        self.settle_tab();
        if self.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        self.bars(ui, &ctx);
        self.action_bar(ui);
        self.central(ui);
        self.windows_over(&ctx);
        if self.ui.mode == Mode::Phone {
            self.ui.keyboard.watch(&ctx);
        }
    }
}

impl Launcher {
    /// Closing the window, and leaving it: a preview does not stay up behind
    /// a window that is closing or in the background.
    fn window_events(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) {
            self.close_window();
        }
        let backgrounded = ctx.input(|i| {
            i.viewport().close_requested()
                || i.viewport().minimized == Some(true)
                || (self.ui.mode == Mode::Phone
                    && (!i.focused
                        || i.viewport().focused == Some(false)
                        || i.events
                            .iter()
                            .any(|e| matches!(e, egui::Event::WindowFocused(false)))))
        });
        if backgrounded {
            self.ui.previews.dismiss_all();
        }
    }

    /// The phone's Back key closes the topmost thing: the preview sheet,
    /// the chooser, an open list, a dialog, a window or an open mission of
    /// the editor, then the editor itself (asking first about unsaved
    /// changes), else the first-run page.
    pub(super) fn back_key(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.key_pressed(egui::Key::BrowserBack)) {
            return;
        }
        if self.ui.previews.has_modal() {
            self.ui.previews.dismiss_all();
        } else if self.ui.chooser.take().is_some() {
        } else if egui::Popup::is_any_open(ctx) {
            egui::Popup::close_all(ctx);
        } else if self.cancel_dialog() {
        } else if self.ui.recipe_edit.is_some() && self.ui.tab.editing() {
            self.back_in_editor(ctx);
        } else {
            self.leave_sources();
        }
        ctx.request_repaint();
    }

    /// Dropped files go to the welcome page while it shows.
    fn route_dropped(&mut self, ctx: &egui::Context, dropped: Vec<PathBuf>) {
        if self.ui.sources.stage == Some(sources::Stage::Welcome) {
            let at = ctx.input(|i| i.pointer.latest_pos());
            self.dropped_on_welcome(dropped, at);
        } else {
            self.dropped(dropped);
        }
    }

    /// Runs the open recipe page's work, and goes where it asks once ready.
    fn recipe_page_step(&mut self, ctx: &egui::Context) {
        let mut next = None;
        let busy = self.busy();
        if let Some(p) = &mut self.ui.recipe_page {
            p.dispatch(&mut self.job);
            if p.working() {
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
            } else if p.ready() && !busy {
                next = p.next.take();
            }
        }
        if let Some(destination) = next {
            self.use_recipe(destination == crate::instances::Destination::Play);
            if destination == crate::instances::Destination::PlayVr {
                self.play_vr();
            }
            if destination == crate::instances::Destination::PlayVanilla {
                self.play_vanilla();
            }
            self.ui.tab = match destination {
                crate::instances::Destination::Play
                | crate::instances::Destination::PlayVr
                | crate::instances::Destination::PlayVanilla => Tab::Instances,
                crate::instances::Destination::Windows => Tab::Windows,
                crate::instances::Destination::Android => Tab::Android,
                crate::instances::Destination::ThreeDs => Tab::ThreeDs,
                crate::instances::Destination::WiiU => Tab::WiiU,
            };
        }
    }

    /// Puts the tab in step with the editor, and closes the previews when the
    /// page under them changes.
    fn settle_tab(&mut self) {
        // Editing shows only the editor's pages; anything else leaves it.
        if self.ui.recipe_edit.is_some() && !self.ui.tab.editing() {
            self.ui.tab = Tab::BaseGame;
        } else if self.ui.recipe_edit.is_none() && self.ui.tab.editing() {
            self.ui.tab = Tab::Instances;
        }
        let has_recipe_edit = self.ui.recipe_edit.is_some();
        if self.ui.tab != self.ui.last_tab
            || self.ui.settings_section != self.ui.last_settings_section
            || has_recipe_edit != self.ui.had_recipe_edit
            || self.ui.chooser.is_some()
        {
            self.ui.previews.dismiss_all();
            self.ui.last_tab = self.ui.tab;
            self.ui.last_settings_section = self.ui.settings_section;
            self.ui.had_recipe_edit = has_recipe_edit;
        }
    }

    /// The top bar and the job log at the bottom.
    fn bars(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // The phone's system bars cover the window's edges: pad inside them.
        let [pad_top, pad_bottom, pad_left, pad_right] = if self.ui.mode == Mode::Phone {
            crate::phone::padding(crate::phone::system_insets(), ctx.pixels_per_point())
        } else {
            [0.0; 4]
        };
        let margin = |top: f32, bottom: f32| egui::Margin {
            left: (8.0 + pad_left).round().min(127.0) as i8,
            right: (8.0 + pad_right).round().min(127.0) as i8,
            top: (8.0 + top).round().min(127.0) as i8,
            bottom: (8.0 + bottom).round().min(127.0) as i8,
        };
        // The room under the window (the navigation bar, or the on-screen
        // keyboard, taller than a margin holds) is a panel of its own.
        if pad_bottom > 0.0 {
            egui::Panel::bottom("system-inset")
                .exact_size(pad_bottom)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(theme::panel()))
                .show(ui, |_| {});
        }
        egui::Panel::top("tabs")
            .frame(
                egui::Frame::new()
                    .fill(theme::panel())
                    .inner_margin(margin(pad_top, 0.0)),
            )
            .show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("log")
            .frame(
                egui::Frame::new()
                    .fill(theme::panel())
                    .inner_margin(margin(0.0, 0.0)),
            )
            .show(ui, |ui| {
                if let Some((n, c)) = &self.ui.note {
                    ui.label(RichText::new(n).color(*c));
                }
                match self.job.current() {
                    Some(j) => log_panel(ui, j, &mut self.ui.log_window),
                    None => help(ui, crate::touch::FOOTER_HINT.get()),
                }
            });
    }

    /// The editor's bar, or Cancel while building, above the job log.
    fn action_bar(&mut self, ui: &mut egui::Ui) {
        if self.ui.tab.editing() {
            egui::Panel::bottom("edit-bar")
                .frame(egui::Frame::new().fill(theme::panel_hi()).inner_margin(8.0))
                .show(ui, |ui| self.edit_bar(ui));
        } else if self.ui.tab.building() {
            egui::Panel::bottom("build-bar")
                .frame(egui::Frame::new().fill(theme::panel_hi()).inner_margin(8.0))
                .show(ui, |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Cancel").size(16.0))
                                .min_size(egui::vec2(120.0, 30.0)),
                        )
                        .on_hover_text("Back to the instances.")
                        .clicked()
                    {
                        self.go_home();
                    }
                });
        }
    }

    /// The chooser, the first-run pages or the current tab's page.
    fn central(&mut self, ui: &mut egui::Ui) {
        // The editor's own jobs (reading its game, pinning) leave it usable.
        let editor_job = self
            .ui
            .recipe_edit
            .as_ref()
            .is_some_and(|e| e.reading() || e.working());
        // Batch build keeps its Interrupt button while its job runs.
        let enabled = !self.busy() || editor_job || self.ui.tab == Tab::Batch;
        egui::CentralPanel::default().show(ui, |ui| {
            if self.ui.chooser.is_some() {
                self.chooser_page(ui);
                return;
            }
            if self.ui.sources.stage.is_some() {
                // The first-run pages scroll like every other page, so the
                // buttons at their foot are reachable on a short screen.
                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        self.sources_page(ui);
                        if self.ui.mode == Mode::Phone {
                            self.ui.keyboard.follow(ui);
                        }
                    });
                return;
            }
            // The hands editor and the Creator 3D workshop fill the page.
            if self.ui.tab == Tab::Hands
                || (self.ui.tab == Tab::Creator && self.ui.creator.wants_full_bleed())
            {
                ui.add_enabled_ui(enabled, |ui| self.page(ui));
                return;
            }
            egui::ScrollArea::vertical()
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.add_enabled_ui(enabled, |ui| self.page(ui));
                    if self.ui.mode == Mode::Phone {
                        self.ui.keyboard.follow(ui);
                    }
                });
        });
    }

    /// Dialogs, notices, previews and the popped-out log.
    fn windows_over(&mut self, ctx: &egui::Context) {
        self.dialogs(ctx);
        self.hands_offer_dialog(ctx);
        self.update_notice(ctx);
        self.update_dialog(ctx);
        self.whats_new(ctx);
        self.repair_prompt(ctx);
        self.ui.previews.show_overlays(ctx);
        if let Some(j) = self.job.current() {
            log_popout_window(ctx, j, &mut self.ui.log_window, &mut self.ui.note);
        } else {
            self.ui.log_window = false;
        }
    }

    /// The page for the current tab.
    pub(super) fn page(&mut self, ui: &mut egui::Ui) {
        match self.ui.tab {
            Tab::Instances => self.instances_tab(ui),
            Tab::Settings => self.settings_tab(ui),
            Tab::Batch => self.batch_tab(ui),
            Tab::Creator => self.creator_tab(ui),
            Tab::BaseGame | Tab::AddOns | Tab::Balance | Tab::Advanced => self.edit_tab(ui),
            Tab::Hands => self.hands_tab(ui),
            Tab::Build => self.build_pick_tab(ui),
            Tab::Windows => self.windows_tab(ui),
            Tab::Android => self.android_tab(ui),
            Tab::ThreeDs => self.three_ds_tab(ui),
            Tab::WiiU => self.wiiu_tab(ui),
        }
        self.console_stale_confirm(ui.ctx());
        self.skip_probe_ui(ui.ctx());
    }

    /// The title and the tabs of the current screen: Instances and
    /// Settings at home, the editor's pages while editing, none while
    /// building (Cancel at the bottom goes back).
    pub(super) fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("C2RS")
                    .size(22.0)
                    .color(theme::gold())
                    .strong(),
            );
            ui.add_space(16.0);
            let tabs: Vec<(Tab, &str)> = if let Some(e) = &self.ui.recipe_edit {
                ui.label(
                    RichText::new(format!(
                        "Editing {}",
                        crate::instances::display_name(&e.recipe)
                    ))
                    .size(16.0)
                    .color(theme::sand()),
                );
                ui.add_space(12.0);
                let mut t = vec![(Tab::BaseGame, "Base game"), (Tab::AddOns, "Add-ons")];
                // The Wii U reads the game's files as they are: no balance yet.
                if self.ui.mode != Mode::WiiU {
                    t.push((Tab::Balance, "Balance"));
                }
                if settings::shows_advanced_tab(self.ui.mode, self.cfg.show_advanced) {
                    t.push((Tab::Advanced, "Advanced"));
                }
                t
            } else if self.ui.tab.building() {
                let name = self.active_recipe().map(|r| r.id()).unwrap_or_default();
                let platform = match self.ui.tab {
                    Tab::Windows => "Windows",
                    Tab::Android => "Android",
                    Tab::ThreeDs => "3DS",
                    Tab::WiiU => "Wii U",
                    _ => "",
                };
                ui.label(
                    RichText::new(format!("Build {platform}"))
                        .size(16.0)
                        .color(theme::sand()),
                );
                if !name.is_empty() && self.ui.tab != Tab::Build {
                    ui.label(RichText::new(name).color(theme::dim()));
                }
                Vec::new()
            } else {
                home_tabs(self.ui.mode)
            };
            for (t, name) in tabs {
                let col = if self.ui.tab == t {
                    theme::gold()
                } else {
                    theme::text()
                };
                if ui
                    .selectable_label(self.ui.tab == t, RichText::new(name).size(16.0).color(col))
                    .clicked()
                {
                    self.ui.tab = t;
                    // A tab leaves the first-run page it was drawn over.
                    self.leave_sources();
                }
            }
            if let Some((lan, port, _)) = self.ui.lan.running() {
                ui.add_space(12.0);
                let label = RichText::new(format!("LAN sharing on ({}:{})", lan.address, port))
                    .size(13.0)
                    .color(theme::green())
                    .strong();
                if self.ui.tab.editing() || self.ui.tab.building() {
                    ui.label(label)
                        .on_hover_text("Send games to consoles is on (Settings).");
                } else if ui
                    .selectable_label(false, label)
                    .on_hover_text("Send games to consoles is on (Settings).")
                    .clicked()
                {
                    self.ui.tab = Tab::Settings;
                }
            }
        });
    }
}

/// The home screen's tabs.
pub(crate) fn home_tabs(mode: Mode) -> Vec<(Tab, &'static str)> {
    let mut tabs = vec![(Tab::Instances, "Instances"), (Tab::Creator, "Creator")];
    if mode != Mode::Phone {
        tabs.push((Tab::Batch, "Batch build"));
    }
    tabs.push((Tab::Settings, "Settings"));
    tabs
}
