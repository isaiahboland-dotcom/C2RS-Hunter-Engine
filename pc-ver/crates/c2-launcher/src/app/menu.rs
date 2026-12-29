//! The PC menu choice: the original's, the mod's, Ice Age's, Android's
//! (a game built from an APK) or any standalone game's own (owner request
//! 2026-11-05: an instance with several standalones and/or an APK picks
//! whose menu screens it shows). The 3DS takes the title art only.
use super::*;
use c2_mods::packaged_menu::frames;

impl Launcher {
    /// The base of the game played is one built from an APK: it has the
    /// phone's menus and rules, and always offers Survival.
    pub(super) fn has_phone_base(&self) -> bool {
        self.game_layers()
            .first()
            .is_some_and(|g| crate::folder_facts::phone_game(g))
    }

    /// Some layer of the game played has the phone's menus: a base built
    /// from an APK, or a UI-only overlay over a PC game.
    pub(super) fn has_phone_menus(&self) -> bool {
        self.game_layers()
            .iter()
            .any(|g| crate::folder_facts::phone_kit(g))
    }

    /// The folders of the game played: its base, then every overlay.
    fn game_layers(&self) -> Vec<PathBuf> {
        match self.active_recipe() {
            Some(r) => self.recipe_layers(r),
            None => self
                .cfg
                .base
                .iter()
                .chain(&self.cfg.overlays)
                .cloned()
                .collect(),
        }
    }

    /// The folders of `r`'s game: its base, its overlays and those pinned by
    /// the recipe (their folders are in `folders`, not in `overlays`).
    pub(super) fn recipe_layers(&self, r: &RecipeUse) -> Vec<PathBuf> {
        let mut layers = self.recipe_game_with_overlays(r);
        layers.extend(self.recipe_overlay_folders(r));
        layers
    }

    /// The standalone games played, each `(name, game folder)`: the
    /// recipe's (by entry id) or the Add-ons tab's that are on.
    pub(super) fn menu_games(&self) -> Vec<(String, PathBuf)> {
        let root = |p: &Path| c2_mods::pack::find_game_root(p).unwrap_or_else(|| p.to_path_buf());
        match self.active_recipe() {
            Some(u) => self
                .cache
                .recipe(&u.path)
                .map(|r| {
                    r.standalones
                        .iter()
                        .filter_map(|m| Some((m.id.clone(), root(u.folders.get(&m.id)?))))
                        .collect()
                })
                .unwrap_or_default(),
            None => self
                .cfg
                .standalones
                .iter()
                .filter(|a| a.enabled)
                .map(|a| (a.name(), root(&a.path)))
                .collect(),
        }
    }

    /// A game built from an APK with no standalone beside it: there are no
    /// PC frames to choose, only the phone's menus.
    fn phone_menus_only(&self) -> bool {
        self.has_phone_base() && self.menu_games().is_empty()
    }

    /// The menu the game is played with: the one chosen where the game has
    /// it, else the game's own. A game built from an APK has the phone's in
    /// place of Original and Mod, and Ice Age's or a standalone's only
    /// beside standalones. A PC game has Android's if a layer brings it.
    pub(super) fn menu_style(&self) -> MenuStyle {
        if self.phone_menus_only() {
            return MenuStyle::Mobile;
        }
        let phone = self.has_phone_base();
        let own = if phone {
            MenuStyle::Mobile
        } else {
            MenuStyle::Mod
        };
        match self.cfg.menu_style {
            MenuStyle::Original | MenuStyle::Mod if phone => own,
            MenuStyle::Mobile if !self.has_phone_menus() => own,
            MenuStyle::Game if self.menu_game_dir().is_none() => own,
            s => s,
        }
    }

    /// The standalone whose menu is picked, if it is played.
    fn menu_game_dir(&self) -> Option<PathBuf> {
        let want = self.cfg.menu_game.as_deref()?;
        self.menu_games()
            .into_iter()
            .find(|(n, _)| n == want)
            .map(|(_, d)| d)
    }

    /// A Carnivores 2 install for the original's menus: the instance's own
    /// game if its base is the retail game (`bases/c2-vanilla.toml`), else
    /// another instance's that is. Never the old Game tab's folder (owner's
    /// report 2026-11-05: every instance showed JPHL's menus, the folder
    /// left there).
    pub(super) fn original_c2(&self) -> Option<PathBuf> {
        let vanilla = |u: &RecipeUse| {
            self.cache
                .recipe(&u.path)
                .is_some_and(|r| r.recipe.base == "c2-vanilla")
        };
        self.active_recipe()
            .into_iter()
            .chain(&self.cfg.remembered)
            .filter(|u| vanilla(u))
            .filter_map(|u| u.game.clone())
            .find(|g| crate::folder_facts::describe(g).is_some())
    }

