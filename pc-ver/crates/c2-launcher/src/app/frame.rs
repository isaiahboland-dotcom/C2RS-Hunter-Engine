//! Drawing one frame of the window: what happens before the panels are
//! drawn, the panels themselves, the windows over them, the page for the
//! current tab and the top bar.

use std::path::PathBuf;

use c2_mods::creator::CreatorProject;
use eframe::egui::{self, RichText};

use super::*;
use crate::creator::{import_wizard, Screen};

/// What Back does on the Creator tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CreatorBack {
    KeepEditing,
    CloseImportWizard,
    CloseModImport,
    AskUnsaved,
    ToHub,
    ToInstances,
}

/// The parts of the Creator that Back can close or leave.
#[derive(Debug, Clone, Copy, Default)]
struct CreatorOpen {
    asking: bool,
    import_wizard: bool,
    mod_import: bool,
    screen: Screen,
}

/// Dialogs close first, then the editor steps to the hub, then the hub to the
/// instances. `unsaved` is only asked when the editor is about to be left.
fn creator_back(open: CreatorOpen, unsaved: impl FnOnce() -> bool) -> CreatorBack {
    if open.asking {
        CreatorBack::KeepEditing
    } else if open.import_wizard {
        CreatorBack::CloseImportWizard
    } else if open.mod_import {
        CreatorBack::CloseModImport
    } else if open.screen == Screen::Hub {
        CreatorBack::ToInstances
    } else if unsaved() {
        CreatorBack::AskUnsaved
    } else {
        CreatorBack::ToHub
    }
}

/// Set while Back's question about unsaved Creator changes is up.
fn creator_ask_id() -> egui::Id {
    egui::Id::unique("creator-back-unsaved")
}

fn creator_asking(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(creator_ask_id()).unwrap_or(false))
}

fn set_creator_asking(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(creator_ask_id(), on));
}

