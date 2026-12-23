//! The batch as one job: the app rebuild, each instance, then the log.

use super::*;
use crate::console_stale::Console;

/// The batch as one job's steps: the app rebuild if chosen, then each
/// waiting instance in turn (a failure is recorded and the next still
/// runs), then the log written to `log`. One still waiting for a yes is not
/// built.
pub(super) fn run_steps(
    entries: &mut [Entry],
    rebuild: bool,
    progress: &Arc<Mutex<Progress>>,
    stop: &Arc<AtomicBool>,
    log: PathBuf,
) -> Vec<Step> {
    for e in entries.iter_mut() {
        if let Some(why) = e.question(rebuild) {
            e.state = State::NotBuilt(why);
        }
    }
    lock(progress).states = entries.iter().map(|e| e.state.clone()).collect();
    let mut steps = Vec::new();
    // Why the rebuild failed; the instances that need it aren't built then.
    let broken: Arc<Mutex<Option<String>>> = Default::default();
    let app = entries
        .iter()
        .filter(|e| rebuild && e.state == State::Waiting)
        .find_map(|e| rebuild_step(e.stale()?));
    if let Some(app) = app {
        steps.push(rebuild_first(app, progress, stop, &broken));
    }
    for (i, entry) in entries.iter_mut().enumerate() {
        if entry.state != State::Waiting {
            continue;
        }
        let needs_app = rebuild && entry.stale().is_some_and(|s| s.rebuild.is_some());
        let Some(plan) = entry.plan.take() else {
            continue;
        };
        let (progress, stop, name) = (progress.clone(), stop.clone(), entry.name.clone());
        let broken = broken.clone();
        steps.push(Step::Task(Box::new(move |job| {
            let failed = broken
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
                .filter(|_| needs_app && !stop.load(Ordering::Relaxed));
            let state = match failed {
                Some(e) => State::NotBuilt(format!("the app rebuild failed: {e}")),
                None => build_one(job, &name, plan.steps, &progress, i, &stop),
            };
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
        let failed = states.iter().filter(|s| s.failed()).count();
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

/// The Build page's own rebuild of an old app.
fn rebuild_step(stale: &Stale) -> Option<Step> {
    match stale.rebuild.as_ref()? {
        (Destination::ThreeDs, root) => Launcher::console_rebuild_step(Console::ThreeDs, root),
        (Destination::WiiU, root) => Launcher::console_rebuild_step(Console::WiiU, root),
        (Destination::Android, root) => Some(Launcher::engine_rebuild_step(root)),
        _ => None,
    }
}

fn rebuild_first(
    app: Step,
    progress: &Arc<Mutex<Progress>>,
    stop: &Arc<AtomicBool>,
    broken: &Arc<Mutex<Option<String>>>,
) -> Step {
    let (progress, stop, broken) = (progress.clone(), stop.clone(), broken.clone());
    Step::Task(Box::new(move |job| {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        lock(&progress).step = "Rebuilding the app".into();
        job.log("== Rebuilding the app");
        if let Err(e) = job.run(app) {
            job.log(format!("Failed: {e}"));
            *broken.lock().unwrap_or_else(PoisonError::into_inner) = Some(e);
        }
        Ok(())
    }))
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
