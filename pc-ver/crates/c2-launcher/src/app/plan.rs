//! The steps of each platform's build for the instance in use, or why it
//! can't be built. The Build pages and Batch build share these.
use super::*;

/// What the Wii U planner says with no SD card chosen (the page's button is
/// greyed out then).
pub(super) const NO_SD: &str = "choose the SD card (or a folder) above";

/// What the 3DS planners say without the cooker or the app.
const NO_3DS_APP: &str = "c2-cook or c2-3ds.3dsx not found: they come with the launcher download. \
     Keep them beside the launcher, or set the tools folder in Settings.";

/// Why a build can't start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Blocker {
    /// Game files the build needs aren't there: the only thing Batch build
    /// skips an instance for.
    MissingFiles(String),
    /// A missing tool, a refused mod or a choice on the Build page.
    Other(String),
}

impl Blocker {
    pub(super) fn why(self) -> String {
        match self {
            Blocker::MissingFiles(why) | Blocker::Other(why) => why,
        }
    }
}

impl From<String> for Blocker {
    fn from(why: String) -> Self {
        Blocker::Other(why)
    }
}

impl From<&str> for Blocker {
    fn from(why: &str) -> Self {
        Blocker::Other(why.into())
    }
}

fn hard<T>(why: impl Into<String>) -> Result<T, Blocker> {
    Err(Blocker::Other(why.into()))
}

fn no_files<T>(why: impl Into<String>) -> Result<T, Blocker> {
    Err(Blocker::MissingFiles(why.into()))
}

/// A 3DS build: its steps, and the check run first (`skip_probe.rs`) with
/// the lists it writes.
pub(super) struct ThreeDsPlan {
    pub title: String,
    pub steps: Vec<Step>,
    pub probe: Vec<Step>,
    pub files: Vec<PathBuf>,
}

