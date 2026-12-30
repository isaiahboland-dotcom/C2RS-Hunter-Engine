//! Batch build without game data: what is skipped or not built, the save
//! folder, what waits for a yes, and the worker's order, interrupt and log.
use super::super::operation_tests::launcher;
use super::*;
use crate::config::{InstanceBuilds, ThreeDs, WiiU};
use crate::publish::tests::Temp;

/// The file a tool name resolves to: `find_tool` adds `.exe` on Windows to a
/// name with no dot, so the stand-in must carry the same suffix.
fn tool_file_name(name: &str) -> String {
    if cfg!(windows) && !name.contains('.') {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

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
        let file = tools.join(tool_file_name(name));
        std::fs::write(&file, "#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::Permissions::from_mode(0o755);
            std::fs::set_permissions(&file, mode).unwrap();
        }
    }
    let mut app = launcher();
    app.cfg.tools = Some(tools);
    app.ui.batch.dir = Some(t.0.join("data"));
    // Isolate from any real `data_dir()/apk-base/` on the host.
    app.cfg.pictures = c2_mods::recipe::Pictures {
        scope: c2_mods::recipe::Source::Pc,
        weapons: c2_mods::recipe::Source::Pc,
        bullets: c2_mods::recipe::Source::Pc,
        animals: c2_mods::recipe::Source::Pc,
    };
    app
}

/// A saved instance on the fixture's game, its own output folders elsewhere
/// (the batch must not use them).
fn add(app: &mut Launcher, t: &Temp, id: &str, extra: &str) -> PathBuf {
    let path = t.0.join(format!("{id}.toml"));
    std::fs::write(&path, format!("[recipe]\nid = '{id}'\n{extra}")).unwrap();
    app.cfg.remembered.push(RecipeUse {
        path: path.clone(),
        game: Some(t.0.join("game")),
        overlays: Some(Vec::new()),
        ..Default::default()
    });
    let out = Some(t.0.join("own"));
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
fn plan(app: &Launcher, t: &Temp, path: &Path, on: Destination) -> Result<Plan, Blocker> {
    let mut page = app.recipe_page_for(path)?;
    let messages = page
        .take_checks()
        .into_iter()
        .flat_map(crate::jobs::recipe::Check::run)
        .collect();
    page.apply(messages);
    app.batch_plan(on, page, &t.0.join("data/batch/x"), &t.0.join("out/x"))
}

fn skipped(app: &Launcher, t: &Temp, path: &Path, on: Destination) -> String {
    match plan(app, t, path, on) {
        Err(Blocker::MissingFiles(why)) => why,
        other => panic!("not skipped: {:?}", other.err()),
    }
}

fn not_built(app: &Launcher, t: &Temp, path: &Path, on: Destination) -> String {
    match plan(app, t, path, on) {
        Err(Blocker::Other(why)) => why,
        other => panic!("not refused: {:?}", other.err()),
    }
}

#[test]
fn only_missing_game_files_skip_an_instance() {
    let t = Temp::new();
    let mut app = fixture(&t);
    let needs = add(
        &mut app,
        &t,
        "needs",
        "[[mods]]\nid = 'horns'\n[mods.files]\n'HUNTDAT/X.CAR' = 'sha256:00'\n",
    );
    assert_eq!(
        skipped(&app, &t, &needs, Destination::ThreeDs),
        "horns not found"
    );
    let empty = add(&mut app, &t, "empty", "");
    app.cfg.remembered.last_mut().unwrap().game = None;
    let got = skipped(&app, &t, &empty, Destination::WiiU);
    assert!(got.contains("no base game"), "{got}");
}

#[test]
fn every_other_blocker_leaves_the_instance_not_built() {
    let t = Temp::new();
    let mut app = fixture(&t);
    // A script mod is refused by the consoles.
    let lua = t.0.join("lua");
    std::fs::create_dir_all(&lua).unwrap();
    std::fs::write(lua.join("main.lua"), "").unwrap();
    let scripted = add(&mut app, &t, "scripted", "");
    app.cfg.remembered.last_mut().unwrap().overlays = Some(vec![lua]);
    for on in [Destination::ThreeDs, Destination::WiiU] {
        let got = not_built(&app, &t, &scripted, on);
        assert!(got.contains("script mods"), "{got}");
    }

    let path = add(&mut app, &t, "a", "");
    app.cfg.instance_builds.get_mut(&path).unwrap().wiiu.addons = false;
    let got = not_built(&app, &t, &path, Destination::WiiU);
    assert!(got.contains("not ticked"), "{got}");
    std::fs::remove_file(app.cfg.tools.as_ref().unwrap().join("c2-3ds.3dsx")).unwrap();
    let got = not_built(&app, &t, &path, Destination::ThreeDs);
    // A source tree's own app would be found instead.
    assert!(got.contains("c2-3ds.3dsx"), "{got}");
}

#[test]
fn a_shared_id_gets_its_own_folder() {
    let ids = |v: &[(&str, &str)]| {
        v.iter()
            .map(|(p, id)| (PathBuf::from(p), id.to_string()))
            .collect()
    };
    let got = folder_names(ids(&[("c", "pack-2"), ("b", "Pack"), ("a", "pack")]));
    let got: Vec<&str> = got.values().map(String::as_str).collect();
    assert_eq!(got, ["pack", "Pack-2", "pack-2-2"]);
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
            (
                "b".into(),
                Err(Blocker::MissingFiles("horns not found".into())),
            ),
        ]),
        ..Default::default()
    };
    assert!(batch.needs_review());
    assert_eq!(batch.ready(), 0);
    batch.allow(1);
    assert_eq!(batch.ready(), 0, "a skip can't be overridden");
    batch.allow(0);
    assert_eq!(batch.ready(), 1);
}

