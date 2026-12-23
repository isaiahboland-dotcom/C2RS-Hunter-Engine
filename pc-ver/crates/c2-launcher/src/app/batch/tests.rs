//! Batch build without game data: what is skipped, what waits for a yes,
//! and the worker's order, interrupt and log.
use super::super::operation_tests::launcher;
use super::*;
use crate::config::{InstanceBuilds, ThreeDs, WiiU};
use crate::publish::tests::Temp;

/// A launcher with stand-in tools and a base game, its batch files in `t`.
fn fixture(t: &Temp) -> Launcher {
    let tools = t.0.join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    std::fs::create_dir_all(t.0.join("game/HUNTDAT")).unwrap();
    for name in [
        "c2-pc",
        "c2-cook",
        "c2-3ds.3dsx",
        "wuhbtool",
        crate::wiiu::APP,
    ] {
        std::fs::write(tools.join(name), "#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::Permissions::from_mode(0o755);
            std::fs::set_permissions(tools.join(name), mode).unwrap();
        }
    }
    let mut app = launcher();
    app.cfg.tools = Some(tools);
    app.ui.batch.dir = Some(t.0.join("data"));
    app
}

/// A saved instance on the fixture's game, with output folders for every
/// platform.
fn add(app: &mut Launcher, t: &Temp, id: &str, extra: &str) -> PathBuf {
    let path = t.0.join(format!("{id}.toml"));
    std::fs::write(&path, format!("[recipe]\nid = '{id}'\n{extra}")).unwrap();
    app.cfg.remembered.push(RecipeUse {
        path: path.clone(),
        game: Some(t.0.join("game")),
        overlays: Some(Vec::new()),
        ..Default::default()
    });
    let out = Some(t.0.join("out"));
    app.cfg.instance_builds.insert(
        path.clone(),
        InstanceBuilds {
            windows_out: out.clone(),
            android_out: out.clone(),
            android_name: String::new(),
            three_ds: ThreeDs {
                name: id.into(),
                out: out.clone(),
                vanilla_pack: false,
                ..Default::default()
            },
            wiiu: WiiU {
                out,
                original: false,
                standalones: false,
                ..Default::default()
            },
        },
    );
    path
}

/// The instance planned once its files are checked, as the batch does.
fn plan(app: &Launcher, t: &Temp, path: &Path, on: Destination) -> Result<Plan, String> {
    let mut page = app.recipe_page_for(path)?;
    let messages = page
        .take_checks()
        .into_iter()
        .flat_map(crate::jobs::recipe::Check::run)
        .collect();
    page.apply(messages);
    app.batch_plan(on, page, &t.0.join("data/batch/x"))
}

fn why(app: &Launcher, t: &Temp, path: &Path, on: Destination) -> String {
    plan(app, t, path, on).err().expect("skipped")
}

#[test]
fn a_missing_requirement_skips_the_instance_with_its_reason() {
    let t = Temp::new();
    let mut app = fixture(&t);
    let path = add(&mut app, &t, "a", "");
    // No folder saved for the platform: none is made up from the last one.
    app.cfg.wiiu.out = Some(t.0.join("last-used"));
    app.cfg.instance_builds.get_mut(&path).unwrap().wiiu.out = None;
    assert_eq!(why(&app, &t, &path, Destination::WiiU), NO_OUTPUT);
    let never_built = add(&mut app, &t, "new", "");
    app.cfg.instance_builds.remove(&never_built);
    assert_eq!(why(&app, &t, &never_built, Destination::ThreeDs), NO_OUTPUT);

    let needs = add(
        &mut app,
        &t,
        "needs",
        "[[mods]]\nid = 'horns'\n[mods.files]\n'HUNTDAT/X.CAR' = 'sha256:00'\n",
    );
    assert_eq!(
        why(&app, &t, &needs, Destination::ThreeDs),
        "horns not found"
    );

    // A script mod is refused by the consoles.
    let lua = t.0.join("lua");
    std::fs::create_dir_all(&lua).unwrap();
    std::fs::write(lua.join("main.lua"), "").unwrap();
    let scripted = add(&mut app, &t, "scripted", "");
    let used = app.cfg.remembered.last_mut().unwrap();
    used.overlays = Some(vec![lua]);
    let got = why(&app, &t, &scripted, Destination::ThreeDs);
    assert!(got.contains("script mods"), "{got}");

    std::fs::remove_file(app.cfg.tools.as_ref().unwrap().join("c2-3ds.3dsx")).unwrap();
    let got = why(&app, &t, &path, Destination::ThreeDs);
    // A source tree's own app would be found instead.
    assert!(got.contains("c2-3ds.3dsx"), "{got}");
}