impl Launcher {
    /// The 3DS install of the instance in use (or the add-on lists), and
    /// the check of the missions its plan leaves out, listed in `skip_dir`.
    pub(super) fn plan_3ds(&self, skip_dir: &Path) -> Result<ThreeDsPlan, Blocker> {
        if let Some(why) = self.console_script_mod_blocker() {
            return hard(format!("Cannot build for 3DS: {why}."));
        }
        let tools = self.cfg.tools.clone();
        let (Some(cook), Some(app)) = (
            find_tool("c2-cook", tools.as_deref()),
            find_tool("c2-3ds.3dsx", tools.as_deref()),
        ) else {
            return hard(NO_3DS_APP);
        };
        let recipe = self.active_recipe().cloned();
        let recipe_game = recipe.as_ref().map(|r| self.recipe_game_with_overlays(r));
        let base = match &recipe_game {
            Some(g) => g.first().cloned(),
            None => None,
        };
        let unset = "Set the game folder and the SD card first.";
        let Some(base) = base else {
            return no_files(unset);
        };
        let Some(out) = self.cfg.three_ds.out.clone() else {
            return hard(unset);
        };
        let t = &self.cfg.three_ds;
        let name = install_name(&t.name);
        let dir = out.join("3ds").join(&name);
        let mut steps: Vec<Step> = Vec::new();
        // The same cooks, only listing the missions the 3DS plan leaves out.
        let mut probe: Vec<Step> = Vec::new();
        let mut files: Vec<PathBuf> = Vec::new();
        let title_art = t.ice_age_title.then(|| self.cfg.ice_age.clone()).flatten();
        let extras = self.cook_extras();
        let cook_args = |extra: Vec<String>, pack: &str| -> Vec<String> {
            let mut a = vec!["--game".to_string(), base.display().to_string()];
            a.extend(extra);
            a.extend(extras.clone());
            if let Some(ia) = &title_art {
                a.extend(["--menu-art".to_string(), ia.display().to_string()]);
            }
            a.extend([
                "--target".into(),
                t.target.arg().into(),
                "--out".into(),
                dir.join(pack).display().to_string(),
            ]);
            a
        };
        let addons = self.cfg.enabled_addons();
        let modded = !addons.is_empty() || !self.cfg.overlays.is_empty();
        // The balance goes with the game it was made for: the add-ons pack,
        // or the original game's when there are no add-ons.
        if t.vanilla_pack {
            let extra = if modded {
                Vec::new()
            } else {
                self.balance_args()
            };
            push_cook(
                &mut steps,
                &mut probe,
                &mut files,
                skip_dir,
                &cook,
                cook_args(extra, "c2rs.c2pk"),
            );
        }
        if let (Some(r), Some(game)) = (&recipe, &recipe_game) {
            // The recipe's pack in place of the add-ons and standalone ones.
            if t.addons_pack {
                let id = install_name(&r.id());
                let input = match crate::console::RecipeInput::new(
                    r,
                    game,
                    &crate::config::data_dir().join("recipes"),
                    self.cfg.base_accepted(&r.path, r.game.as_deref()),
                    &self.cfg.accept_overlay_args(r),
                ) {
                    Ok(input) => input,
                    Err(e) => return hard(e),
                };
                match input.prepare(find_tool("c2-pc", tools.as_deref())) {
                    Ok(prepare) => {
                        probe.extend(prepare.iter().filter_map(clone_run));
                        steps.extend(prepare);
                    }
                    Err(e) => return hard(e),
                }
                let mut extra = input.extra.clone();
                extra.extend(self.balance_args());
                let mut a = cook_args(extra, &format!("{id}.c2pk"));
                a[1] = input.game.display().to_string();
                push_cook(&mut steps, &mut probe, &mut files, skip_dir, &cook, a);
            }
        } else if t.addons_pack && modded {
            let mut extra = self.balance_args();
            for o in &self.cfg.overlays {
                extra.push("--overlay".into());
                extra.push(o.display().to_string());
            }
            for a in addons {
                extra.push("--mod".into());
                extra.push(a.display().to_string());
            }
            push_cook(
                &mut steps,
                &mut probe,
                &mut files,
                skip_dir,
                &cook,
                cook_args(extra, "modded.c2pk"),
            );
        }
        // A pack per standalone, each its own game (as on PC played alone).
        if t.standalone_packs && recipe.is_none() {
            for s in self.cfg.enabled_standalones() {
                let Some(root) = c2_mods::pack::find_game_root(&s) else {
                    continue;
                };
                let pack = format!(
                    "{}.c2pk",
                    c2_mods::manifest::slug(
                        &s.file_name()
                            .map_or_else(|| "game".into(), |n| n.to_string_lossy().into_owned())
                    )
                );
                let mut a = cook_args(Vec::new(), &pack);
                if let Some(i) = a.iter().position(|x| x == "--game") {
                    a[i + 1] = root.display().to_string();
                }
                push_cook(&mut steps, &mut probe, &mut files, skip_dir, &cook, a);
            }
        }
        let installed = dir.join(format!("{name}.3dsx"));
        steps.push(Step::Copy {
            from: app.clone(),
            to: installed.clone(),
        });
        steps.push(crate::cia::brand_step(
            installed.clone(),
            name.clone(),
            t,
            base.clone(),
        ));
        steps.push(crate::console_app::record_step(
            app,
            installed,
            c2_net::app::AppForm::Threedsx,
        ));
        if t.cia {
            let (Some(elf), Some(makerom), Some(bannertool)) = (
                find_tool("c2-3ds.elf", tools.as_deref()),
                find_tool("makerom", tools.as_deref()),
                find_tool("bannertool", tools.as_deref()),
            ) else {
                return hard(
                    "For a .cia: c2-3ds.elf, makerom and bannertool are needed (see the 3DS tab).",
                );
            };
            steps.extend(crate::cia::steps(&crate::cia::Cia {
                name: &name,
                target: t.target,
                elf,
                makerom,
                bannertool,
                icon: t.icon.as_deref(),
                banner: t.banner.as_deref(),
                sound: t.banner_sound.as_deref(),
                logo_icon: t.logo_icon,
                art_from: t.art_from.source(&base),
                work: crate::config::data_dir().join("cia").join(&name),
                out: out.join("cia").join(format!("{name}.cia")),
            }));
        }
        Ok(ThreeDsPlan {
            title: format!("Building the 3DS install '{name}'"),
            steps,
            probe,
            files,
        })
    }

