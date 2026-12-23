//! Batch build: one platform, several instances, one after another. Each
//! instance is checked as its recipe page checks it, then planned with the
//! Build page's planner (`plan.rs`) on a copy of the settings, so nothing
//! of the launcher's own choices changes. What can't be built is skipped;
//! what only needs the player's yes waits for "Build anyway".

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::plan::Blocker;
use super::*;
use crate::console_stale::Console;
use crate::instances::Destination;
use crate::jobs::Job;
use crate::recipe_page::Page;
use crate::skip_list::SkippedMission;

mod flow;
#[cfg(test)]
mod tests;
mod view;

const NO_OUTPUT: &str = "no output folder set";

/// Where an instance stands in the batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum State {
    Waiting,
    /// Left out, and why. A [`Blocker::Confirmable`] one can be built anyway.
    Skipped(Blocker),
    Building,
    Built,
    /// The first error of its steps.
    Failed(String),
    /// Stopped between two of its steps.
    Interrupted,
    NotRun,
}

/// A build worked out for one instance.
pub(super) struct Plan {
    pub steps: Vec<Step>,
    /// The 3DS's check for missions left out, and the lists it writes.
    pub probe: Vec<Step>,
    pub lists: Vec<PathBuf>,
    /// The folder the build writes.
    pub output: PathBuf,
    /// What the player has to agree to; empty: nothing.
    pub confirm: Vec<String>,
}

pub(super) struct Entry {
    pub name: String,
    pub state: State,
    pub output: Option<PathBuf>,
    /// Gone once its steps are handed to the worker.
    pub plan: Option<Plan>,
}

/// What the worker tells the page while the batch builds.
#[derive(Default)]
pub(super) struct Progress {
    pub states: Vec<State>,
    /// The step running now.
    pub step: String,
    /// Where the log went, once everything has ended.
    pub log: Option<Result<PathBuf, String>>,
}

#[derive(Default)]
pub(super) enum Phase {
    #[default]
    Setup,
    /// The instances' files being checked.
    Checking(Vec<Checking>),
    /// The 3DS's missions being checked.
    Missions,
    /// Some instances are skipped: waiting for Start.
    Review,
    /// Building, or finished ([`Progress::log`] set).
    Run,
}

/// An instance waiting for its files to be checked.
pub(super) struct Checking {
    pub path: PathBuf,
    pub name: String,
    /// Its recipe page, or why it can't be read.
    pub page: Result<Page, String>,
}

/// The Batch build page's state.
#[derive(Default)]
pub(super) struct Batch {
    pub platform: Option<Destination>,
    pub ticked: BTreeSet<PathBuf>,
    pub phase: Phase,
    pub entries: Vec<Entry>,
    pub progress: Arc<Mutex<Progress>>,
    pub stop: Arc<AtomicBool>,
    /// The skipped instance "Build anyway" is asking about.
    pub asking: Option<usize>,
    /// Where its files and logs go; `None`: the data folder.
    pub dir: Option<PathBuf>,
}

pub(super) fn lock(p: &Mutex<Progress>) -> MutexGuard<'_, Progress> {
    p.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Batch {
    /// A check failed or was interrupted: back to the choices. True when
    /// the player interrupted it.
    pub(super) fn stopped(&mut self) -> bool {
        if !matches!(self.phase, Phase::Checking(_) | Phase::Missions) {
            return false;
        }
        self.phase = Phase::Setup;
        self.entries.clear();
        self.stop.load(Ordering::Relaxed)
    }

    /// Lets a skipped instance that only needs a yes be built, this run.
    pub(super) fn allow(&mut self, i: usize) {
        if let Some(e) = self.entries.get_mut(i) {
            if matches!(e.state, State::Skipped(Blocker::Confirmable(_))) && e.plan.is_some() {
                e.state = State::Waiting;
            }
        }
    }

    pub(super) fn ready(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.state == State::Waiting)
            .count()
    }
}