/// Whether the open model or project differs from what is on disk. The
/// project keeps no dirty flag, so it is compared with a fresh read; a
/// project that cannot be read counts as unsaved.
fn creator_unsaved(state: &crate::creator::State) -> bool {
    // The model last shown is view state, not an edit.
    let edits = |p: &CreatorProject| {
        let mut p = p.clone();
        p.active_car = None;
        format!("{p:?}")
    };
    (state.car_dirty && state.car.is_some())
        || state.project.as_ref().is_some_and(|p| {
            CreatorProject::open(&p.root).map_or(true, |disk| edits(p) != edits(&disk))
        })
}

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
    /// changes), the Creator's dialogs, editor and hub, else the first-run
    /// page.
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
        } else if self.ui.tab == Tab::Creator && self.ui.sources.stage.is_none() {
            self.back_in_creator(ctx);
        } else {
            self.leave_sources();
        }
        ctx.request_repaint();
    }

    /// Back on the Creator tab, with no launcher dialog open.
    fn back_in_creator(&mut self, ctx: &egui::Context) {
        // The model picker and the full-screen viewer lie over the editor.
        if !creator_asking(ctx)
            && self.ui.creator.screen == Screen::Editor
            && self.ui.creator.close_viewer_overlay()
        {
            import_wizard::put_away_keyboard(ctx);
            return;
        }
        let c = &self.ui.creator;
        let open = CreatorOpen {
            asking: creator_asking(ctx),
            import_wizard: c.import_wizard.is_some(),
            mod_import: c.mod_import_dialog.is_some(),
            screen: c.screen,
        };
        let step = creator_back(open, || creator_unsaved(c));
        let c = &mut self.ui.creator;
        match step {
            CreatorBack::KeepEditing => set_creator_asking(ctx, false),
            CreatorBack::CloseImportWizard => {
                c.import_wizard = None;
                import_wizard::put_away_keyboard(ctx);
            }
            CreatorBack::CloseModImport => {
                c.mod_import_dialog = None;
                import_wizard::put_away_keyboard(ctx);
            }
            CreatorBack::AskUnsaved => set_creator_asking(ctx, true),
            CreatorBack::ToHub => self.creator_to_hub(),
            CreatorBack::ToInstances => self.ui.tab = Tab::Instances,
        }
    }

    /// The same as the editor's "< Projects".
    fn creator_to_hub(&mut self) {
        let c = &mut self.ui.creator;
        c.refresh_summary_for_active();
        c.model_picker = None;
        c.screen = Screen::Hub;
    }

    /// The question Back asks over unsaved Creator changes.
    fn creator_leave_dialog(&mut self, ctx: &egui::Context) {
        // "< Projects" sets this flag; it asks like Back when there are unsaved changes.
        if std::mem::take(&mut self.ui.creator.leave_requested) {
            if creator_unsaved(&self.ui.creator) {
                set_creator_asking(ctx, true);
            } else {
                self.creator_to_hub();
            }
        }
        if !creator_asking(ctx) {
            return;
        }
        if self.ui.tab != Tab::Creator || self.ui.creator.screen != Screen::Editor {
            set_creator_asking(ctx, false);
            return;
        }
        let (mut save, mut discard, mut keep) = (false, false, false);
        egui::Modal::new(egui::Id::unique("creator-leave-dialog")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 48.0).clamp(200.0, 420.0));
            ui.label(
                RichText::new("Save your changes?")
                    .color(theme::sand())
                    .strong(),
            );
            help(
                ui,
                "If you discard them, changes since the last save are lost.",
            );
            let size = egui::vec2(ui.available_width(), crate::touch::TOUCH);
            for (answer, label) in [
                (&mut save, "Save and exit"),
                (&mut discard, "Discard changes"),
                (&mut keep, "Keep editing"),
            ] {
                *answer = ui.add(egui::Button::new(label).min_size(size)).clicked();
            }
        });
        if !(save || discard || keep) {
            return;
        }
        set_creator_asking(ctx, false);
        if save {
            self.save_creator_and_leave();
        } else if discard {
            self.discard_creator_and_leave();
        }
        ctx.request_repaint();
    }

    /// Stays in the editor when something cannot be written.
    fn save_creator_and_leave(&mut self) {
        let c = &mut self.ui.creator;
        let mut saved = c
            .project
            .as_ref()
            .map_or(Ok(()), |p| p.save().map_err(|e| e.to_string()));
        if saved.is_ok() && c.car_dirty && c.car.is_some() {
            saved = c.save_car().map(|_| ());
        }
        match saved {
            Ok(()) => self.creator_to_hub(),
            Err(e) => self.ui.note = Some((format!("Not saved: {e}"), theme::red())),
        }
    }

    /// Drops the project and model held in memory; opening it from the hub
    /// reads it from disk again.
    fn discard_creator_and_leave(&mut self) {
        let c = &mut self.ui.creator;
        if let Some(disk) = c
            .project
            .as_ref()
            .and_then(|p| CreatorProject::open(&p.root).ok())
        {
            c.project = Some(disk);
        }
        self.creator_to_hub();
        let c = &mut self.ui.creator;
        c.project = None;
        c.car = None;
        c.car_path = None;
        c.car_dirty = false;
        c.export_report = None;
        c.last_import_report = None;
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
        // Always present on phones: a panel that appears only with the keyboard
        // shifts the ids of later widgets and drops focus from the tapped field.
        if self.ui.mode == Mode::Phone {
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
        if self.footer_gives_way() {
            return;
        }
        if self.keyboard_up() {
            keyboard::collapsed_bar(ui, "log-collapsed");
            return;
        }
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

    /// Whether the phone's keyboard has its room: the bars under the page
    /// give theirs up, or a landscape screen has none left for the page.
    fn keyboard_up(&self) -> bool {
        self.ui.mode == Mode::Phone && self.ui.keyboard.up()
    }

    /// Whether the footer makes room for a phone's Creator form, which has
    /// little left above the on-screen keyboard. A job's log and an error
    /// still show.
    fn footer_gives_way(&self) -> bool {
        let c = &self.ui.creator;
        self.ui.mode == Mode::Phone
            && self.ui.tab == Tab::Creator
            && self.ui.chooser.is_none()
            && self.ui.sources.stage.is_none()
            && (c.import_wizard.is_some()
                || (c.screen == Screen::Hub && c.mod_import_dialog.is_some()))
            && self.job.current().is_none()
            && self.ui.note.as_ref().is_none_or(|n| n.1 != theme::red())
    }

    /// The editor's bar, or Cancel while building, above the job log.
    fn action_bar(&mut self, ui: &mut egui::Ui) {
        if self.ui.tab.editing() && self.keyboard_up() {
            keyboard::collapsed_bar(ui, "edit-bar-collapsed");
        } else if self.ui.tab.editing() {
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
            // The phone's model import is a page of its own, so its fields
            // and buttons can scroll clear of the keyboard.
            if self.ui.mode == Mode::Phone
                && self.ui.tab == Tab::Creator
                && self.ui.creator.import_wizard.is_some()
            {
                self.import_page(ui, enabled);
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

    fn import_page(&mut self, ui: &mut egui::Ui, enabled: bool) {
        let mut actions = Vec::new();
        egui::ScrollArea::vertical()
            .id_salt("creator-import-page")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    import_wizard::show_page(&mut self.ui.creator, ui, &mut actions);
                });
                self.ui.keyboard.follow(ui);
            });
        self.apply_creator_actions(actions);
    }

    /// Dialogs, notices, previews and the popped-out log.
    fn windows_over(&mut self, ctx: &egui::Context) {
        self.dialogs(ctx);
        self.creator_leave_dialog(ctx);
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

#[cfg(test)]
mod tests {
    use super::super::operation_tests::launcher;
    use super::*;

    #[test]
    fn creator_back_closes_dialogs_before_leaving() {
        let step = |open, unsaved: bool| creator_back(open, || unsaved);
        let editor = CreatorOpen {
            screen: Screen::Editor,
            ..Default::default()
        };
        let all = CreatorOpen {
            asking: true,
            import_wizard: true,
            mod_import: true,
            ..editor
        };
        assert_eq!(step(all, true), CreatorBack::KeepEditing);
        let all = CreatorOpen {
            asking: false,
            ..all
        };
        assert_eq!(step(all, true), CreatorBack::CloseImportWizard);
        let all = CreatorOpen {
            import_wizard: false,
            ..all
        };
        assert_eq!(step(all, true), CreatorBack::CloseModImport);
        assert_eq!(step(editor, true), CreatorBack::AskUnsaved);
        assert_eq!(step(editor, false), CreatorBack::ToHub);
        assert_eq!(step(CreatorOpen::default(), true), CreatorBack::ToInstances);
    }

    fn press_back(app: &mut Launcher, ctx: &egui::Context) {
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::BrowserBack,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| app.back_key(ui.ctx()));
        out.textures_delta.clear();
    }

    #[test]
    fn back_walks_the_creator_and_asks_before_leaving_edits() {
        let t = crate::publish::tests::Temp::new();
        let project = CreatorProject::new_full_conversion(t.0.clone(), "fc", "FC");
        project.save().unwrap();
        let mut app = launcher();
        app.ui.tab = Tab::Creator;
        app.ui.creator.project = Some(CreatorProject::open(&t.0).unwrap());
        app.ui.creator.screen = Screen::Editor;
        let ctx = egui::Context::default();

        // Nothing changed: straight to the hub, then to the instances.
        press_back(&mut app, &ctx);
        assert_eq!(app.ui.creator.screen, Screen::Hub);
        assert_eq!(app.ui.tab, Tab::Creator);
        press_back(&mut app, &ctx);
        assert_eq!(app.ui.tab, Tab::Instances);

        app.ui.tab = Tab::Creator;
        app.ui.creator.screen = Screen::Editor;
        app.ui.creator.project.as_mut().unwrap().name = "Renamed".into();
        press_back(&mut app, &ctx);
        assert!(creator_asking(&ctx));
        // A second Back is "keep editing".
        press_back(&mut app, &ctx);
        assert!(!creator_asking(&ctx));
        assert_eq!(app.ui.creator.screen, Screen::Editor);
        assert_eq!(app.ui.creator.project.as_ref().unwrap().name, "Renamed");

        app.discard_creator_and_leave();
        assert_eq!(app.ui.creator.screen, Screen::Hub);
        assert!(app.ui.creator.project.is_none());
        assert_eq!(CreatorProject::open(&t.0).unwrap().name, "FC");
    }
}