    /// The 3DS benchmark install of the instance in use: its pack, cooked
    /// as [`Self::plan_3ds`] cooks it, and named by its id in the results.
    pub(super) fn plan_benchmark(&self) -> Result<Vec<Step>, Blocker> {
        if let Some(why) = self.console_script_mod_blocker() {
            return hard(format!("Cannot build for 3DS: {why}."));
        }
        let tools = self.cfg.tools.clone();
        let (Some(cook), Some(app)) = (
            find_tool("c2-cook", tools.as_deref()),
            find_tool("c2-3ds.3dsx", tools.as_deref()),
        ) else {
            return hard(NO_3DS_APP);
        };
        let Some(r) = self.active_recipe() else {
            return hard("Choose a saved instance first.");
        };
        let games = self.recipe_game_with_overlays(r);
        if games.is_empty() {
            return no_files("Set the instance's base game first.");
        }
        let Some(out) = self.cfg.three_ds.out.clone() else {
            return hard("Choose the SD card (or a folder) first.");
        };
        let input = crate::console::RecipeInput::new(
            r,
            &games,
            &crate::config::data_dir().join("recipes"),
            self.cfg.base_accepted(&r.path, r.game.as_deref()),
            &self.cfg.accept_overlay_args(r),
        )?;
        let mut steps = input.prepare(find_tool("c2-pc", tools.as_deref()))?;
        let mut args = input.cook_args();
        args.extend(self.balance_args());
        args.extend(self.cook_extras());
        let source = crate::benchmark::Source::Cook { args, name: r.id() };
        let target = self.cfg.three_ds.target;
        steps.extend(crate::benchmark::steps(cook, app, source, &out, target));
        Ok(steps)
    }

    pub(super) fn plan_wiiu(&self) -> Result<Vec<Step>, Blocker> {
        if let Some(why) = self.console_script_mod_blocker() {
            return hard(format!("Cannot build for Wii U: {why}."));
        }
        let tools = self.cfg.tools.clone();
        let (Some(cook), Some(app)) = (
            find_tool("c2-cook", tools.as_deref()),
            find_tool(crate::wiiu::APP, tools.as_deref()),
        ) else {
            return hard(format!(
                "c2-cook or {} not found: they come with the launcher download. Keep them beside \
                 the launcher, or set the tools folder in Settings.",
                crate::wiiu::APP
            ));
        };
        let Some(out) = self.cfg.wiiu.out.clone() else {
            return hard(NO_SD);
        };
        let mut steps = Vec::new();
        let wuhb = self.cfg.wiiu.format == crate::config::WiiUFormat::Wuhb;
        let wuhbtool = wuhb
            .then(|| find_tool(crate::wiiu::WUHB_TOOL, tools.as_deref()))
            .flatten();
        if wuhb && wuhbtool.is_none() {
            steps.push(Step::Task(Box::new(|job| {
                job.log(crate::wiiu::RPX_INSTEAD);
                Ok(())
            })));
        }
        if let Some(r) = self.active_recipe().filter(|_| self.cfg.wiiu.addons) {
            let games = self.recipe_game_with_overlays(r);
            if games.is_empty() {
                return no_files("Set the instance's base game first.");
            }
            let input = match crate::console::RecipeInput::new(
                r,
                &games,
                &crate::config::data_dir().join("recipes"),
                self.cfg.base_accepted(&r.path, r.game.as_deref()),
                &self.cfg.accept_overlay_args(r),
            ) {
                Ok(input) => input,
                Err(e) => return hard(e),
            };
            match input.prepare(find_tool("c2-pc", tools.as_deref())) {
                Ok(prepare) => steps.extend(prepare),
                Err(e) => return hard(e),
            }
        }
        for (name, title, cook_args) in self.wiiu_installs() {
            let own = self.cfg.wiiu.art.get(&name).cloned().unwrap_or_default();
            let art = crate::wiiu::art_source(&cook_args).filter(|_| own.game_art);
            let cook = cook.clone();
            let app = app.clone();
            let wuhbtool = wuhbtool.clone();
            let out = out.clone();
            // Read generated menu art only after the recipe merge has finished.
            steps.push(Step::Task(Box::new(move |job| {
                for step in crate::wiiu::steps(
                    &crate::wiiu::Install {
                        name: &name,
                        title: &title,
                        cook_args,
                        art_from: art.as_deref(),
                        own_art: [own.icon.as_deref(), own.tv.as_deref(), own.drc.as_deref()],
                        logo_icon: own.logo_icon,
                    },
                    &crate::wiiu::Tools {
                        cook: &cook,
                        app: &app,
                        wuhbtool: wuhbtool.as_deref(),
                    },
                    &out,
                    &crate::config::data_dir().join("wiiu").join(&name),
                ) {
                    job.run(step)?;
                }
                Ok(())
            })));
        }
        Ok(steps)
    }