fn stub(output: &str, steps: Vec<Step>) -> Result<Plan, Blocker> {
    Ok(Plan {
        steps,
        probe: Vec::new(),
        lists: Vec::new(),
        output: output.into(),
        confirm: Vec::new(),
        stale: None,
    })
}

/// A plan whose engine APK is old, rebuilt from the tree at `root`.
fn old_app(root: &Path, steps: Vec<Step>) -> Result<Plan, Blocker> {
    stub("o", steps).map(|p| Plan {
        stale: Some(Stale {
            why: "the engine APK is older than the engine source",
            rebuild: Some((Destination::Android, root.to_path_buf())),
        }),
        ..p
    })
}

#[test]
fn the_review_list_shows_only_for_skips_and_choices() {
    let shows = |planned| {
        Batch {
            entries: entries(planned),
            ..Default::default()
        }
        .needs_review()
    };
    assert!(!shows(vec![("a".into(), stub("o", Vec::new()))]));
    assert!(!shows(vec![(
        "a".into(),
        Err(Blocker::Other("no tool".into()))
    )]));
    assert!(shows(vec![(
        "a".into(),
        Err(Blocker::MissingFiles("x".into()))
    )]));
    assert!(shows(vec![(
        "a".into(),
        old_app(Path::new("r"), Vec::new())
    )]));
}

#[test]
fn missions_left_out_need_a_yes() {
    let mut e = entries(vec![("a".into(), stub("o", Vec::new()))]);
    missions_left_out(&mut e[0], &[]);
    assert_eq!(e[0].question(false), None);
    let missions = crate::skip_list::parse("m\tBig hunt\tarea1\ttoo many\n");
    missions_left_out(&mut e[0], &missions);
    let words = e[0].question(true).unwrap();
    assert!(words.contains("Big hunt on area1"), "{words}");
}

#[test]
fn rebuild_first_answers_only_the_old_app() {
    let mut batch = Batch {
        entries: entries(vec![("a".into(), old_app(Path::new("r"), Vec::new()))]),
        ..Default::default()
    };
    assert!(batch.can_rebuild());
    assert_eq!(batch.ready(), 0);
    batch.set_rebuild(true);
    assert_eq!(batch.ready(), 1);
    batch.set_rebuild(false);
    assert_eq!(batch.ready(), 0);
    batch.allow(0);
    assert_eq!(batch.ready(), 1);
}

