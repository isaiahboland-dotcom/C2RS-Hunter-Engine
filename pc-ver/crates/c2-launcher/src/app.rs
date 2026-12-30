//! The launcher window (owner, 2026-11-05): a home screen of instances and
//! Settings; editing an instance shows its Base game, Add-ons and Balance
//! pages; Build asks for the platform and shows only its page. The job log
//! is at the bottom.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Color32, RichText};

use crate::config::{describe_game, install_name, AddOn, Config, MenuStyle, RecipeUse, Target};
use crate::jobs::{is_archive, Step};
use crate::theme;
use crate::{find_tool, Mode};
#[cfg(test)]
pub(crate) use frame::home_tabs;
use job_log::{log_panel, log_popout_window};
use widgets::{art_picker, big_button, build_button, heading};

use crate::jobs::ApkTarget;
mod addon_repair;
mod android;
mod animals;
mod apk_choice;
mod apk_repair;
mod apk_target;
mod backup;
mod batch;
mod builds;
mod cache;
mod console_stale;
mod creator;
mod dhc_hint;
mod edit;
mod frame;
#[cfg(feature = "hands-editor")]
mod hands_offer;
mod skip_probe;
#[cfg(not(feature = "hands-editor"))]
mod hands_offer {
    //! Without the weapon hands editor a shared recipe's hands file is not offered.
    use super::*;

    impl Launcher {
        pub(super) fn offer_hands(&mut self, _from: &Path, _to: &Path) {}

        pub(super) fn hands_offer_dialog(&mut self, _ctx: &egui::Context) {}
    }
}
mod home;
mod job_log;
mod keyboard;
mod lan;
mod menu;
mod multi_trophy;
mod multiplayer;
mod new_instance;
pub(crate) use new_instance::create as write_new;
mod other_games;
mod phone;
mod picks;
mod picture;
mod plan;
mod play;
mod recipes;
mod screen;
mod settings;
mod setup;
mod sources;
pub(crate) mod standalones;
mod storage;
mod survival;
mod three_ds;
mod tuning;
mod update;
mod update_notice;
mod vanilla;
mod widgets;
mod wiiu;
mod windows;

pub(crate) use screen::steam_game_mode;
pub(crate) use vanilla::play_vanilla_hint;
pub(crate) use widgets::{help, hover_or_note, panel, phone_size, style};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    /// The home screen.
    Instances,
    Settings,
    /// Building several instances at once (not on the phone).
    Batch,
    /// C2RS Creator Suite (desktop editor; streamlined viewer on phone).
    Creator,
    /// Editing an instance.
    BaseGame,
    AddOns,
    Balance,
    /// Experimental options, shown when enabled in Settings.
    Advanced,
    /// The weapon hands editor, filling the page (opened from Advanced or
    /// an instance's Options).
    Hands,
    /// Building an instance: the platform, then its page.
    Build,
    Windows,
    Android,
    ThreeDs,
    WiiU,
}

impl Tab {
    fn editing(self) -> bool {
        matches!(
            self,
            Tab::BaseGame | Tab::AddOns | Tab::Balance | Tab::Advanced | Tab::Hands
        )
    }

    fn building(self) -> bool {
        matches!(
            self,
            Tab::Build | Tab::Windows | Tab::Android | Tab::ThreeDs | Tab::WiiU
        )
    }
}

/// Configuration, presentation state, and one owner of asynchronous work.
pub struct Launcher {
    cfg: Config,
    ui: View,
    job: crate::jobs::Handle,
    cache: cache::Cache,
    /// The update check's state (`app/update.rs`).
    update: update::Stage,
}

