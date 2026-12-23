//! The batch's stages: check the files, plan (and, on the 3DS, list the
//! missions left out), ask about the skipped ones, build.

use super::*;
use crate::jobs::Completion;

impl Batch {
    /// Its files: per-instance balance and lists, and the logs. They name
    /// local folders, so they stay out of the source tree.
    fn root(&self) -> PathBuf {
        self.dir.clone().unwrap_or_else(crate::config::data_dir)
    }

    fn work(&self, i: usize) -> PathBuf {
        self.root().join("batch").join(i.to_string())
    }
}

impl Launcher {
    /// Build selected: checks each ticked instance's files.
    pub(in crate::app) fn batch_start(&mut self) {
        if !self.can_start_operation() || self.ui.batch.platform.is_none() {
            return;
        }
        let items: Vec<(PathBuf, String)> = self
            .ui
            .instances
            .items
            .iter()
            .filter(|i| self.ui.batch.ticked.contains(&i.path))
            .map(|i| (i.path.clone(), crate::instances::display_name(&i.recipe)))
            .collect();
        if items.is_empty() {
            return;
        }
        let mut checking = Vec::new();
        let mut checks = Vec::new();
        for (path, name) in items {
            let mut page = self.recipe_page_for(&path);
            checks.push((
                name.clone(),
                page.as_mut().map(Page::take_checks).unwrap_or_default(),
            ));
            checking.push(Checking { path, name, page });
        }
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let started = self.job.start_task("Checking instances", move |job| {
            let mut found = Vec::new();
            for (name, checks) in checks {
                if stopped.load(Ordering::Relaxed) {
                    return Err("Interrupted.".into());
                }
                job.log(format!("Checking {name}"));
                found.push(
                    checks
                        .into_iter()
                        .flat_map(crate::jobs::recipe::Check::run)
                        .collect(),
                );
            }
            Ok(Completion::BatchChecked(found))
        });
        match started {
            Ok(()) => {
                self.ui.note = None;
                self.ui.batch.stop = stop;
                self.ui.batch.entries.clear();
                self.ui.batch.phase = Phase::Checking(checking);
            }
            Err(e) => self.ui.note = Some((e, theme::red())),
        }
    }

    /// The files are checked: each instance planned.
    pub(in crate::app) fn batch_checked(&mut self, found: Vec<Vec<crate::recipe_page::Msg>>) {
        // Interrupt pressed while the last check ran: nothing starts.
        if self.ui.batch.stop.load(Ordering::Relaxed) {
            self.ui.batch.stopped();
            return;
        }
        let Phase::Checking(checking) = std::mem::take(&mut self.ui.batch.phase) else {
            return;
        };
        let Some(platform) = self.ui.batch.platform else {
            return;
        };
        let mut planned = Vec::new();
        for (i, (c, messages)) in checking.into_iter().zip(found).enumerate() {
            let dir = self.ui.batch.work(i);
            let plan = c
                .page
                .map_err(|e| format!("{}: {e}", c.path.display()))
                .and_then(|mut page| {
                    page.apply(messages);
                    self.batch_plan(platform, page, &dir)
                });
            planned.push((c.name, plan));
        }
        self.ui.batch.entries = entries(planned);
        self.batch_check_missions();
    }

    /// The 3DS builds' missions left out, checked before the question.
    fn batch_check_missions(&mut self) {
        let mut probes = Vec::new();
        for e in &mut self.ui.batch.entries {
            let (probe, lists) = e.plan.as_mut().map_or_else(Default::default, |p| {
                (std::mem::take(&mut p.probe), p.lists.clone())
            });
            probes.push((e.name.clone(), probe, lists));
        }
        if probes.iter().all(|(_, _, lists)| lists.is_empty()) {
            self.batch_review_or_run();
            return;
        }
        let stop = self.ui.batch.stop.clone();
        let started = self
            .job
            .start_task("Checking the missions for the 3DS", move |job| {
                let mut found = Vec::new();
                for (name, probe, lists) in probes {
                    job.log(format!("Checking {name}"));
                    for step in probe {
                        if stop.load(Ordering::Relaxed) {
                            return Err("Interrupted.".into());
                        }
                        // A check that fails leaves its list unread: the
                        // build itself reports why.
                        if let Err(e) = job.run(step) {
                            job.log(format!("Failed: {e}"));
                            break;
                        }
                    }
                    let mut all = Vec::new();
                    for f in lists {
                        if let Ok(text) = std::fs::read_to_string(&f) {
                            crate::skip_list::merge(&mut all, crate::skip_list::parse(&text));
                        }
                        let _ = std::fs::remove_file(f);
                    }
                    found.push(all);
                }
                Ok(Completion::BatchMissions(found))
            });
        match started {
            Ok(()) => self.ui.batch.phase = Phase::Missions,
            Err(e) => self.ui.note = Some((e, theme::red())),
        }
    }

    pub(in crate::app) fn batch_missions(&mut self, found: Vec<Vec<SkippedMission>>) {
        if self.ui.batch.stop.load(Ordering::Relaxed) {
            self.ui.batch.stopped();
        }
        if !matches!(self.ui.batch.phase, Phase::Missions) {
            return;
        }
        for (e, missions) in self.ui.batch.entries.iter_mut().zip(found) {
            missions_left_out(e, &missions);
        }
        self.batch_review_or_run();
    }

    /// With nothing skipped the builds start at once; else the list waits.
    fn batch_review_or_run(&mut self) {
        let all = self.ui.batch.ready() == self.ui.batch.entries.len();
        self.ui.batch.phase = Phase::Review;
        if all {
            self.batch_run();
        }
    }

    /// Builds every waiting instance, in one job.
    pub(in crate::app) fn batch_run(&mut self) {
        if !matches!(self.ui.batch.phase, Phase::Review) || !self.can_start_operation() {
            return;
        }
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let b = &mut self.ui.batch;
        let log = b
            .root()
            .join("batch-logs")
            .join(format!("batch-{secs}.log"));
        b.progress = Default::default();
        b.stop = Default::default();
        b.asking = None;
        let steps = run_steps(&mut b.entries, &b.progress, &b.stop, log);
        b.phase = Phase::Run;
        self.start_job("Batch build", steps);
    }

    /// Stops after the step running now; the rest is not run.
    pub(in crate::app) fn batch_interrupt(&mut self) {
        self.ui.batch.stop.store(true, Ordering::Relaxed);
    }
}
