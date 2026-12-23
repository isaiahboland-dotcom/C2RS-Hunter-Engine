//! The build buttons: each plans its steps (`plan.rs`) and starts them.
use super::*;

impl Launcher {
    pub(super) fn console_script_mod_blocker(&self) -> Option<String> {
        let check = |dir: &std::path::Path| c2_mods::script_mod::refusal(dir);
        if let Some(r) = self.active_recipe() {
            return self
                .recipe_game_with_overlays(r)
                .iter()
                .map(PathBuf::as_path)
                .chain(r.folders.values().map(PathBuf::as_path))
                .find_map(check);
        }
        self.cfg
            .base
            .iter()
            .chain(&self.cfg.overlays)
            .map(PathBuf::as_path)
            .find_map(check)
            .or_else(|| {
                self.cfg
                    .enabled_addons()
                    .iter()
                    .map(PathBuf::as_path)
                    .find_map(check)
            })
            .or_else(|| {
                self.cfg
                    .enabled_standalones()
                    .iter()
                    .map(PathBuf::as_path)
                    .find_map(check)
            })
    }

    pub(super) fn build_3ds(&mut self) {
        if !self.can_start_operation() {
            return;
        }
        if self.ask_if_console_stale(crate::console_stale::Console::ThreeDs) {
            return;
        }
        self.build_3ds_now(None);
    }

    /// Builds the install; `rebuild` first rebuilds the app from source.
    pub(super) fn build_3ds_now(&mut self, rebuild: Option<Step>) {
        if !self.can_start_operation() {
            return;
        }
        let skip_dir = crate::config::data_dir().join("skip-lists");
        match self.plan_3ds(&skip_dir) {
            Ok(mut plan) => {
                if let Some(step) = rebuild {
                    plan.steps.insert(0, step);
                }
                self.probe_then_build(plan.title, plan.steps, plan.probe, plan.files);
            }
            Err(e) => self.ui.note = Some((e.why(), theme::red())),
        }
    }

    pub(super) fn build_benchmark(&mut self) {
        if !self.can_start_operation() {
            return;
        }
        let tools = self.cfg.tools.clone();
        let (Some(cook), Some(app)) = (
            find_tool("c2-cook", tools.as_deref()),
            find_tool("c2-3ds.3dsx", tools.as_deref()),
        ) else {
            self.ui.note = Some((
                "c2-cook or c2-3ds.3dsx not found: set the tools folder in Settings.".into(),
                theme::red(),
            ));
            return;
        };
        let (Some(game), Some(out)) = (self.cfg.base.clone(), self.cfg.three_ds.out.clone()) else {
            return;
        };
        let instances = self.active_recipe().into_iter().chain(&self.cfg.remembered);
        let name = crate::benchmark::game_name(&game, instances);
        let source = crate::benchmark::Source::Game(&game, name);
        let steps = crate::benchmark::steps(cook, app, source, &out, self.cfg.three_ds.target);
        self.start_job("Building the 3DS benchmark", steps);
    }

    /// The base game's files and the Wii U app onto the SD card
    /// (`crate::wiiu`).
    /// The Wii U installs the tab's choices make: (folder, title, `c2-cook`
    /// arguments). Both formats support separate named installs.
    pub(super) fn wiiu_installs(&self) -> Vec<(String, String, Vec<String>)> {
        self.wiiu_default_installs()
            .into_iter()
            .map(|(key, title, args)| {
                let title = self
                    .cfg
                    .wiiu
                    .names
                    .get(&key)
                    .filter(|n| !n.trim().is_empty())
                    .map(|n| n.trim().to_string())
                    .unwrap_or(title);
                let name = crate::wiiu::folder_name(
                    &key,
                    self.cfg.wiiu.names.get(&key).map(String::as_str),
                );
                (name, title, args)
            })
            .collect()
    }

    pub(super) fn wiiu_default_installs(&self) -> Vec<(String, String, Vec<String>)> {
        if let Some(r) = self.active_recipe() {
            if !self.cfg.wiiu.addons {
                return Vec::new();
            }
            let games = self.recipe_game_with_overlays(r);
            let Ok(input) = crate::console::RecipeInput::new(
                r,
                &games,
                &crate::config::data_dir().join("recipes"),
                self.cfg.base_accepted(&r.path, r.game.as_deref()),
                &self.cfg.accept_overlay_args(r),
            ) else {
                return Vec::new();
            };
            let mut args = input.cook_args();
            args.extend(self.balance_args());
            args.extend(self.cook_extras());
            let title = c2_mods::recipe::Recipe::load(&r.path)
                .map(|r| r.recipe.name)
                .unwrap_or_else(|_| r.id());
            return vec![(install_name(&r.id()), title, args)];
        }
        let Some(base) = self.cfg.base.clone() else {
            return Vec::new();
        };
        let w = &self.cfg.wiiu;
        let game = |root: &std::path::Path| vec!["--game".to_string(), root.display().to_string()];
        let extras = self.cook_extras();
        let addons = self.cfg.enabled_addons();
        let modded = !addons.is_empty() || !self.cfg.overlays.is_empty();
        let (folder, title) = crate::config::base_install(&base);
        let mut v = Vec::new();
        if w.original {
            let mut a = game(&base);
            a.extend(extras.clone());
            if !modded {
                a.extend(self.balance_args());
            }
            v.push((folder.to_string(), title.to_string(), a));
        }
        if w.addons && modded {
            let mut a = game(&base);
            for o in &self.cfg.overlays {
                a.extend(["--overlay".to_string(), o.display().to_string()]);
            }
            for m in addons {
                a.extend(["--mod".to_string(), m.display().to_string()]);
            }
            a.extend(self.balance_args());
            a.extend(extras.clone());
            v.push((format!("{folder}-addons"), format!("{title} Add-ons"), a));
        }
        if w.standalones {
            for s in self.cfg.enabled_standalones() {
                let Some(root) = c2_mods::pack::find_game_root(&s) else {
                    continue;
                };
                let title = s
                    .file_name()
                    .map_or_else(|| "Carnivores".into(), |n| n.to_string_lossy().into_owned());
                let mut a = game(&root);
                a.extend(extras.clone());
                v.push((install_name(&c2_mods::manifest::slug(&title)), title, a));
            }
        }
        v
    }

    pub(super) fn build_wiiu(&mut self) {
        if !self.can_start_operation() {
            return;
        }
        if self.ask_if_console_stale(crate::console_stale::Console::WiiU) {
            return;
        }
        self.build_wiiu_now(None);
    }

    /// Builds the installs; `rebuild` first rebuilds the app from source.
    pub(super) fn build_wiiu_now(&mut self, rebuild: Option<Step>) {
        if !self.can_start_operation() {
            return;
        }
        match self.plan_wiiu() {
            Ok(mut steps) => {
                if let Some(step) = rebuild {
                    steps.insert(0, step);
                }
                self.start_job("Building the Wii U installs", steps);
            }
            Err(e) => {
                let why = e.why();
                if why != plan::NO_SD {
                    self.ui.note = Some((why, theme::red()));
                }
            }
        }
    }

    pub(super) fn build_windows(&mut self) {
        if !self.can_start_operation() {
            return;
        }
        match self.plan_windows() {
            Ok(steps) => self.start_job("Building Windows package", steps),
            Err(e) => self.ui.note = Some((e.why(), theme::red())),
        }
    }
}