#[cfg(unix)]
#[test]
fn an_old_wii_u_app_can_be_rebuilt_first() {
    let mut list = entries(vec![("a".into(), stub("o", Vec::new()))]);
    list[0].plan.as_mut().unwrap().stale = Some(Stale {
        why: "the Wii U app is older than its source",
        rebuild: Some((Destination::WiiU, "r".into())),
    });
    let (progress, stop) = Default::default();
    // The rebuild, the instance and the log.
    let steps = run_steps(&mut list, true, &progress, &stop, "batch.log".into());
    assert_eq!(steps.len(), 3);
}

/// A source tree whose APK build script counts its runs, then exits `code`.
#[cfg(unix)]
fn source_tree(t: &Temp, code: u8) -> PathBuf {
    let dir = t.0.join("src/android-ver");
    std::fs::create_dir_all(&dir).unwrap();
    let script = format!("echo run >> \"$(dirname \"$0\")/runs\"\nexit {code}\n");
    std::fs::write(dir.join("build-apk.sh"), script).unwrap();
    t.0.join("src")
}

#[cfg(unix)]
#[test]
fn the_app_is_rebuilt_once_for_the_batch() {
    for code in [0, 1] {
        let t = Temp::new();
        let root = source_tree(&t, code);
        let mut list = entries(vec![
            ("a".into(), old_app(&root, vec![task(|_| Ok(()))])),
            ("b".into(), old_app(&root, vec![task(|_| Ok(()))])),
            ("c".into(), stub("c", vec![task(|_| Ok(()))])),
        ]);
        let (progress, stop) = Default::default();
        let steps = run_steps(&mut list, true, &progress, &stop, t.0.join("batch.log"));
        let job = Job::start("b", steps);
        wait(&job);
        let runs = std::fs::read_to_string(root.join("android-ver/runs")).unwrap();
        assert_eq!(runs.lines().count(), 1);
        let states = &lock(&progress).states;
        if code == 0 {
            assert_eq!(states[..], [State::Built, State::Built, State::Built]);
        } else {
            assert!(states[0].words().contains("rebuild failed"), "{states:?}");
            assert!(states[1].failed() && states[2] == State::Built);
            assert_eq!(job.result(), Some(false));
        }
    }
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
        (
            "out".into(),
            Err(Blocker::MissingFiles("horns not found".into())),
        ),
        ("tool".into(), Err(Blocker::Other("no c2-cook".into()))),
    ]);
    let (progress, stop) = Default::default();
    let log = t.0.join("logs/batch.log");
    let steps = run_steps(&mut list, false, &progress, &stop, log.clone());
    let job = Job::start("b", steps);
    wait(&job);
    assert_eq!(job.result(), Some(false));
    let p = lock(&progress);
    assert_eq!(p.states[0], State::Failed("error: no such map".into()));
    assert_eq!(p.states[1], State::Built);
    assert!(matches!(p.states[2], State::Skipped(_)));
    assert_eq!(p.states[3], State::NotBuilt("no c2-cook".into()));
    assert_eq!(p.log, Some(Ok(log.clone())));
    let text = std::fs::read_to_string(log).unwrap();
    assert!(text.contains("good: Built\n  out-2\n"), "{text}");
    assert!(text.contains("out: Skipped: horns not found"), "{text}");
    assert!(text.contains("tool: Not built: no c2-cook"), "{text}");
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
    let log = t.0.join("batch.log");
    let steps = run_steps(&mut list, false, &progress, &stop, log);
    let job = Job::start("b", steps);
    wait(&job);
    assert_eq!(job.result(), Some(true), "{:?}", job.lines());
    assert_eq!(lock(&progress).states, [State::Interrupted, State::NotRun]);
}

/// The whole flow on two instances: nothing to decide, so it starts at once,
/// each into its own folder of the save folder.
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
    assert!(!app.busy(), "no save folder, no start");
    app.ui.batch.save_to = Some(t.0.join("out"));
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
            t.0.join(format!("out/{id}/3ds/{id}/{id}.c2pk")).display()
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
            (
                "b".into(),
                Err(Blocker::MissingFiles("horns not found".into())),
            ),
            ("c".into(), old_app(Path::new("r"), Vec::new())),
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