/// Presentation data only; workers and completion receivers belong to jobs.
struct View {
    mode: Mode,
    tab: Tab,
    /// The Settings page's section on show.
    settings_section: settings::Section,
    note: Option<(String, Color32)>,
    balance: crate::balance::Editor,
    recipe_page: Option<crate::recipe_page::Page>,
    recipe_edit: Option<crate::recipe_edit::Editor>,
    instances: crate::instances::List,
    /// The instance whose platform is being picked after Build.
    build_for: Option<PathBuf>,
    /// Fix missing, while it runs.
    fixing: Option<home::Fixing>,
    dialog: Option<home::Dialog>,
    /// A weapon hands file that came with an imported recipe, to preview.
    #[cfg(feature = "hands-editor")]
    hands_offer: Option<hands_offer::Offer>,
    /// The Install over adb confirmation is showing.
    adb_confirm: bool,
    /// The engine APK is older than its source: the source tree to rebuild it
    /// from, while the Build Android package question is showing.
    engine_confirm: Option<PathBuf>,
    /// The 3DS or Wii U app is older than its source: the question before
    /// building with it.
    console_stale: Option<(crate::console_stale::Console, PathBuf)>,
    /// The 3DS build's skipped-missions check, then its question.
    skip_probe: Option<skip_probe::Probe>,
    /// The instance a phone UI overlay is being extracted for.
    apk_ui_for: Option<PathBuf>,
    /// What the player answered for the APK being read (`apk_choice.rs`).
    apk_keep: Option<apk_choice::Keep>,
    /// The phone's file chooser, while it is open (never on desktop).
    chooser: Option<crate::chooser::Chooser>,
    storage: storage::Storage,
    /// Sending console builds over the local network; off at start.
    lan: crate::lan::Share,
    /// The script mods as Settings last read them.
    scripts: Option<Vec<crate::scripts::ScriptEntry>>,
    /// Their folder: [`crate::scripts::dir`] (a folder of their own in
    /// tests).
    scripts_dir: PathBuf,
    /// Multiplayer launch options forwarded to `c2-pc play`.
    multiplayer: multiplayer::MultiplayerLaunch,
    /// Whether the bottom job log is popped out into a separate window.
    log_window: bool,
    /// The first-run screens, the repair prompt and what's new.
    sources: sources::SourcesUi,
    /// The Batch build page.
    batch: batch::Batch,
    /// The Creator Suite tab.
    creator: crate::creator::State,
    /// Interactive setting preview hover peeks and modal player.
    previews: crate::setting_previews_ui::SettingPreviewUi,
    /// Last active tab, used to dismiss previews when navigating away.
    last_tab: Tab,
    /// The phone's on-screen keyboard.
    keyboard: keyboard::Keyboard,
    /// Last active Settings section, used to dismiss previews when switching.
    last_settings_section: settings::Section,
    /// Whether the recipe editor was open on the previous frame.
    had_recipe_edit: bool,
}

impl View {
    /// A window with nothing open or read yet.
    fn blank(mode: Mode) -> Self {
        Self {
            mode,
            tab: Tab::Instances,
            settings_section: Default::default(),
            note: None,
            balance: Default::default(),
            recipe_page: None,
            recipe_edit: None,
            instances: Default::default(),
            build_for: None,
            fixing: None,
            dialog: None,
            #[cfg(feature = "hands-editor")]
            hands_offer: None,
            adb_confirm: false,
            engine_confirm: None,
            console_stale: None,
            skip_probe: None,
            apk_ui_for: None,
            apk_keep: None,
            chooser: None,
            storage: Default::default(),
            lan: Default::default(),
            scripts: None,
            scripts_dir: PathBuf::new(),
            multiplayer: Default::default(),
            log_window: false,
            sources: Default::default(),
            batch: Default::default(),
            creator: Default::default(),
            previews: crate::setting_previews_ui::SettingPreviewUi::load_default(),
            keyboard: Default::default(),
            last_tab: Tab::Instances,
            last_settings_section: Default::default(),
            had_recipe_edit: false,
        }
    }
}

/// Why `game` can't be built from, if it can't.
fn game_blocker(game: Option<&Path>, instance: bool) -> Option<String> {
    match game {
        None if instance => {
            Some("the instance has no game: Edit it and choose its base game".into())
        }
        None => Some("pick an instance to build on the Instances page".into()),
        Some(g) if describe_game(g).is_none() => {
            Some(format!("no game (a HUNTDAT folder) in {}", g.display()))
        }
        Some(_) => None,
    }
}