    pub(super) fn plan_windows(&self) -> Result<Vec<Step>, Blocker> {
        let r = self
            .active_recipe()
            .ok_or("Choose a saved instance first.")?;
        let pc = find_tool("c2-pc", self.cfg.tools.as_deref())
            .ok_or("c2-pc not found in the tools folder.")?;
        let exe = find_tool("c2-pc.exe", self.cfg.tools.as_deref()).ok_or("Windows c2-pc.exe not found. Download a Windows engine build or build it on Windows, then set the tools folder in Settings.")?;
        let games = self.recipe_game_with_overlays(r);
        let Some(base) = games.first() else {
            return no_files("Set the instance's base game first.");
        };
        let work = crate::config::data_dir()
            .join("windows")
            .join(install_name(&r.id()));
        let mut args = vec![
            "recipe".into(),
            "build".into(),
            r.path.display().to_string(),
            "--base".into(),
            base.display().to_string(),
        ];
        for overlay in games.iter().skip(1) {
            args.extend(["--overlay".into(), overlay.display().to_string()]);
        }
        args.extend(r.mods_args());
        args.extend(self.cfg.accept_base_args(r));
        args.extend(self.cfg.accept_overlay_args(r));
        args.extend(["--out".into(), work.display().to_string()]);
        let out = self
            .cfg
            .windows_out
            .as_ref()
            .ok_or("Choose an output folder.")?
            .join(install_name(&r.id()));
        let mut launch = self.balance_args();
        launch.extend(["--save-instance".into(), r.id()]);
        launch.extend(self.menu_args());
        launch.extend(self.survival_args());
        launch.extend(self.survival_waves_args());
        crate::windows::validate_exe(&exe)?;
        Ok(vec![
            Step::Run { program: pc, args },
            Step::Task(Box::new(move |job| {
                crate::windows::package(&work, &exe, &out, launch).map_err(|e| e.to_string())?;
                let game = out.join("game");
                match crate::hands::bake(&game, &crate::hands::player()) {
                    Ok(0) => {}
                    Ok(n) => job.log(format!("Your weapon hands for {n} model(s) go with it")),
                    Err(e) => return Err(format!("{}: {e}", game.display())),
                }
                job.log(format!("Windows package ready: {}", out.display()));
                Ok(())
            })),
        ])
    }

