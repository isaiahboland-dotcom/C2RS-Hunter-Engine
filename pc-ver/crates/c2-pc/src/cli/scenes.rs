//! The commands that open a window: `model`, `hands`, `hunt`, `play` and
//! `area`, each building its scene from the options.

use super::args::{time_of_day, Opts};
use super::game::{game_dir, script_mods};
use super::multiplayer::parse_multiplayer_args;
use super::{HAS_BALANCE_FILE, HAS_MODS};
use crate::{advisory, app, area_view, menu, mods_cli, save, scene};
use crate::{hands_edit, hunt_view, model_view, settings};
use anyhow::{bail, Context, Result};
use c2_core::game::SurvivalKind;
use std::path::PathBuf;

pub(super) fn model(o: &Opts, path: PathBuf) -> Result<app::MakeScene> {
    let files = model_view::list_models(&path)?;
    let (anim, time, yaw) = (
        o.num("anim", 0usize)?,
        o.num("time", 0f32)?,
        o.num("yaw", 0.6f32)?,
    );
    Ok(Box::new(move |g| {
        Ok(
            Box::new(model_view::ModelView::new(g, files, anim, time, yaw))
                as Box<dyn scene::Scene>,
        )
    }))
}

pub(super) fn hands(o: &Opts, path: PathBuf) -> Result<app::MakeScene> {
    // The same game `play` would open with these options.
    let path = game_dir(o, path)?;
    let files = hands_edit::list_weapons(&path)?;
    // --click 'X,Y;X,Y': window pixels clicked on the first frame.
    let clicks = o
        .value("click")
        .unwrap_or("")
        .split(';')
        .filter(|c| !c.trim().is_empty())
        .map(|c| {
            let (x, y) = c.split_once(',').context("--click X,Y")?;
            Ok((x.trim().parse()?, y.trim().parse()?))
        })
        .collect::<Result<Vec<(f32, f32)>>>()
        .context("--click 'X,Y;X,Y'")?;
    Ok(Box::new(move |g| {
        Ok(Box::new(hands_edit::HandsEdit::new(g, path, files, clicks)) as Box<dyn scene::Scene>)
    }))
}