impl Launcher {
    pub fn new(cc: &eframe::CreationContext<'_>, mode: Mode) -> Self {
        crate::game_cfg::apply_language();
        // Asked first: loading can set a broken file aside.
        let new_player = update_notice::new_player(&crate::config::data_dir());
        let (mut cfg, unread) = Config::load();
        if new_player {
            update_notice::mark_all_seen(&mut cfg.notices_seen);
        }
        theme::set_look(cfg.look);
        style(&cc.egui_ctx);
        let pending = crate::publish::pending(&crate::config::data_dir());
        let unfinished = (!pending.is_empty()).then(|| format!("Unfinished install transactions: {}. Inspect data (new output) and previous (backup); close other launchers before recovery.", pending.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", ")));
        let (mut balance, unread_balance) = crate::balance::Editor::load();
        let notes: Vec<String> = unread
            .into_iter()
            .chain(unread_balance)
            .chain(unfinished)
            .collect();
        balance.mobile = cfg_mobile(&cfg);
        let ui = View {
            note: (!notes.is_empty()).then(|| (notes.join("\n"), theme::red())),
            balance,
            scripts_dir: crate::scripts::dir(),
            sources: sources::SourcesUi::at_start(&mut cfg, new_player),
            ..View::blank(mode)
        };
        let update = update::Stage::at_start(cfg.check_updates);
        Self {
            cfg,
            ui,
            job: Default::default(),
            cache: Default::default(),
            update,
        }
    }

    fn poll_job(&mut self) {
        if let Some(result) = self.job.poll() {
            match result {
                Ok(crate::jobs::Completion::Imported { out }) => self.import_done(out, None),
                Ok(crate::jobs::Completion::ApkImported(i)) => self.apk_import_done(*i),
                Ok(crate::jobs::Completion::BaseMatch(m)) => {
                    if let Some(editor) = &mut self.ui.recipe_edit {
                        let (game, id) = *m;
                        editor.base_matched(game, id);
                    }
                }
                Ok(crate::jobs::Completion::RecipeBalance(read)) => {
                    if let Some(editor) = &mut self.ui.recipe_edit {
                        let (values, game) = *read;
                        editor.values_read(values, game);
                    }
                }
                #[cfg(feature = "hands-editor")]
                Ok(crate::jobs::Completion::HandsWeapons(list)) => {
                    if let Some(editor) = &mut self.ui.recipe_edit {
                        editor.hands_weapons_read(list);
                    }
                }
                Ok(crate::jobs::Completion::VariantCatalog(catalog)) => {
                    if let Some(editor) = &mut self.ui.recipe_edit {
                        editor.catalog_read(*catalog);
                    }
                }
                Ok(crate::jobs::Completion::AddonCollisions(names)) => {
                    if let Some(editor) = &mut self.ui.recipe_edit {
                        editor.collisions_read(names);
                    }
                }
                Ok(crate::jobs::Completion::AreaOverview(picture)) => {
                    if let Some(editor) = &mut self.ui.recipe_edit {
                        let (area, rgba) = *picture;
                        editor.overview_read(area, rgba);
                    }
                }
                Ok(crate::jobs::Completion::ApkBase { out, apk, target }) => {
                    self.apk_base_done(out, &apk, target)
                }
                Ok(crate::jobs::Completion::ApkRepair(question)) => {
                    self.ui.dialog = Some(home::Dialog::ApkRepair(*question));
                }
                Ok(crate::jobs::Completion::AddonRepair(question)) => {
                    self.addon_apks_checked(*question)
                }
                Ok(crate::jobs::Completion::AddonsRebuilt(r)) => self.addons_rebuilt(*r),
                Ok(crate::jobs::Completion::ApkUi { out, apk, game_id }) => {
                    self.keep_chosen_apk(&apk, game_id);
                    self.apk_ui_done(out)
                }
                Ok(crate::jobs::Completion::OverlayRebuilt(r)) => self.overlay_rebuilt(*r),
                Ok(crate::jobs::Completion::Pinned(pinned)) => {
                    if let Some(editor) = &mut self.ui.recipe_edit {
                        let (kind, entry, dir) = *pinned;
                        editor.pinned(kind, entry, dir);
                    }
                }
                Ok(crate::jobs::Completion::ReuseChecked(checked)) => {
                    if let Some(editor) = &mut self.ui.recipe_edit {
                        let (key, verdict) = *checked;
                        editor.reuse_checked(key, verdict);
                    }
                }
                Ok(crate::jobs::Completion::Recipe(messages)) => {
                    if let Some(page) = &mut self.ui.recipe_page {
                        page.apply(messages);
                    }
                }
                Ok(crate::jobs::Completion::Addons(paths)) => self.add_addons(paths),
                Ok(crate::jobs::Completion::Played(p)) => {
                    let (instance, secs, error) = *p;
                    self.played(instance, secs, error);
                }
                Ok(crate::jobs::Completion::PlayedOther(p)) => {
                    let (id, secs, error) = *p;
                    self.played_other(&id, secs, error);
                }
                Ok(crate::jobs::Completion::BackupClone(made)) => {
                    let (from, made) = *made;
                    self.backup_clone_done(&from, made);
                }
                Ok(crate::jobs::Completion::Saved(saved)) => {
                    let (r, u) = *saved;
                    self.saving_done(r, u);
                }
                Ok(crate::jobs::Completion::Sources(report)) => self.sources_report(*report),
                Ok(crate::jobs::Completion::BatchChecked(found)) => self.batch_checked(found),
                Ok(crate::jobs::Completion::BatchMissions(found)) => self.batch_missions(found),
                Ok(crate::jobs::Completion::CreatorExport(res)) => match res {
                    Ok(report) => {
                        let errs = report.errors();
                        let warns = report.warnings();
                        let col = if errs > 0 {
                            theme::red()
                        } else if warns > 0 {
                            theme::warn()
                        } else {
                            theme::gold()
                        };
                        self.ui.creator.export_report = Some(report);
                        self.ui.note = Some((
                            format!("Export finished ({errs} error(s), {warns} warning(s))."),
                            col,
                        ));
                    }
                    Err(e) => {
                        self.ui.note = Some((format!("Export failed: {e}"), theme::red()));
                    }
                },
                Ok(crate::jobs::Completion::CreatorModImport(res)) => match *res {
                    Ok((proj, report)) => {
                        let mut actions = Vec::new();
                        self.ui
                            .creator
                            .on_mod_import_finished(proj, report, &mut actions);
                        self.apply_creator_actions(actions);
                    }
                    Err(e) => {
                        self.ui.note = Some((
                            format!("{}{e}", crate::creator::IMPORT_FAILED),
                            theme::red(),
                        ));
                    }
                },
                Err(e) => {
                    let e = if self.ui.batch.stopped() {
                        "Interrupted.".into()
                    } else {
                        e
                    };
                    self.ui.apk_keep = None;
                    self.sources_job_failed();
                    if let Some(editor) = &mut self.ui.recipe_edit {
                        editor.failed(&e);
                    }
                    if let Some(page) = &mut self.ui.recipe_page {
                        page.failed(&e);
                    }
                    self.ui.note = Some((e, theme::red()));
                }
            }
        }
    }

    fn start_job(&mut self, title: impl Into<String>, steps: Vec<Step>) {
        if let Err(e) = self.job.start(title, steps) {
            self.ui.note = Some((e, theme::red()));
        }
    }

    /// This launcher builds for the 3DS (the full one, or the 3DS builder).
    fn shows_3ds(&self) -> bool {
        !matches!(self.ui.mode, Mode::WiiU | Mode::Phone)
    }

    fn shows_wiiu(&self) -> bool {
        !matches!(self.ui.mode, Mode::ThreeDs | Mode::Phone)
    }

    fn save(&mut self) {
        self.cfg.remember_builds();
        let told = self.cfg.store();
        self.report_save("Settings", told);
    }

    /// Shows what a settings save has to say, if anything.
    fn report_save(&mut self, what: &str, saved: Result<Option<String>, String>) {
        let told = saved.unwrap_or_else(|e| Some(format!("{what} not saved: {e}")));
        if let Some(m) = told {
            self.ui.note = Some((m, theme::red()));
        }
    }

    fn busy(&self) -> bool {
        self.job.busy()
    }

    fn can_start_operation(&mut self) -> bool {
        if self.busy() || self.ui.skip_probe.is_some() {
            self.ui.note = Some((
                "Wait for the current operation to finish.".into(),
                theme::red(),
            ));
            false
        } else {
            true
        }
    }

    fn instance_build_heading(&mut self, ui: &mut egui::Ui) {
        if let Some(r) = self.active_recipe() {
            ui.label(RichText::new(format!("Instance: {}", r.id())).color(theme::section()));
            help(ui, "Rebuilds from the saved recipe using the current tools and app. Output choices are remembered for this instance.");
        }
    }

    /// Why a package build button is greyed out, in a sentence under it:
    /// a task running, no saved instance in use, or no output folder.
    fn build_blocker(&self, output_set: bool) -> Option<&'static str> {
        if self.busy() {
            Some("Waiting for the running task to finish.")
        } else if self.active_recipe().is_none() {
            Some("Choose a saved instance first (Home page).")
        } else if !output_set {
            Some("Choose an output folder first.")
        } else {
            None
        }
    }

    fn dropped(&mut self, files: Vec<PathBuf>) {
        if files.is_empty() {
            return;
        }
        let first = files[0].clone();
        if self.ui.tab == Tab::Creator {
            let mut actions = Vec::new();
            self.ui.creator.on_drop(&files, &mut actions);
            self.apply_creator_actions(actions);
            return;
        }
        let ext_is =
            |p: &PathBuf, e: &str| p.extension().is_some_and(|x| x.eq_ignore_ascii_case(e));
        if self.ui.recipe_edit.is_some() {
            self.dropped_on_editor(files);
            return;
        }
        if !self.can_start_operation() {
            return;
        }
        // A recipe opens its page; while it is open, folders dropped are
        // looked through for its entries, and an APK is its game.
        if ext_is(&first, "toml") {
            self.open_recipe(first);
            return;
        }
        if let Some(p) = &mut self.ui.recipe_page {
            if ext_is(&first, "apk") && p.is_apk_base() {
                self.apk_chosen(first, apk_choice::Making::BaseGame);
                return;
            }
            if files.iter().all(|f| f.is_dir()) {
                p.scan(files);
                p.dispatch(&mut self.job);
                return;
            }
        }
        self.ui.note = Some((
            "To add a game or add-ons, open an instance with Edit (or make a new one) and drop \
             them there."
                .into(),
            theme::text(),
        ));
    }

    /// Dropped while editing: an APK or a game folder on the Base game page
    /// is the base game; folders elsewhere are added as add-ons.
    fn dropped_on_editor(&mut self, files: Vec<PathBuf>) {
        let busy = self.busy();
        let Some(e) = &mut self.ui.recipe_edit else {
            return;
        };
        if busy || e.working() {
            self.ui.note = Some((
                "Wait for the current operation to finish.".into(),
                theme::red(),
            ));
            return;
        }
        let first = files[0].clone();
        // A weapon hands file on the editor or the Advanced page: previewed.
        if matches!(self.ui.tab, Tab::Hands | Tab::Advanced)
            && first
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("txt"))
        {
            if let Err(msg) = e.hands_import_file(first) {
                self.ui.note = Some((msg, theme::red()));
            }
            return;
        }
        if first
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("apk"))
        {
            self.ui.tab = Tab::BaseGame;
            self.apk_chosen(first, apk_choice::Making::BaseGame);
            return;
        }
        if self.ui.tab == Tab::BaseGame && describe_game(&first).is_some() {
            e.set_game(first);
            return;
        }
        let (dirs, other): (Vec<PathBuf>, Vec<PathBuf>) =
            files.into_iter().partition(|f| f.is_dir());
        if !other.is_empty() {
            self.ui.note = Some((
                "Only folders can be added here: unpack archives (.zip, .rar, .7z) first.".into(),
                theme::red(),
            ));
        }
        if !dirs.is_empty() {
            e.queue_pins(crate::recipe_edit::Kind::AddOn, dirs);
            self.ui.tab = Tab::AddOns;
        }
    }
}

/// The mobile values file the config names, if it reads.
fn cfg_mobile(cfg: &Config) -> Option<c2_mods::balance::Balance> {
    cfg.mobile_values
        .as_deref()
        .and_then(|p| c2_mods::balance::Balance::load(p).ok())
}

#[cfg(test)]
mod operation_tests;