    /// The game folder the menu's frames come from, when not the game's own.
    fn menu_art(&self) -> Option<PathBuf> {
        match self.menu_style() {
            MenuStyle::Original => self.original_c2(),
            MenuStyle::IceAge => self.cfg.ice_age.clone(),
            MenuStyle::Game => self.menu_game_dir(),
            MenuStyle::Mod | MenuStyle::Mobile => None,
        }
    }

    /// `c2-pc` arguments for the menu (`--menu-art DIR`, `--mobile-menu`).
    pub(super) fn menu_args(&self) -> Vec<String> {
        if self.menu_style() == MenuStyle::Mobile {
            return vec!["--mobile-menu".into()];
        }
        self.menu_art()
            .map(|a| vec!["--menu-art".into(), a.display().to_string()])
            .unwrap_or_default()
    }

    /// The menu an Android package carries: the one Play uses.
    pub(super) fn package_menu(&self) -> crate::android::Menu {
        crate::android::Menu {
            name: self.menu_style().setting(self.cfg.menu_game.as_deref()),
            art: self.menu_art().filter(|a| frames(a).is_some()),
        }
    }

    /// The Android tab's line: the instance's menu, and what the app shows
    /// where that menu's pictures are missing.
    pub(super) fn package_menu_text(&self) -> (String, Option<&'static str>) {
        let style = self.menu_style();
        let label = match (style, &self.cfg.menu_game) {
            (MenuStyle::Game, Some(game)) => game.clone(),
            _ => style.label().into(),
        };
        let has_art = self.package_menu().art.is_some();
        let note = if style == MenuStyle::Mobile || has_art {
            None
        } else if self.game_layers().iter().any(|g| frames(g).is_some()) {
            (style != MenuStyle::Mod).then_some(
                "The pictures of this menu were not found, so the app shows the game's own PC \
                 menu, as Play does.",
            )
        } else {
            // With no phone menus either, the tab says so and does not build.
            self.has_phone_menus().then_some(
                "The PC menu pictures were not found, so the app shows the Android menu.",
            )
        };
        (label, note)
    }