pub(super) fn hunt(o: &Opts, path: PathBuf) -> Result<app::MakeScene> {
    let time = time_of_day(o);
    // --weapon N (1-based): draw that weapon; --bino: binoculars up.
    let weapon = o
        .value("weapon")
        .map(|v| v.parse::<usize>().map(|n| n.saturating_sub(1)))
        .transpose()
        .context("--weapon N")?;
    let bino = o.has("bino");
    let (pause, exit) = (o.has("pause"), o.has("exit"));
    let message = o.value("message").map(str::to_owned);
    let (kill, plaque, tranq) = (o.has("kill"), o.has("plaque"), o.has("tranq"));
    let (pick, call) = (o.has("pick"), o.has("call"));
    let fill = o.has("fill");
    let map = o.has("map");
    // --dive MS: under the nearest deep water (0), or the screen
    // wet as MS after surfacing.
    let dive = o
        .value("dive")
        .map(str::parse::<u32>)
        .transpose()
        .context("--dive MS")?;
    // --modern: every Modern graphics option on for this run.
    let modern = i32::from(o.has("modern"));
    let fire = o
        .value("fire")
        .map(str::parse::<u32>)
        .transpose()
        .context("--fire MS")?;
    // --target AI[,AI...] or `all`: hunt targets (no menu yet). Calls,
    // placement of T-Rex/Cerato and score depend on them.
    let targets = match o.value("target") {
        None => c2_formats::bits::Bits::NONE,
        Some("all") => (10..30).collect(),
        Some(v) => v
            .split(',')
            .map(|a| a.trim().parse::<u32>().map(|a| a as usize))
            .collect::<Result<Vec<_>, _>>()
            .context("--target AI[,AI...]")?
            .into_iter()
            .collect(),
    };
    // --ship AI,MS[,DIST]: bag an animal, wait, look at the ship.
    let ship: Option<Vec<f32>> = o
        .value("ship")
        .map(|v| v.split(',').map(str::parse).collect::<Result<_, _>>())
        .transpose()
        .context("--ship AI,MS[,DIST]")?;
    // --sim MS[,AI[,DIST[,AFTER]]]: fixed seed, run the AI, then watch an
    // animal; AFTER ms more pass with the camera fixed (screenshots).
    // --die AI,MS[,NAME]: an animal of that AI (named NAME) kills the
    // hunter; MS more pass.
    let die: Option<(i32, u32, Option<String>)> = match o.value("die") {
        None => None,
        Some(v) => {
            let mut p = v.splitn(3, ',');
            let ai = p
                .next()
                .unwrap_or_default()
                .trim()
                .parse()
                .context("--die AI,MS")?;
            let ms = p
                .next()
                .map(|s| s.trim().parse())
                .transpose()
                .context("--die AI,MS")?;
            Some((ai, ms.unwrap_or(3000), p.next().map(str::to_string)))
        }
    };
    let sim: Option<Vec<f32>> = o
        .value("sim")
        .map(|v| v.split(',').map(str::parse).collect::<Result<_, _>>())
        .transpose()
        .context("--sim MS[,AI[,DIST]]")?;
    let game_dir = path
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .unwrap_or(std::path::Path::new("."))
        .to_path_buf();
    script_mods(o, &game_dir)?;
    let setup = hunt_view::HuntSetup {
        game_dir,
        map: path.clone(),
        time,
        // --seed N: the same landing and animals each run (benchmarks).
        seed: match o.value("seed") {
            Some(v) => Some(v.parse().context("--seed N")?),
            None => sim.as_ref().map(|_| 1),
        },
        targets,
        // Without the menu, carry every weapon.
        weapons: c2_formats::bits::Bits::ALL,
        double_ammo: false,
        night_vision: false,
        flashlight: false,
        advanced_binoculars: o.has("advanced-binoculars"),
        scuba: o.has("scuba"),
        observer: o.has("observer"),
        // --survival classic|modded|hardcore.
        survival: match o.value("survival") {
            None => None,
            Some("classic") => Some(SurvivalKind::Classic),
            Some("modded") => Some(SurvivalKind::Modded),
            Some("hardcore") => Some(SurvivalKind::Hardcore),
            Some(v) => bail!("--survival classic|modded|hardcore, not {v:?}"),
        },
        // Set from the instance and the menu as the hunt loads.
        survival_budget: 0,
        mission: None,
        // --hardcore: the instance's hardcore hunt ruleset, if it has one.
        hardcore: o.has("hardcore"),
        reg: o.num("player", 0i32)?,
        from_menu: false,
        // --dhc-terminal: the terminal's look for this run (shots).
        pc: {
            let pc = settings::PcSettings::load();
            settings::PcSettings {
                dhc_terminal: i32::from(o.has("dhc-terminal")),
                modern_waves: pc.modern_waves | modern,
                modern_water_tint: pc.modern_water_tint | modern,
                modern_sky_glow: pc.modern_sky_glow | modern,
                modern_reflections: pc.modern_reflections | modern,
                modern_fog_glow: pc.modern_fog_glow | modern,
                desaturated_night: pc.desaturated_night | modern,
                // --original-underwater: the original's underwater fog.
                original_underwater_fog: pc.original_underwater_fog
                    | i32::from(o.has("original-underwater")),
                modern_underwater: pc.modern_underwater | modern,
                // --hide-hud: the hidden HUD for this run (shots).
                hide_hud: pc.hide_hud | i32::from(o.has("hide-hud")),
                // --crosshair-dot: the dot at the view's middle (shots).
                crosshair_dot: pc.crosshair_dot | i32::from(o.has("crosshair-dot")),
                // --lefty and --fire-mode 0|1|2: the touch layout (shots).
                touch: crate::settings_touch::TouchPrefs {
                    lefty: pc.touch.lefty | i32::from(o.has("lefty")),
                    fire: o
                        .value("fire-mode")
                        .and_then(|v| v.parse().ok())
                        .map_or(pc.touch.fire, |v: i32| v.clamp(0, 2)),
                    ..pc.touch
                },
                ..pc
            }
        },
    };
    Ok(Box::new(move |g| {
        let mut h = hunt_view::HuntView::load(g, setup)?;
        if let Some(s) = sim {
            let ai = s.get(1).copied().unwrap_or(12.0) as i32;
            let dist = s.get(2).copied().unwrap_or(1500.0);
            h.spectate(
                s[0] as u32,
                ai,
                dist,
                s.get(3).copied().unwrap_or(0.0) as u32,
            );
        }
        if let Some(w) = weapon {
            h.draw_weapon(w);
        }
        if bino {
            h.raise_binoculars();
        }
        // --pause, --exit, --message TEXT (screenshots).
        h.show(pause, exit, message.as_deref());
        // --kill, --plaque: a made-up kill's notice or plaque.
        if kill || plaque {
            h.show_kill(plaque, tranq);
        }
        // --fill: the trophy room's stands all taken (in memory).
        if fill {
            h.fill_trophies();
        }
        // --pick, --call: the weapon picker, the next call.
        if pick || call {
            h.open_picker(call);
        }
        if map {
            h.open_map();
        }
        if let Some(ms) = dive {
            h.dive(ms);
        }
        if let Some((ai, ms, name)) = &die {
            h.die_by(*ai, *ms, name.as_deref());
        }
        if let Some(ms) = fire {
            h.fire_and_wait(ms);
        }
        if let Some(v) = &ship {
            h.watch_ship(
                v[0] as i32,
                v[1] as u32,
                v.get(2).copied().unwrap_or(3000.0),
            );
        }
        Ok(Box::new(h) as Box<dyn scene::Scene>)
    }))
}