/// What the recipe page holds against building: things that stop it, else
/// what the player may agree to, which is then agreed on `page`.
pub(super) fn agree(page: &mut Page) -> Result<Vec<String>, String> {
    use crate::recipe_page::BaseProblem;
    let mut hard = Vec::new();
    let mut ask = Vec::new();
    for p in page.base_problems() {
        match p {
            BaseProblem::NoGame(_) => hard.push("no base game".to_string()),
            BaseProblem::Differs if page.is_apk_base() => {
                hard.push("the game is built from another APK".into());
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
            hard.push(format!("{id} not found"));
        }
    }
    if !hard.is_empty() {
        return Err(hard.join("; "));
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
            update: Default::default(),
        }
    }

    /// The build of `page`'s instance for `platform`, or why it is skipped.
    /// Its balance and lists go in `dir`.
    pub(super) fn batch_plan(
        &self,
        platform: Destination,
        mut page: Page,
        dir: &Path,
    ) -> Result<Plan, String> {
        let path = page.path.clone();
        let mut cfg = self.cfg.clone();
        cfg.remember_builds();
        let saved = cfg.instance_builds.get(&path);
        let out = saved.and_then(|b| match platform {
            Destination::Windows => b.windows_out.as_ref(),
            Destination::Android => b.android_out.as_ref(),
            Destination::ThreeDs => b.three_ds.out.as_ref(),
            Destination::WiiU => b.wiiu.out.as_ref(),
            Destination::Play | Destination::PlayVanilla | Destination::PlayVr => None,
        });
        if out.is_none() {
            return Err(NO_OUTPUT.into());
        }
        let mut confirm = agree(&mut page)?;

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

        let mut plan = planner.platform_plan(platform, dir)?;
        let stale = match platform {
            Destination::ThreeDs => planner
                .stale_console(Console::ThreeDs)
                .map(|_| "the 3DS app is older than its source"),
            Destination::WiiU => planner
                .stale_console(Console::WiiU)
                .map(|_| "the Wii U app is older than its source"),
            Destination::Android => planner
                .stale_engine()
                .map(|_| "the engine APK is older than the engine source"),
            _ => None,
        };
        confirm.extend(stale.map(String::from));
        plan.confirm = confirm;
        Ok(plan)
    }

    /// The Build page's checks and planner for `platform`, on the instance
    /// in use.
    fn platform_plan(&self, platform: Destination, dir: &Path) -> Result<Plan, String> {
        let r = self.active_recipe().ok_or("no instance")?;
        let id = install_name(&r.id());
        let game = self.recipe_game(r).first().cloned();
        let why = Blocker::why;
        let plain = |steps, output| Plan {
            steps,
            probe: Vec::new(),
            lists: Vec::new(),
            output,
            confirm: Vec::new(),
        };
        match platform {
            Destination::Windows => {
                let out = self.cfg.windows_out.clone().ok_or(NO_OUTPUT)?;
                let steps = self.plan_windows().map_err(why)?;
                Ok(plain(steps, out.join(&id)))
            }
            Destination::Android => {
                let out = self.cfg.android_out.clone().ok_or(NO_OUTPUT)?;
                if let Some(problem) = self.android_base_problem(r) {
                    return Err(problem);
                }
                let steps = self.plan_android().map_err(why)?;
                Ok(plain(steps, out.join(&id)))
            }
            Destination::ThreeDs => {
                if let Some(problem) = game_blocker(game.as_deref(), true) {
                    return Err(problem);
                }
                let t = &self.cfg.three_ds;
                if !(t.vanilla_pack || t.addons_pack) {
                    return Err("no pack is ticked on its 3DS page".into());
                }
                let output = t.out.clone().ok_or(NO_OUTPUT)?;
                let output = output.join("3ds").join(install_name(&t.name));
                let plan = self.plan_3ds(&dir.join("skip-lists")).map_err(why)?;
                Ok(Plan {
                    probe: plan.probe,
                    lists: plan.files,
                    ..plain(plan.steps, output)
                })
            }
            Destination::WiiU => {
                if let Some(problem) = game_blocker(game.as_deref(), true) {
                    return Err(problem);
                }
                let installs = self.wiiu_installs();
                let Some((name, _, _)) = installs.first() else {
                    return Err("\"Saved instance\" is not ticked on its Wii U page".into());
                };
                let out = self.cfg.wiiu.out.clone().ok_or(NO_OUTPUT)?;
                let output = out.join("wiiu").join("apps").join(name);
                let steps = self.plan_wiiu().map_err(why)?;
                Ok(plain(steps, output))
            }
            _ => Err("not a build platform".into()),
        }
    }
}

/// Entries for the planned instances: a second build into the same folder is
/// skipped, and one that needs a yes waits for it.
pub(super) fn entries(planned: Vec<(String, Result<Plan, String>)>) -> Vec<Entry> {
    let mut taken: BTreeMap<String, String> = BTreeMap::new();
    planned
        .into_iter()
        .map(|(name, plan)| {
            let plan = plan.and_then(|p| {
                let key = p.output.display().to_string().to_ascii_lowercase();
                match taken.get(&key) {
                    Some(first) => Err(format!("same output folder as {first}")),
                    None => {
                        taken.insert(key, name.clone());
                        Ok(p)
                    }
                }
            });
            match plan {
                Ok(p) => Entry {
                    name,
                    state: if p.confirm.is_empty() {
                        State::Waiting
                    } else {
                        State::Skipped(Blocker::Confirmable(p.confirm.join("; ")))
                    },
                    output: Some(p.output.clone()),
                    plan: Some(p),
                },
                Err(why) => Entry {
                    name,
                    state: State::Skipped(Blocker::Hard(why)),
                    output: None,
                    plan: None,
                },
            }
        })
        .collect()
}