    /// Menu style choice (PC: the game's menus; the 3DS: the title art).
    pub(super) fn menu_style_ui(&mut self, ui: &mut egui::Ui, three_ds: bool) -> bool {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Menu:");
            if three_ds {
                let t = &mut self.cfg.three_ds;
                changed |= ui
                    .radio_value(&mut t.ice_age_title, false, "Carnivores 2")
                    .changed();
                changed |= ui
                    .radio_value(&mut t.ice_age_title, true, "Ice Age")
                    .changed();
            } else if self.phone_menus_only() {
                ui.label(
                    RichText::new("Android (a game built from an APK has the phone's menus only)")
                        .color(theme::sand()),
                );
            } else {
                changed |= self.pc_menu_choices(ui);
            }
        });
        let wants_ia = if three_ds {
            self.cfg.three_ds.ice_age_title
        } else {
            self.menu_style() == MenuStyle::IceAge
        };
        if wants_ia {
            changed |= self.ice_age_folder_ui(ui);
        }
        if !three_ds {
            self.dhc_terminal_ui(ui);
            changed |= self.advanced_dhc_ui(ui);
        }
        changed
    }

    /// "Advanced DHC OS UI: Always On", for this instance: shown only while
    /// the DHC OS terminal is on (the game ignores it otherwise). True when
    /// it changed.
    fn advanced_dhc_ui(&mut self, ui: &mut egui::Ui) -> bool {
        if !self.edited_id().is_some_and(crate::game_cfg::terminal) {
            return false;
        }
        let mut changed = false;
        if let Some(crate::setting_previews_ui::PreviewValue::Toggle(on)) = self
            .ui
            .previews
            .take_commit("settings.rules.advanced_dhc_ui")
        {
            if self.cfg.advanced_dhc_ui != on {
                self.cfg.advanced_dhc_ui = on;
                changed = true;
            }
        }
        ui.horizontal(|ui| {
            changed |= crate::setting_previews_ui::setting_switch(
                ui,
                &mut self.cfg.advanced_dhc_ui,
                "Advanced DHC OS UI: Always On",
                self.ui.mode,
            )
            .changed();
            self.ui.previews.info_bubble(
                ui,
                "settings.rules.advanced_dhc_ui",
                crate::setting_previews_ui::PreviewValue::Toggle(self.cfg.advanced_dhc_ui),
                true,
                self.ui.mode,
            );
        });
        help(ui, crate::touch::DHC_ADVANCED_HELP.get());
        changed
    }

    /// The id of the instance being edited, as saved: the game reads the
    /// saved recipe, so an id changed in the editor counts once it is saved.
    fn edited_id(&self) -> Option<&str> {
        self.ui.recipe_edit.as_ref().map(|e| e.saved_id())
    }

    /// The DHC OS terminal switch of the instance being edited: the game's
    /// own `dhc_terminal` setting there (the same as its Options > Game row).
    fn dhc_terminal_ui(&mut self, ui: &mut egui::Ui) {
        use crate::game_cfg::{set_terminal, terminal};
        let Some(id) = self.edited_id().map(str::to_owned) else {
            return;
        };
        let mut on = terminal(&id);
        let mut save_on = None;
        if let Some(crate::setting_previews_ui::PreviewValue::Toggle(v)) =
            self.ui.previews.take_commit("dhc_terminal")
        {
            on = v;
            save_on = Some(v);
        }
        ui.horizontal(|ui| {
            if crate::setting_previews_ui::setting_switch(
                ui,
                &mut on,
                "DHC OS terminal (main menu and hunt setup)",
                self.ui.mode,
            )
            .changed()
            {
                save_on = Some(on);
            }
            self.ui.previews.info_bubble(
                ui,
                "dhc_terminal",
                crate::setting_previews_ui::PreviewValue::Toggle(on),
                true,
                self.ui.mode,
            );
        });
        if let Some(v) = save_on {
            if let Err(e) = set_terminal(&id, v) {
                self.ui.note = Some((format!("Saving the game's settings: {e}"), theme::red()));
            }
        }
        help(
            ui,
            "An in-universe DinoHunt Corp terminal in place of the main menu and hunt setup, \
             with the game's own pictures and prices. On, it takes over from the menu chosen \
             above, the Android menus too (the hunt keeps the phone's touch controls). The same \
             switch as the game's Options > Game > DHC OS terminal, for this instance only: it \
             applies at once, without Save, and Cancel does not undo it. Never shown in Play \
             Vanilla. PC and Android only for now.",
        );
    }

    fn pc_menu_choices(&mut self, ui: &mut egui::Ui) -> bool {
        let phone = self.has_phone_base();
        let menus = self.has_phone_menus();
        let mut choices: Vec<(MenuStyle, Option<String>, String)> = Vec::new();
        if phone {
            choices.push((MenuStyle::Mobile, None, MenuStyle::Mobile.label().into()));
        } else {
            choices.push((
                MenuStyle::Original,
                None,
                MenuStyle::Original.label().into(),
            ));
            choices.push((MenuStyle::Mod, None, MenuStyle::Mod.label().into()));
            // A PC game with the phone's menus as an overlay can show them.
            if menus {
                choices.push((MenuStyle::Mobile, None, MenuStyle::Mobile.label().into()));
            }
        }
        choices.push((MenuStyle::IceAge, None, MenuStyle::IceAge.label().into()));
        for (name, _) in self.menu_games() {
            choices.push((MenuStyle::Game, Some(name.clone()), name));
        }
        let now = self.menu_style();
        let mut changed = false;
        for (style, game, label) in choices {
            let on = now == style && (style != MenuStyle::Game || self.cfg.menu_game == game);
            let hover = match style {
                MenuStyle::Game => "This standalone game's own menu screens.",
                MenuStyle::Mobile => "The phone game's menus (from your APK).",
                _ => "",
            };
            let r = ui.radio(on, label);
            let r = if hover.is_empty() {
                r
            } else {
                r.on_hover_text(hover)
            };
            if r.clicked() && !on {
                self.cfg.menu_style = style;
                if game.is_some() {
                    self.cfg.menu_game = game;
                }
                changed = true;
            }
        }
        if !menus {
            ui.add_enabled(false, egui::RadioButton::new(false, "Android"))
                .on_disabled_hover_text(
                    "The Android menus need a game built from your APK as the base, or the \
                     phone's menus from your APK as an overlay (Base game page).",
                );
        }
        changed
    }

    fn ice_age_folder_ui(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            let shown = self
                .cfg
                .ice_age
                .as_ref()
                .map_or("Ice Age folder: not set".to_string(), |p| {
                    format!("Ice Age folder: {}", p.display())
                });
            let ok = self
                .cfg
                .ice_age
                .as_deref()
                .is_some_and(|p| crate::folder_facts::describe(p).is_some());
            ui.label(RichText::new(shown).color(if ok { theme::path() } else { theme::red() }));
            if ui.button("Browse...").clicked() {
                if let Some(p) = crate::pick::FileDialog::new().pick_folder() {
                    self.cfg.ice_age = Some(p);
                    changed = true;
                }
            }
        });
        help(
            ui,
            "Your own Carnivores: Ice Age folder (the one with HUNTDAT); its menu art only.",
        );
        changed
    }
}
