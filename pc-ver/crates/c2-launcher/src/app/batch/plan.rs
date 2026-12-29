//! Each instance checked and planned into its folder of the batch.

use super::*;
use crate::console_stale::Console;

/// What the recipe page holds against building: missing game files, else
/// other things that stop it, else what the player may agree to, which is
/// then agreed on `page`.
fn agree(page: &mut Page) -> Result<Vec<String>, Blocker> {
    use crate::recipe_page::BaseProblem;
    let mut missing = Vec::new();
    let mut hard = Vec::new();
    let mut ask = Vec::new();
    for p in page.base_problems() {
        match p {
            BaseProblem::NoGame(_) => missing.push("no base game".to_string()),
            BaseProblem::Differs if page.is_apk_base() => {
                hard.push("the game is built from another APK".to_string());
            }
            BaseProblem::Differs => ask.push("the base game differs from the recipe's".into()),
            BaseProblem::Unchecked(why) if page.list_unusable() => {
                ask.push(format!("the base game can't be checked ({why})"));
            }
            BaseProblem::Unchecked(why) => {
                hard.push(format!("the base game wasn't checked: {why}"));
            }
        }
    }
    for row in page.missing() {
        let id = &row.entry.id;
        if row.differs.is_some() {
            ask.push(format!("the overlay {id} differs from the recipe's"));
        } else {
            missing.push(format!("{id} not found"));
        }
    }
    if !missing.is_empty() {
        return Err(Blocker::MissingFiles(missing.join("; ")));
    }
    if !hard.is_empty() {
        return Err(Blocker::Other(hard.join("; ")));
    }
    if !ask.is_empty() {
        page.accept_base = page.list_unusable() || page.base_differs();
        page.accept_all_overlays();
        if !page.ready() {
            return Err("the recipe's files don't match".into());
        }
    }
    Ok(ask)
}

impl Launcher {
    /// A launcher holding `cfg` alone, to plan with: it never saves.
    pub(super) fn planner(&self, cfg: Config, balance: crate::balance::Editor) -> Launcher {
        Launcher {
            cfg,
            ui: View {
                balance,
                ..View::blank(self.ui.mode)
            },
            job: Default::default(),
            cache: Default::default(),
            update: Default::default(),
        }
    }

    /// The build of `page`'s instance for `platform` into `output`, or why
    /// there is none. Its balance and lists go in `dir`.
    pub(super) fn batch_plan(
        &self,
        platform: Destination,
        mut page: Page,
        dir: &Path,
        output: &Path,
    ) -> Result<Plan, Blocker> {
        let path = page.path.clone();
        let mut cfg = self.cfg.clone();
        cfg.remember_builds();
        let confirm = agree(&mut page)?;

        // As "Use this instance" sets the launcher up (`use_recipe`).
        let settings = page.recipe.settings.clone();
        let id = page.recipe.recipe.id.clone();
        let mut used = page.to_use();
        used.overlays = cfg.remembered(&path).and_then(|r| r.overlays.clone());
        let mut planner = self.planner(cfg, Default::default());
        let games = planner.recipe_game_with_overlays(&used);
        used.game = games.first().cloned();
        used.overlays = Some(games.into_iter().skip(1).collect());
        let cfg = &mut planner.cfg;
        match (page.base_accepted_game(), &used.game) {
            (Some(_), Some(g)) => {
                cfg.accepted_bases.insert(path.clone(), g.clone());
            }
            _ => {
                cfg.accepted_bases.remove(&path);
            }
        }
        cfg.keep_accepted_overlays(&path, page.accepted_overlays());
        cfg.apply(&settings);
        cfg.pictures = settings.pictures;
        cfg.tuning = settings.tuning;
        cfg.restore_builds(&path, &id);
        cfg.recipe = Some(used);
        let file = dir.join("balance.toml");
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let mut balance =
            crate::balance::Editor::kept_at(settings.balance.clone().unwrap_or_default(), file);
        balance.mobile = self.ui.balance.mobile.clone();
        balance.store()?;
        planner.ui.balance = balance;

        // The batch's folder, not the one saved for the instance.
        let out = Some(output.to_path_buf());
        planner.cfg.windows_out = out.clone();
        planner.cfg.android_out = out.clone();
        planner.cfg.three_ds.out = out.clone();
        planner.cfg.wiiu.out = out;

        let mut plan = planner.platform_plan(platform, dir)?;
        plan.output = output.to_path_buf();
        plan.confirm = confirm;
        plan.stale = planner.batch_stale(platform);
        Ok(plan)
    }

    fn batch_stale(&self, platform: Destination) -> Option<Stale> {
        let (why, root) = match platform {
            Destination::ThreeDs => (
                "the 3DS app is older than its source",
                self.stale_console(Console::ThreeDs)?,
            ),
            Destination::WiiU => (
                "the Wii U app is older than its source",
                self.stale_console(Console::WiiU)?,
            ),
            Destination::Android => (
                "the engine APK is older than the engine source",
                self.stale_engine()?,
            ),
            _ => return None,
        };
        let rebuild = match platform {
            Destination::ThreeDs => Self::console_rebuild_step(Console::ThreeDs, &root).is_some(),
            Destination::WiiU => Self::console_rebuild_step(Console::WiiU, &root).is_some(),
            Destination::Android => true,
            _ => false,
        };
        Some(Stale {
            why,
            rebuild: rebuild.then_some((platform, root)),
        })
    }

    /// The Build page's checks and planner for `platform`, on the instance
    /// in use.
    fn platform_plan(&self, platform: Destination, dir: &Path) -> Result<Plan, Blocker> {
        let r = self.active_recipe().ok_or("no instance")?;
        let game = self.recipe_game(r).first().cloned();
        let plain = |steps| Plan {
            steps,
            probe: Vec::new(),
            lists: Vec::new(),
            output: PathBuf::new(),
            confirm: Vec::new(),
            stale: None,
        };
        let no_game = |instance| match game_blocker(game.as_deref(), instance) {
            Some(why) => Err(Blocker::MissingFiles(why)),
            None => Ok(()),
        };
        match platform {
            Destination::Windows => Ok(plain(self.plan_windows()?)),
            Destination::Android => {
                let base = self.recipe_game_with_overlays(r).into_iter().next();
                let base = base.ok_or_else(|| Blocker::MissingFiles("no base game".into()))?;
                crate::android::validate_base(&base).map_err(Blocker::MissingFiles)?;
                if let Some(problem) = self.android_base_problem(r) {
                    return Err(Blocker::Other(problem));
                }
                Ok(plain(self.plan_android()?))
            }
            Destination::ThreeDs => {
                no_game(true)?;
                let t = &self.cfg.three_ds;
                if !(t.vanilla_pack || t.addons_pack) {
                    return Err("no pack is ticked on its 3DS page".into());
                }
                let plan = self.plan_3ds(&dir.join("skip-lists"))?;
                Ok(Plan {
                    probe: plan.probe,
                    lists: plan.files,
                    ..plain(plan.steps)
                })
            }
            Destination::WiiU => {
                no_game(true)?;
                // Planned first: a refused recipe also has no installs.
                let steps = self.plan_wiiu()?;
                if self.wiiu_installs().is_empty() {
                    return Err("\"Saved instance\" is not ticked on its Wii U page".into());
                }
                Ok(plain(steps))
            }
            _ => Err("not a build platform".into()),
        }
    }
}
