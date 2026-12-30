//! Each platform's build runs the same commands for a fixed instance: the
//! step lists are written out here, so a change to a planner shows.
#![cfg(unix)]
use super::overlay::instance;
use super::*;
use std::os::unix::fs::PermissionsExt;

/// [`instance`] with stand-in tools that succeed, so every step of a build
/// is run and logged.
fn ready(t: &crate::publish::tests::Temp) -> Launcher {
    let me = t.0.join("me");
    let mut app = instance(t, &me, &me);
    let tools = app.cfg.tools.clone().unwrap();
    for name in ["c2-pc", "c2-cook", "wuhbtool"] {
        let p = tools.join(name);
        std::fs::write(&p, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::fs::write(tools.join("c2-3ds.3dsx"), b"app").unwrap();
    std::fs::write(tools.join(crate::wiiu::APP), b"app").unwrap();
    app.cfg.wiiu.out = Some(t.0.join("wiiu-sd"));
    app.cfg.three_ds.name = "r".into();
    app.cfg.survival = true;
    // Isolate from any real `data_dir()/apk-base/` on the host.
    app.cfg.pictures = c2_mods::recipe::Pictures {
        scope: c2_mods::recipe::Source::Pc,
        weapons: c2_mods::recipe::Source::Pc,
        bullets: c2_mods::recipe::Source::Pc,
        animals: c2_mods::recipe::Source::Pc,
    };
    app
}

/// The commands and copies `build` ran, temp and data folders named.
fn ran(t: &crate::publish::tests::Temp, app: &mut Launcher, build: fn(&mut Launcher)) -> String {
    app.job = Default::default();
    build(app);
    app.settle_probe();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while app.job.result().is_none() {
        assert!(
            std::time::Instant::now() < until,
            "{:?}",
            app.ui.note.as_ref().map(|(n, _)| n)
        );
        std::thread::yield_now();
    }
    let lines = app.job.current().unwrap().lines();
    let data = crate::config::data_dir().display().to_string();
    let temp = t.0.display().to_string();
    lines
        .iter()
        .filter(|l| l.starts_with("> ") || l.starts_with("Copied "))
        .map(|l| l.replace(&temp, "$T").replace(&data, "$D"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn every_single_build_runs_the_same_steps() {
    let t = crate::publish::tests::Temp::new();
    let mut app = ready(&t);
    for (name, build, want) in [
        (
            "Windows",
            Launcher::build_windows as fn(&mut Launcher),
            "> $T/tools/c2-pc recipe build $T/r.toml --base $T/game --mods me=$T/me \
             --accept-overlay me --out $D/windows/r",
        ),
        (
            "Android",
            Launcher::build_android,
            "> $T/tools/c2-pc recipe build $T/r.toml --base $T/game --mods me=$T/me \
             --accept-overlay me --out $D/android/r",
        ),
        (
            "3DS",
            Launcher::build_3ds,
            "> $T/tools/c2-cook --game $T/game --recipe $T/r.toml --mods me=$T/me \
             --accept-overlay me --offer-survival --target o3ds --out $T/sd/3ds/r/r.c2pk\n\
             Copied $T/tools/c2-3ds.3dsx -> $T/sd/3ds/r/r.3dsx",
        ),
        (
            "Wii U",
            Launcher::build_wiiu,
            "> $T/tools/c2-cook --game $T/game --recipe $T/r.toml --mods me=$T/me \
             --accept-overlay me --offer-survival --target wiiu --title  \
             --out $T/wiiu-sd/wiiu/apps/r\n\
             > $T/tools/wuhbtool $T/tools/c2-wiiu-perf-probe.rpx \
             $T/wiiu-sd/wiiu/apps/r/r.wuhb --name= --short-name= --author=C2RS \
             --content=$D/wiiu/r/content --icon=$D/wiiu/r/icon.png \
             --tv-image=$D/wiiu/r/tv.png --drc-image=$D/wiiu/r/drc.png",
        ),
    ] {
        assert_eq!(ran(&t, &mut app, build), want, "{name}");
    }
}

/// WUHB is the default format; without its packager the build still makes an
/// install, for the Homebrew Launcher, and says so.
#[test]
fn a_wuhb_without_wuhbtool_is_built_as_an_rpx() {
    if find_tool("wuhbtool", None).is_some() {
        // Installed on this machine, so it can't be missing here.
        return;
    }
    let t = crate::publish::tests::Temp::new();
    let mut app = ready(&t);
    assert_eq!(app.cfg.wiiu.format, crate::config::WiiUFormat::Wuhb);
    std::fs::remove_file(t.0.join("tools/wuhbtool")).unwrap();
    let got = ran(&t, &mut app, Launcher::build_wiiu);
    let last = got.lines().last().unwrap_or_default();
    assert_eq!(
        last,
        "Copied $T/tools/c2-wiiu-perf-probe.rpx -> $T/wiiu-sd/wiiu/apps/r/r.rpx"
    );
    assert!(!got.contains("wuhbtool"), "{got}");
    assert_eq!(app.job.result(), Some(true));
    let lines = app.job.current().unwrap().lines();
    assert!(lines.iter().any(|l| l == crate::wiiu::RPX_INSTEAD));
    // The choice is kept for when the tool is there.
    assert_eq!(app.cfg.wiiu.format, crate::config::WiiUFormat::Wuhb);
}

#[test]
fn the_benchmark_cooks_and_names_the_instance_in_use() {
    let t = crate::publish::tests::Temp::new();
    let mut app = ready(&t);
    // The Settings' game is not what is cooked.
    app.cfg.base = Some(t.0.join("another game"));
    assert_eq!(
        ran(&t, &mut app, Launcher::build_benchmark),
        "> $T/tools/c2-cook --game $T/game --recipe $T/r.toml --mods me=$T/me \
         --accept-overlay me --offer-survival --target o3ds --out $T/sd/3ds/benchmark/c2rs.c2pk\n\
         Copied $T/tools/c2-3ds.3dsx -> $T/sd/3ds/benchmark/benchmark.3dsx"
    );
    let marker = std::fs::read_to_string(t.0.join("sd/3ds/benchmark/benchmark.txt")).unwrap();
    // The app was copied, so it is summed; the faked cook wrote no pack.
    let sum = marker.strip_prefix("c2rs benchmark install\nsource = game\nname = r\n");
    let sum = sum.and_then(|s| s.strip_prefix("app_sha256 = "));
    assert_eq!(sum.map(|s| s.trim_end().len()), Some(64), "{marker}");
}