/// Adds the missions an instance's 3DS build would leave out to what the
/// player has to agree to.
pub(super) fn missions_left_out(entry: &mut Entry, missions: &[SkippedMission]) {
    let (Some(plan), false) = (&mut entry.plan, missions.is_empty()) else {
        return;
    };
    let names: Vec<String> = missions
        .iter()
        .map(|m| format!("{} on {}", m.title, m.area))
        .collect();
    plan.confirm.push(format!(
        "{} mission(s) will not be in the 3DS build ({})",
        missions.len(),
        names.join(", ")
    ));
    entry.state = State::Skipped(Blocker::Confirmable(plan.confirm.join("; ")));
}

/// The batch as one job's steps: each waiting instance in turn (a failure
/// is recorded and the next still runs), then the log written to `log`.
pub(super) fn run_steps(
    entries: &mut [Entry],
    progress: &Arc<Mutex<Progress>>,
    stop: &Arc<AtomicBool>,
    log: PathBuf,
) -> Vec<Step> {
    lock(progress).states = entries.iter().map(|e| e.state.clone()).collect();
    let mut steps = Vec::new();
    for (i, entry) in entries.iter_mut().enumerate() {
        if entry.state != State::Waiting {
            continue;
        }
        let Some(plan) = entry.plan.take() else {
            continue;
        };
        let (progress, stop, name) = (progress.clone(), stop.clone(), entry.name.clone());
        steps.push(Step::Task(Box::new(move |job| {
            let state = build_one(job, &name, plan.steps, &progress, i, &stop);
            job.log(format!("{name}: {}", state.words()));
            set(&progress, i, state);
            Ok(())
        })));
    }
    let names: Vec<(String, Option<PathBuf>)> = entries
        .iter()
        .map(|e| (e.name.clone(), e.output.clone()))
        .collect();
    let progress = progress.clone();
    steps.push(Step::Task(Box::new(move |job| {
        let states = lock(&progress).states.clone();
        let written = write_log(&log, &names, &states, &job.lines());
        let failed = states
            .iter()
            .filter(|s| matches!(s, State::Failed(_)))
            .count();
        let mut p = lock(&progress);
        p.step.clear();
        p.log = Some(written);
        drop(p);
        if failed > 0 {
            Err(format!("{failed} instance(s) failed"))
        } else {
            Ok(())
        }
    })));
    steps
}

fn set(progress: &Mutex<Progress>, i: usize, state: State) {
    if let Some(s) = lock(progress).states.get_mut(i) {
        *s = state;
    }
}

/// One instance's steps. An interrupt is seen between steps.
fn build_one(
    job: &Job,
    name: &str,
    steps: Vec<Step>,
    progress: &Mutex<Progress>,
    i: usize,
    stop: &AtomicBool,
) -> State {
    if stop.load(Ordering::Relaxed) {
        return State::NotRun;
    }
    set(progress, i, State::Building);
    job.log(format!("== {name}"));
    let start = job.lines().len();
    let count = steps.len();
    for (n, step) in steps.into_iter().enumerate() {
        if stop.load(Ordering::Relaxed) {
            return State::Interrupted;
        }
        lock(progress).step = format!("{name}: step {} of {count}, {}", n + 1, describe(&step));
        if let Err(e) = job.run(step) {
            job.log(format!("Failed: {e}"));
            let first = job
                .lines()
                .into_iter()
                .skip(start)
                .find(|l| l.to_ascii_lowercase().starts_with("error"));
            return State::Failed(first.unwrap_or(e));
        }
    }
    State::Built
}

fn describe(step: &Step) -> String {
    match step {
        Step::Run { program, .. } => program.file_name().map_or_else(
            || "a program".into(),
            |n| format!("running {}", n.to_string_lossy()),
        ),
        Step::Copy { .. } => "copying".into(),
        Step::Write { .. } | Step::Dir(_) => "writing files".into(),
        _ => "packaging".into(),
    }
}

impl State {
    pub(super) fn words(&self) -> String {
        match self {
            State::Waiting => "Waiting".into(),
            State::Skipped(Blocker::Hard(why) | Blocker::Confirmable(why)) => {
                format!("Skipped: {why}")
            }
            State::Building => "Building".into(),
            State::Built => "Built".into(),
            State::Failed(e) => format!("Failed: {e}"),
            State::Interrupted => "Interrupted".into(),
            State::NotRun => "Not run".into(),
        }
    }
}

fn write_log(
    file: &Path,
    names: &[(String, Option<PathBuf>)],
    states: &[State],
    lines: &[String],
) -> Result<PathBuf, String> {
    let mut text = String::new();
    for ((name, output), state) in names.iter().zip(states) {
        text.push_str(&format!("{name}: {}\n", state.words()));
        if let (State::Built, Some(o)) = (state, output) {
            text.push_str(&format!("  {}\n", o.display()));
        }
    }
    text.push('\n');
    text.push_str(&lines.join("\n"));
    text.push('\n');
    let fail = |e: std::io::Error| format!("{}: {e}", file.display());
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d).map_err(fail)?;
    }
    std::fs::write(file, text).map_err(fail)?;
    Ok(file.to_path_buf())
}
