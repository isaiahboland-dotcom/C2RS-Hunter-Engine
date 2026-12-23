//! Batch build: one platform, several instances, one after another, each
//! into its own folder of one save folder. An instance is checked as its
//! recipe page checks it, then planned with the Build page's planner
//! (`plan.rs`) on a copy of the settings, so nothing of the launcher's own
//! choices changes. Only missing game files skip an instance; any other
//! blocker leaves it not built. Choices (build anyway, rebuild the app
//! first) wait in the review list.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::plan::Blocker;
use super::*;
use crate::instances::Destination;
use crate::jobs::Job;
use crate::recipe_page::Page;
use crate::skip_list::SkippedMission;

mod flow;
mod plan;
mod run;
#[cfg(test)]
mod tests;
mod view;

#[cfg(test)]
use run::run_steps;

/// Where an instance stands in the batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum State {
    Waiting,
    /// Left out: game files are missing.
    Skipped(String),
    /// Something else stops it; counted as failed.
    NotBuilt(String),
    Building,
    Built,
    /// The first error of its steps.
    Failed(String),
    /// Stopped between two of its steps.
    Interrupted,
    NotRun,
}

impl State {
    pub(super) fn words(&self) -> String {
        match self {
            State::Waiting => "Waiting".into(),
            State::Skipped(why) => format!("Skipped: {why}"),
            State::NotBuilt(why) => format!("Not built: {why}"),
            State::Building => "Building".into(),
            State::Built => "Built".into(),
            State::Failed(e) => format!("Failed: {e}"),
            State::Interrupted => "Interrupted".into(),
            State::NotRun => "Not run".into(),
        }
    }

    pub(super) fn failed(&self) -> bool {
        matches!(self, State::Failed(_) | State::NotBuilt(_))
    }
}

/// A console app or engine APK older than its source.
pub(super) struct Stale {
    pub why: &'static str,
    /// The platform and source tree to rebuild from, where the Build page
    /// offers that.
    pub rebuild: Option<(Destination, PathBuf)>,
}

/// A build worked out for one instance.
pub(super) struct Plan {
    pub steps: Vec<Step>,
    /// The 3DS's check for missions left out, and the lists it writes.
    pub probe: Vec<Step>,
    pub lists: Vec<PathBuf>,
    /// The instance's folder in the save folder.
    pub output: PathBuf,
    /// What the player has to agree to; empty: nothing.
    pub confirm: Vec<String>,
    pub stale: Option<Stale>,
}

pub(super) struct Entry {
    pub name: String,
    pub state: State,
    pub output: Option<PathBuf>,
    /// Gone once its steps are handed to the worker.
    pub plan: Option<Plan>,
    /// "Build anyway" was chosen.
    pub allowed: bool,
}

impl Entry {
    /// What still needs the player's yes before this one is built. With
    /// `rebuild` the app's age is dealt with.
    pub(super) fn question(&self, rebuild: bool) -> Option<String> {
        let plan = self.plan.as_ref()?;
        if self.state != State::Waiting || self.allowed {
            return None;
        }
        let mut why = plan.confirm.clone();
        if let Some(stale) = &plan.stale {
            if !(rebuild && stale.rebuild.is_some()) {
                why.push(stale.why.to_string());
            }
        }
        (!why.is_empty()).then(|| why.join("; "))
    }

    fn stale(&self) -> Option<&Stale> {
        self.plan.as_ref().and_then(|p| p.stale.as_ref())
    }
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
    /// Something needs a decision: waiting for Build.
    Review,
    /// Building, or finished ([`Progress::log`] set).
    Run,
}

/// An instance waiting for its files to be checked.
pub(super) struct Checking {
    pub path: PathBuf,
    pub name: String,
    /// Its folder in the save folder.
    pub folder: String,
    /// Its recipe page, or why it can't be read.
    pub page: Result<Page, String>,
}

/// The Batch build page's state.
#[derive(Default)]
pub(super) struct Batch {
    pub platform: Option<Destination>,
    pub ticked: BTreeSet<PathBuf>,
    /// The save folder of the whole batch, chosen on the page.
    pub save_to: Option<PathBuf>,
    pub phase: Phase,
    pub entries: Vec<Entry>,
    pub progress: Arc<Mutex<Progress>>,
    pub stop: Arc<AtomicBool>,
    /// "Rebuild app first" is chosen.
    pub rebuild: bool,
    /// The instance "Build anyway" is asking about.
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

    /// Lets an instance that needs a yes be built, this run.
    pub(super) fn allow(&mut self, i: usize) {
        if let Some(e) = self.entries.get_mut(i) {
            e.allowed = true;
        }
    }

    pub(super) fn set_rebuild(&mut self, on: bool) {
        self.rebuild = on;
        // A yes given without the app's age in the question doesn't cover it.
        if !on {
            self.entries
                .iter_mut()
                .filter(|e| e.stale().is_some())
                .for_each(|e| e.allowed = false);
        }
    }

    /// Whether "Rebuild app first" can be offered.
    pub(super) fn can_rebuild(&self) -> bool {
        self.entries
            .iter()
            .any(|e| e.state == State::Waiting && e.stale().is_some_and(|s| s.rebuild.is_some()))
    }

    /// Something is skipped, or a choice is open.
    pub(super) fn needs_review(&self) -> bool {
        self.entries
            .iter()
            .any(|e| matches!(e.state, State::Skipped(_)) || e.question(false).is_some())
    }

    /// The instances Build would build now.
    pub(super) fn ready(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.state == State::Waiting && e.question(self.rebuild).is_none())
            .count()
    }
}

/// Each instance's folder name in the save folder: its id, made unique
/// (ignoring case, as SD cards do) with -2, -3... in the order of the
/// recipe paths. Worked out over every instance, so one keeps its folder
/// whichever are ticked.
pub(super) fn folder_names(mut ids: Vec<(PathBuf, String)>) -> BTreeMap<PathBuf, String> {
    ids.sort();
    let mut taken = BTreeSet::new();
    ids.into_iter()
        .map(|(path, id)| {
            let base = install_name(&id);
            let mut name = base.clone();
            let mut n = 1;
            while !taken.insert(name.to_ascii_lowercase()) {
                n += 1;
                name = format!("{base}-{n}");
            }
            (path, name)
        })
        .collect()
}

/// Entries for the planned instances.
pub(super) fn entries(planned: Vec<(String, Result<Plan, Blocker>)>) -> Vec<Entry> {
    planned
        .into_iter()
        .map(|(name, plan)| {
            let (state, plan) = match plan {
                Ok(p) => (State::Waiting, Some(p)),
                Err(Blocker::MissingFiles(why)) => (State::Skipped(why), None),
                Err(Blocker::Other(why)) => (State::NotBuilt(why), None),
            };
            Entry {
                name,
                state,
                output: plan.as_ref().map(|p| p.output.clone()),
                plan,
                allowed: false,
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
}