    pub(super) fn plan_android(&self) -> Result<Vec<Step>, Blocker> {
        let r = self
            .active_recipe()
            .ok_or("Choose a saved instance first.")?;
        let tools = self.cfg.tools.as_deref();
        let pc = find_tool("c2-pc", tools).ok_or("c2-pc not found in the tools folder.")?;
        let apk = find_tool(crate::android::APK, tools).ok_or(
            "c2rs.apk not found. Build it with android-ver/build-apk.sh, then set the tools \
             folder in Settings.",
        )?;
        crate::android::validate_apk(&apk)?;
        let games = self.recipe_game_with_overlays(r);
        let Some(base) = games.first().cloned() else {
            return no_files("Set the instance's base game first.");
        };
        crate::android::validate_base(&base).map_err(Blocker::MissingFiles)?;
        let work = crate::config::data_dir()
            .join("android")
            .join(install_name(&r.id()));
        let mut args = vec![
            "recipe".into(),
            "build".into(),
            r.path.display().to_string(),
            "--base".into(),
            base.display().to_string(),
        ];
        for overlay in games.iter().skip(1) {
            args.extend(["--overlay".into(), overlay.display().to_string()]);
        }
        args.extend(r.mods_args());
        args.extend(self.cfg.accept_base_args(r));
        args.extend(self.cfg.accept_overlay_args(r));
        args.extend(["--out".into(), work.display().to_string()]);
        let out = self
            .cfg
            .android_out
            .as_ref()
            .ok_or("Choose an output folder.")?
            .join(install_name(&r.id()));
        // The app takes no arguments: the balance goes beside the game.
        let balance = self
            .balance_args()
            .windows(2)
            .find(|p| p[0] == "--balance")
            .map(|p| PathBuf::from(&p[1]));
        let survival = !self.survival_args().is_empty();
        let multiplayer = self.cfg.multiplayer;
        let menu = self.package_menu();
        // The APK is relabelled and given the game's launcher icon: as an
        // app of its own when named, else as the shared app. Without the
        // SDK's tools only a name needs them.
        let name = self.cfg.android_name.trim().to_string();
        let named = !name.is_empty();
        let app = crate::android::app_package(&name);
        let label = if named {
            name
        } else {
            crate::android::LABEL.to_string()
        };
        let sdk = match crate::android::rename::find_sdk() {
            Ok(sdk) => Some(sdk),
            Err(e) if named => return Err(e.into()),
            Err(_) => None,
        };
        let renamed = work.with_extension("apk-build");
        let app_id = app.clone();
        let steps = vec![
            Step::Run { program: pc, args },
            Step::Task(Box::new(move |job| {
                let apk = match &sdk {
                    Some(sdk) => {
                        let icon_path = work.join("HUNTDAT").join("MOBILE").join("ICON.PNG");
                        let icon = std::fs::read(&icon_path).ok();
                        if named {
                            job.log(format!("Naming the app \"{label}\" ({app_id})"));
                        }
                        if icon.is_none() {
                            job.log("No launcher icon in the game: the app keeps the default");
                        }
                        crate::android::rename::renamed_apk(
                            sdk,
                            &apk,
                            &label,
                            &app_id,
                            icon.as_deref(),
                            &renamed,
                        )?
                    }
                    None => {
                        job.log("Android SDK not found: the APK is used as it is (no icon)");
                        apk
                    }
                };
                crate::android::package(
                    &work,
                    &base,
                    &apk,
                    balance.as_deref(),
                    survival,
                    multiplayer,
                    &menu,
                    &app_id,
                    &out,
                )
                .map_err(|e| e.to_string())?;
                let game = out.join("files/game");
                match crate::hands::bake(&game, &crate::hands::player()) {
                    Ok(0) => {}
                    Ok(n) => job.log(format!("Your weapon hands for {n} model(s) go with it")),
                    Err(e) => return Err(format!("{}: {e}", game.display())),
                }
                job.log(format!("Android package ready: {}", out.display()));
                Ok(())
            })),
        ];
        Ok(steps)
    }
}

/// A copy of a program step (the only kind a check needs to repeat).
fn clone_run(s: &Step) -> Option<Step> {
    match s {
        Step::Run { program, args } => Some(Step::Run {
            program: program.clone(),
            args: args.clone(),
        }),
        _ => None,
    }
}

/// A cook of a pack: the real step, and the check that only lists the
/// missions the plan leaves out (`--skip-list`, then no pack).
fn push_cook(
    steps: &mut Vec<Step>,
    probe: &mut Vec<Step>,
    files: &mut Vec<PathBuf>,
    skip_dir: &Path,
    cook: &Path,
    args: Vec<String>,
) {
    let file = skip_dir.join(format!("{}-{}.tsv", std::process::id(), files.len()));
    let mut check = args.clone();
    check.extend([
        "--skip-list".into(),
        file.display().to_string(),
        "--skip-list-only".into(),
    ]);
    probe.push(Step::Dir(skip_dir.to_path_buf()));
    probe.push(Step::Run {
        program: cook.to_path_buf(),
        args: check,
    });
    files.push(file);
    steps.push(Step::Run {
        program: cook.to_path_buf(),
        args,
    });
}