#[test]
fn a_different_game_waits_for_build_anyway_and_nothing_is_kept() {
    let t = Temp::new();
    let mut app = fixture(&t);
    let path = add(
        &mut app,
        &t,
        "a",
        "[[overlays]]\nid = 'me'\n[overlays.files]\n'HUNTDAT/X.CAR' = 'sha256:00'\n",
    );
    let me = t.0.join("me");
    std::fs::create_dir_all(me.join("HUNTDAT")).unwrap();
    std::fs::write(me.join("HUNTDAT/X.CAR"), "other").unwrap();
    std::fs::write(me.join("HUNTDAT/_RES.TXT"), "characters {\n}\n.\n").unwrap();
    app.cfg.remembered[0].folders = [("me".to_string(), me)].into();
    let before = app.cfg.clone();

    let p = plan(&app, &t, &path, Destination::ThreeDs).expect("planned");
    assert_eq!(p.confirm, ["the overlay me differs from the recipe's"]);
    let args = p.steps.iter().find_map(|s| match s {
        Step::Run { args, .. } => Some(args),
        _ => None,
    });
    assert!(args
        .unwrap()
        .windows(2)
        .any(|a| a == ["--accept-overlay", "me"]));
    assert_eq!(app.cfg, before, "planning changes no setting");

    let mut batch = Batch {
        entries: entries(vec![
            ("a".into(), Ok(p)),
            ("b".into(), Err("horns not found".into())),
        ]),
        ..Default::default()
    };
    assert_eq!(batch.ready(), 0);
    batch.allow(1);
    assert_eq!(batch.ready(), 0, "a hard blocker can't be overridden");
    batch.allow(0);
    assert_eq!(batch.ready(), 1);
}

fn stub(output: &str, steps: Vec<Step>) -> Result<Plan, String> {
    Ok(Plan {
        steps,
        probe: Vec::new(),
        lists: Vec::new(),
        output: output.into(),
        confirm: Vec::new(),
    })
}

#[test]
fn a_second_build_into_the_same_folder_is_skipped() {
    let got = entries(vec![
        ("a".into(), stub("out/Pack", Vec::new())),
        ("b".into(), stub("out/pack", Vec::new())),
    ]);
    assert_eq!(got[0].state, State::Waiting);
    assert_eq!(
        got[1].state.words(),
        "Skipped: same output folder as a".to_string()
    );
}

#[test]
fn missions_left_out_need_a_yes() {
    let mut e = entries(vec![("a".into(), stub("o", Vec::new()))]);
    missions_left_out(&mut e[0], &[]);
    assert_eq!(e[0].state, State::Waiting);
    let missions = crate::skip_list::parse("m\tBig hunt\tarea1\ttoo many\n");
    missions_left_out(&mut e[0], &missions);
    let words = e[0].state.words();
    assert!(words.contains("Big hunt on area1"), "{words}");
    assert!(matches!(
        e[0].state,
        State::Skipped(Blocker::Confirmable(_))
    ));
}

fn wait(job: &Job) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while job.result().is_none() {
        assert!(std::time::Instant::now() < until, "{:?}", job.lines());
        std::thread::yield_now();
    }
}

fn task(f: impl FnOnce(&Job) -> Result<(), String> + Send + 'static) -> Step {
    Step::Task(Box::new(f))
}

#[test]
fn a_failure_is_recorded_and_the_next_instance_still_builds() {
    let t = Temp::new();
    let mut list = entries(vec![
        (
            "bad".into(),
            stub(
                "1",
                vec![task(|job| {
                    job.log("error: no such map");
                    Err("cook stopped".into())
                })],
            ),
        ),
        ("good".into(), stub("out-2", vec![task(|_| Ok(()))])),
        ("out".into(), Err("horns not found".into())),
    ]);
    let (progress, stop) = Default::default();
    let log = t.0.join("logs/batch.log");
    let job = Job::start("b", run_steps(&mut list, &progress, &stop, log.clone()));
    wait(&job);
    assert_eq!(job.result(), Some(false));
    let p = lock(&progress);
    assert_eq!(p.states[0], State::Failed("error: no such map".into()));
    assert_eq!(p.states[1], State::Built);
    assert!(matches!(p.states[2], State::Skipped(_)));
    assert_eq!(p.log, Some(Ok(log.clone())));
    let text = std::fs::read_to_string(log).unwrap();
    assert!(text.contains("good: Built\n  out-2\n"), "{text}");
    assert!(text.contains("out: Skipped: horns not found"), "{text}");
}