pub(super) fn play(o: &Opts, path: PathBuf) -> Result<app::MakeScene> {
    let screen = o.value("screen").map(str::to_owned);
    // --menu-art DIR: the menu style (another game's menu frames).
    if let Some(d) = o.value("menu-art") {
        let _ = menu::MENU_ART.set(PathBuf::from(d));
    }
    // --offer-survival: survival in the menus (the launcher's switch).
    if o.has("offer-survival") {
        let _ = menu::OFFER_SURVIVAL.set(true);
    }
    // --demo-missions / --demo-hardcore: screenshots of the MORE page
    // as a pack with missions or the hardcore entry would show it.
    for (flag, which) in [("demo-missions", 0), ("demo-hardcore", 1)] {
        if o.has(flag) {
            menu::DEMO_OFFERS[which].store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
    // --offer-multiplayer / --no-multiplayer: multiplayer on the main menu.
    if o.has("no-multiplayer") {
        let _ = menu::OFFER_MULTIPLAYER.set(false);
    } else if o.has("offer-multiplayer") {
        let _ = menu::OFFER_MULTIPLAYER.set(true);
    }
    // --survival-waves FILE: the instance's scripted waves.
    if let Some(f) = o.value("survival-waves") {
        let _ = crate::survival_setup::WAVES_FILE.set(PathBuf::from(f));
    }
    // --dhc-only: locked into the DHC OS menu (Android on a PC base).
    if o.has("dhc-only") {
        crate::instance_rules::set_dhc_only();
    }
    // --mobile-menu: the experimental mobile layout of the hunt setup.
    if o.has("mobile-menu") {
        let _ = menu::MOBILE_MENU.set(true);
    }
    // --max-picks N: most animals (and most weapons) per hunt.
    if let Some(n) = o.value("max-picks") {
        let n = n
            .parse::<usize>()
            .ok()
            .filter(|&n| n > 0)
            .with_context(|| format!("--max-picks: {n:?} is not a positive number"))?;
        let _ = menu::MAX_PICKS.set(n);
    }
    // --script: canvas clicks / typing / keys, applied before the shot.
    let script = o.value("script").map(str::to_owned);
    let mp = parse_multiplayer_args(o)?;
    #[cfg(not(feature = "multiplayer"))]
    if mp.is_some() {
        bail!(
        "multiplayer support is not enabled in this build (compile with --features multiplayer)"
    );
    }
    if o.has("mod") {
        let _ = HAS_MODS.set(true);
    }
    if o.has("balance") {
        let _ = HAS_BALANCE_FILE.set(true);
    }
    // Ice Age's hunters are its own.
    if mods_cli::is_ice_age(&path) {
        let _ = save::PROFILE.set("ice-age");
    }
    let path = game_dir(o, path)?;
    script_mods(o, &path)?;
    let make_menu: scene::MakeScene = Box::new(move |g| {
        let mut m = menu::Menu::new(g, &path, None)?;
        if let Some(s) = &screen {
            m.show(s)?;
        }
        #[cfg(feature = "multiplayer")]
        if let Some(mp) = mp.clone() {
            m.open_multiplayer_launch(mp)?;
        }
        if let Some(s) = &script {
            m.script(g, s)?;
        }
        Ok(Box::new(m) as Box<dyn scene::Scene>)
    });
    // --pc-menu-advisory FILE: a one-time notice first (Android's
    // PC menus), until "Don't show again" writes FILE.
    Ok(match o.value("pc-menu-advisory") {
        Some(f) => advisory::before(PathBuf::from(f), make_menu),
        None => make_menu,
    })
}

pub(super) fn area(o: &Opts, path: PathBuf) -> Result<app::MakeScene> {
    let time = time_of_day(o);
    let cam = o
        .value("cam")
        .map(|c| {
            let v: Vec<f32> = c
                .split(',')
                .map(str::parse)
                .collect::<Result<_, _>>()
                .context("--cam X,Y,Z,YAW,PITCH")?;
            anyhow::ensure!(v.len() == 5, "--cam needs 5 numbers");
            Ok(v)
        })
        .transpose()?;
    // 74 = ctViewR for the default OptViewR of 128 (Game.cpp: 42 + OptViewR/8*2).
    let view = o.num("view", 74u32)?;
    // --models: far objects as models too (no sprites).
    let models = o.has("models");
    // --foliage CELLS: objects as models out to CELLS; --high-end:
    // the far ground in levels and the model/sprite fade; --waves:
    // animated waves; --sky-glow: sun and moon glow; --reflections:
    // Pretty water; --fog-glow: sun through fog.
    let foliage = o.value("foliage").map(str::parse::<f32>).transpose()?;
    let high_end = o.has("high-end");
    let waves = o.has("waves");
    let sky_glow = o.has("sky-glow");
    let reflections = o.has("reflections");
    let fog_glow = o.has("fog-glow");
    // --rt-sky: RT MODE's sun and moon arc, and its composite pass
    // with god rays, for the area at its time of day.
    let rt_sky = o.has("rt-sky");
    let rt_tier = crate::rt::Tier::from_setting(
        o.value("rt-tier")
            .map(str::parse::<i32>)
            .transpose()?
            .unwrap_or(crate::rt::DEFAULT_TIER),
    );
    Ok(Box::new(move |g| {
        let mut a = area_view::AreaView::load(g, &path, time)?;
        if models {
            a.sprite_cells = None;
        } else if let Some(c) = foliage {
            a.sprite_cells = Some(c);
        }
        a.high_end = high_end;
        a.modern_waves = waves;
        a.modern_sky_glow = sky_glow;
        a.modern_reflections = reflections;
        a.modern_fog_glow = fog_glow;
        if rt_sky {
            a.area.cycle = Some(c2_core::day_cycle::DayCycle::new(time));
            a.rt_sky = true;
            a.rt_tier = rt_tier;
        }
        if let Some(c) = cam {
            a.cam.pos = glam::Vec3::new(c[0], c[1], c[2]);
            a.cam.yaw = c[3];
            a.cam.pitch = c[4];
        }
        a.radius = view.clamp(16, 1024);
        Ok(Box::new(a) as Box<dyn scene::Scene>)
    }))
}