#[test]
fn interrupt_stops_after_the_step_running_now() {
    let t = Temp::new();
    let (progress, stop): (Arc<Mutex<Progress>>, Arc<AtomicBool>) = Default::default();
    let pressed = stop.clone();
    let mut list = entries(vec![
        (
            "a".into(),
            stub(
                "1",
                vec![
                    task(move |_| {
                        pressed.store(true, Ordering::Relaxed);
                        Ok(())
                    }),
                    task(|_| Err("must not run".into())),
                ],
            ),
        ),
        ("b".into(), stub("2", vec![task(|_| Err("no".into()))])),
    ]);
    let steps = run_steps(&mut list, &progress, &stop, t.0.join("batch.log"));
    let job = Job::start("b", steps);
    wait(&job);
    assert_eq!(job.result(), Some(true), "{:?}", job.lines());
    assert_eq!(lock(&progress).states, [State::Interrupted, State::NotRun]);
}

/// The whole flow on two instances: nothing skipped, so it starts at once,
/// with the commands the Build page runs.
#[cfg(unix)]
#[test]
fn a_batch_checks_plans_and_builds_each_ticked_instance() {
    let t = Temp::new();
    let mut app = fixture(&t);
    let paths = [add(&mut app, &t, "one", ""), add(&mut app, &t, "two", "")];
    app.ui.instances.items = paths
        .iter()
        .map(|path| crate::instances::Item {
            path: path.clone(),
            shown: String::new(),
            recipe: c2_mods::recipe::Recipe::load(path).unwrap(),
            base: String::new(),
            missing: 0,
            played: 0,
            art_folders: Vec::new(),
        })
        .collect();
    app.ui.batch.ticked = paths.iter().cloned().collect();
    app.ui.batch.platform = Some(Destination::ThreeDs);
    let before = app.cfg.clone();
    app.batch_start();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !(matches!(app.ui.batch.phase, Phase::Run) && app.job.result().is_some()) {
        assert!(
            std::time::Instant::now() < until,
            "{:?}",
            app.ui.note.as_ref().map(|n| &n.0)
        );
        app.poll_job();
        std::thread::yield_now();
    }
    let lines = app.job.current().unwrap().lines();
    assert_eq!(
        lock(&app.ui.batch.progress).states,
        [State::Built, State::Built],
        "{lines:?}"
    );
    for (id, path) in ["one", "two"].iter().zip(&paths) {
        let want = format!(
            "c2-cook --game {} --recipe {} --target o3ds --out {}",
            t.0.join("game").display(),
            path.display(),
            t.0.join(format!("out/3ds/{id}/{id}.c2pk")).display()
        );
        assert!(lines.iter().any(|l| l.ends_with(&want)), "{lines:?}");
    }
    assert_eq!(app.cfg, before);
}

#[test]
fn the_tab_is_not_offered_on_the_phone() {
    let has = |mode| {
        super::super::home_tabs(mode)
            .iter()
            .any(|(t, _)| *t == Tab::Batch)
    };
    assert!(has(Mode::Full) && !has(Mode::Phone));
}

/// Each stage of the page draws.
#[test]
fn every_stage_renders() {
    let t = Temp::new();
    let mut app = fixture(&t);
    app.ui.tab = Tab::Batch;
    let ctx = egui::Context::default();
    let draw = |app: &mut Launcher| {
        let mut out = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.batch_tab(ui));
        });
        out.textures_delta.clear();
    };
    let listed = || {
        entries(vec![
            ("a".into(), stub("1", Vec::new())),
            ("b".into(), Err("horns not found".into())),
        ])
    };
    draw(&mut app);
    app.ui.batch.entries = listed();
    missions_left_out(
        &mut app.ui.batch.entries[0],
        &crate::skip_list::parse("m\tM\ta\tr\n"),
    );
    app.ui.batch.phase = Phase::Review;
    app.ui.batch.asking = Some(0);
    draw(&mut app);
    app.ui.batch.phase = Phase::Run;
    lock(&app.ui.batch.progress).states = vec![State::Built, State::Failed("x".into())];
    draw(&mut app);
}

#[test]
fn an_interrupt_during_the_checks_starts_nothing() {
    let mut app = launcher();
    app.ui.batch.platform = Some(Destination::Windows);
    app.ui.batch.phase = Phase::Checking(Vec::new());
    app.batch_interrupt();
    app.batch_checked(Vec::new());
    assert!(matches!(app.ui.batch.phase, Phase::Setup));
    assert!(!app.busy());
}
