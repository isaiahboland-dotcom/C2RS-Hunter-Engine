//! One hunt's frame loop on the console.

use anyhow::Result;
use c2_core::dhc::hunt_end::console::Step;
use c2_core::game::GameEvent;
use c2_vfs::Vfs;
use ctru::prelude::*;
use glam::{Mat4, Vec3};

use crate::gpu::Gpu;
use crate::hunt::{Game, PackInfo, Pad, Setup};
use crate::input::{read_pad, Io};
use crate::screens::{loading_screen, low_memory_notice};
use crate::sys::{clock_ms, fpscr, mem_line, FPSCR_BOOT};
use crate::ui::{Tap, Ui};
use crate::world::{Poser, World};
use crate::{bench, classic_end, debrief, save, sound, stands, ticks, TICKS_PER_SEC};

/// What the screens show about the last frames.
struct Hud {
    message: Option<(String, u32)>,
    fps: f32,
    /// The last kill: species, points, shown until this frame.
    kill: Option<(String, i32, u32)>,
    /// Smoothed ms spent simulating, drawing the world, drawing the screens'
    /// 2D, and waiting for the GPU / vsync.
    ms: [f32; 4],
}

/// Milliseconds since the system tick `t0`.
fn ms_of(t0: u64) -> f32 {
    ((ticks() - t0) as f64 / TICKS_PER_SEC * 1000.0) as f32
}

/// The hunt's memory plan (`budget.rs`) beside what is on the map: the
/// most picked, secret, ambient and aquatic animals it allows.
fn plan_line(game: &Game) -> String {
    let p = &game.plan;
    if !p.planned {
        return format!("plan: none, {} animals", game.hunt.herd.chars.len());
    }
    format!(
        "plan: dinos {} secret {} ambient {} aquatic {}; {} animals",
        p.huntables_max(),
        p.secrets(),
        p.ambients_max,
        p.aquatic.iter().map(|a| a.1).sum::<usize>(),
        game.hunt.herd.chars.len()
    )
}

/// The last frame's tick count and each part's mean / worst ms per tick
/// (`c2_core::prof::SECTIONS`, by initial).
fn tick_line(game: &Game) -> String {
    let p = &game.hunt.prof;
    let parts: Vec<String> = c2_core::prof::SECTIONS
        .iter()
        .zip(p.mean.iter().zip(&p.worst))
        .map(|(n, (m, w))| format!("{}{m:.1}/{w:.0}", &n[..1]))
        .collect();
    format!(
        "{}t {} fp {:x}/{:x}",
        game.ticks_last,
        parts.join(" "),
        FPSCR_BOOT.load(std::sync::atomic::Ordering::Relaxed) >> 22,
        fpscr() >> 22
    )
}

/// The camera: the original's yaw/pitch, as the PC view does it.
pub(crate) fn camera(pos: Vec3, alpha: f32, beta: f32) -> (Mat4, Vec3) {
    let (yaw, pitch) = (-alpha, -beta);
    let fwd = Vec3::new(
        -yaw.sin() * pitch.cos(),
        pitch.sin(),
        -yaw.cos() * pitch.cos(),
    );
    (glam::camera::rh::view::look_to_mat4(pos, fwd, Vec3::Y), fwd)
}

/// One hunt, until the hunter leaves (saved) or dies (not saved). Returns a
/// line for the menu, or `None` when the player asked for a restart.
pub(crate) fn hunt(
    vfs: &Vfs,
    info: &PackInfo,
    setup: Setup,
    gpu: &mut Gpu,
    io: &mut Io,
) -> Result<Option<String>> {
    loading_screen(vfs, gpu, &setup.area);
    let room0 = save::load(0);
    let t0 = ticks();
    let mut game = Game::load(
        vfs,
        info.clone(),
        setup,
        room0.clone(),
        ticks() as u32,
        &mut |_| {},
    )?;
    game.hunt.prof.clock = Some(clock_ms);
    let (mut world, mut ui, mut debrief, mut sound, sound_err) = views(vfs, &mut game, gpu, io);
    // The test script's `cam` pauses to pose a picture: no menu over it.
    let mut posed = false;
    game.trim();
    let ready = c2_core::text::trf(
        c2_core::text::Key::InHuntReadyStatus,
        &[
            &format_args!("{:.1}", (ticks() - t0) as f64 / TICKS_PER_SEC),
            &game.hunt.herd.chars.len(),
        ],
    );
    let message = Some((sound_err.unwrap_or(ready), io.frame + 300));
    let mut last = ticks();
    let mut hud = Hud {
        message,
        fps: 0.0,
        kill: None,
        ms: [0.0; 4],
    };
    // Frame times for the test script's `prof` (`bench.rs`).
    let mut frames = bench::Frames::default();
    let mut sequence: Option<bench::Sequence> = None;
    while io.apt.main_loop() {
        let frame = io.frame;
        let (held, down) = io.keys();
        bench_step(
            io,
            down,
            &mut game,
            &mut frames,
            &mut sequence,
            &mut hud.message,
            &mut last,
        );
        pose_camera(io, &mut game, &mut posed);
        let (mut pad, mut tap) = read_pad(io.hid, held, down, &mut io.touch);
        if let Some(t) = io.script_tap() {
            tap = Some(t);
        }
        let now = ticks();
        let dt = ((now - last) as f64 / TICKS_PER_SEC) as f32;
        last = now;
        save::tick((dt * 1000.0) as u32);
        if let Some(d) = debrief.as_mut() {
            if let Some(step) = debrief_frame(d, io, &mut game, held, down, tap.is_some(), dt) {
                return Ok(after(step, d, &game));
            }
            if d.blocks_hunt() {
                (pad, tap) = (Pad::default(), None);
            }
        }
        apply_tap(tap, &mut game, &mut ui, &mut pad, &mut hud.message, frame);
        let frame_ms = dt * 1000.0;
        if dt > 0.0 {
            hud.fps = hud.fps * 0.9 + (1.0 / dt) * 0.1;
        }
        let m_upd = simulate(
            &mut game,
            &mut pad,
            debrief.as_ref(),
            sound.as_mut(),
            &mut hud,
            frame,
            dt,
        );
        if let Some(end) = hunt_over(vfs, &mut game, debrief.as_mut(), pad.restart) {
            return Ok(end);
        }

        let [m_draw, m_ui, m_wait] = draw_frame(
            gpu,
            &game,
            &mut world,
            &mut ui,
            debrief.as_ref(),
            sound.as_ref(),
            &hud,
            frame,
            posed,
        );
        // Frozen while paused, so the pause screen shows them running.
        if !game.hunt.paused {
            for (a, b) in hud.ms.iter_mut().zip([m_upd, m_draw, m_ui, m_wait]) {
                *a = *a * 0.95 + b * 0.05;
            }
            frames.add(frame_ms, [m_upd, m_draw, m_ui, m_wait]);
        }

        if let Some(m) = io.screenshot(held, down) {
            hud.message = Some((m, frame + 120));
        }
        if io.quit() {
            return Ok(Some(String::new()));
        }
        io.frame += 1;
    }
    Ok(Some(String::new()))
}

type Views = (
    World,
    Ui,
    Option<debrief::Debrief>,
    Option<sound::Sound>,
    Option<String>,
);

/// What draws and sounds a loaded hunt (the low-memory room's notice on the
/// way).
fn views(vfs: &Vfs, game: &mut Game, gpu: &mut Gpu, io: &mut Io) -> Views {
    let mut world = World::new(
        vfs,
        &game.area,
        game.draw.clone(),
        &game.cars,
        &game.keys,
        &game.weapon_cars,
        &game.weapon_models,
    );
    world.stands = stands::Stands::new(vfs, game);
    if world.stands.is_some() {
        low_memory_notice(vfs, gpu, io);
    }
    let ui = Ui::new(vfs, game);
    // DHC OS: its screens take the pause, the prompt and the hunt's end.
    let debrief = game
        .setup
        .dhc_terminal
        .then(|| debrief::Debrief::new(vfs, game));
    let (sound, sound_err) = match sound::Sound::new(vfs, game) {
        Ok(s) => (Some(s), None),
        Err(e) => (None, Some(e)),
    };
    (world, ui, debrief, sound, sound_err)
}

/// The bench sequence and the test script's `bench` commands.
#[allow(clippy::too_many_arguments)]
fn bench_step(
    io: &Io,
    down: KeyPad,
    game: &mut Game,
    frames: &mut bench::Frames,
    sequence: &mut Option<bench::Sequence>,
    message: &mut Option<(String, u32)>,
    last: &mut u64,
) {
    let frame = io.frame;
    // Paused, X: the bench sequence (`bench.rs`), unpaused.
    if game.hunt.paused && down.contains(KeyPad::X) && sequence.is_none() {
        *sequence = Some(bench::Sequence::new(frame));
        game.hunt.paused = false;
    }
    let cmd = io.script.as_ref().and_then(|s| s.bench(frame)).cloned();
    if let Some(cmd) = cmd.or_else(|| sequence.as_mut().and_then(|s| s.poll(frame))) {
        if let Some(m) = bench::run(&cmd, game, frames) {
            *message = Some((m, frame + 240));
        }
        if matches!(cmd, bench::Cmd::Done) {
            *sequence = None;
        }
        *last = ticks();
    }
}

/// The test script's `cam`: poses the hunter, paused.
fn pose_camera(io: &Io, game: &mut Game, posed: &mut bool) {
    let frame = io.frame;
    if let Some([x, z, a, b]) = io.script.as_ref().and_then(|s| s.cam(frame)) {
        let p = &mut game.hunt.player;
        p.x = x;
        p.z = z;
        p.y = game.area.land_height(x, z);
        p.alpha = a;
        p.beta = b;
        game.hunt.paused = true;
        game.prev_cam = game.hunt.camera().0;
        *posed = true;
    }
    *posed &= game.hunt.paused;
}

/// The DHC OS screen's turn at this frame's input; its answer, if it ends
/// the hunt.
fn debrief_frame(
    d: &mut debrief::Debrief,
    io: &mut Io,
    game: &mut Game,
    held: KeyPad,
    down: KeyPad,
    tapped: bool,
    dt: f32,
) -> Option<Step> {
    let finger = held.contains(KeyPad::TOUCH).then(|| {
        let (x, y) = io.hid.touch_position();
        (f32::from(x), f32::from(y))
    });
    let frame = debrief::Frame {
        held,
        down,
        circle: io.hid.circlepad_position(),
        touch: finger.or_else(|| io.script_tap()),
        tapped,
        dt: dt.min(0.1),
    };
    d.frame(game, &frame)
}

/// What a tap on the bottom screen does.
fn apply_tap(
    tap: Option<(f32, f32)>,
    game: &mut Game,
    ui: &mut Ui,
    pad: &mut Pad,
    message: &mut Option<(String, u32)>,
    frame: u32,
) {
    match tap.and_then(|(x, y)| ui.tap(game, x, y)) {
        Some(Tap::MapPoint(x, z)) => ui.teleport_pick = Some((x, z)),
        Some(Tap::TeleportConfirm) => {
            if let Some((x, z)) = ui.teleport_pick.take() {
                let m = match game.hunt.request_teleport(&game.area, x, z) {
                    Ok(()) if game.hunt.free_observer() => {
                        c2_core::text::tr(c2_core::text::Key::InHuntTeleporting2).to_string()
                    }
                    Ok(()) => {
                        c2_core::text::tr(c2_core::text::Key::InHuntTeleporting5s).to_string()
                    }
                    Err(e) => e,
                };
                *message = Some((m, frame + 120));
            }
        }
        Some(Tap::Weapon(i)) => pad.select_weapon = Some(i),
        Some(Tap::Call(ai)) if ai == game.hunt.target_call => pad.call = true,
        Some(Tap::Call(ai)) => pad.select_call = Some(ai),
        Some(Tap::MapZoom) => ui.map_local = !ui.map_local,
        Some(Tap::Binoculars) => pad.binoculars = true,
        Some(Tap::Pause) => pad.pause = true,
        Some(Tap::Resupply) => pad.resupply = true,
        Some(Tap::LeaveRoom) => pad.escape = true,
        // Over a dead hunter, as B.
        Some(Tap::MainMenu) => pad.cancel = true,
        Some(Tap::MissionHud) => {
            ui.mission_view = ui.mission_view.pressed(game.hunt.mission_hud_shown());
        }
        Some(Tap::MissionBack) => ui.mission_view = ui.mission_view.back(),
        Some(Tap::ModeSwitch) => pad.switch_mode = true,
        Some(Tap::AmmoSwitch) => {
            if let Some(m) = game.hunt.swap_ammo() {
                *message = Some((m.to_string(), frame + 120));
            }
        }
        Some(Tap::Fly) => {
            let m = if game.hunt.toggle_fly() {
                c2_core::text::tr(c2_core::text::Key::InHuntFlying)
            } else {
                c2_core::text::tr(c2_core::text::Key::InHuntWalking)
            };
            *message = Some((m.to_string(), frame + 120));
        }
        Some(Tap::TimeStop) => {
            let m = if game.hunt.toggle_time_stop() {
                c2_core::text::tr(c2_core::text::Key::InHuntTimeStopped)
            } else {
                c2_core::text::tr(c2_core::text::Key::InHuntTimeGoing)
            };
            *message = Some((m.to_string(), frame + 120));
        }
        None => {}
    }
}

/// Steps the hunt and its sound, and takes its events. The ms it took.
fn simulate(
    game: &mut Game,
    pad: &mut Pad,
    debrief: Option<&debrief::Debrief>,
    sound: Option<&mut sound::Sound>,
    hud: &mut Hud,
    frame: u32,
    dt: f32,
) -> f32 {
    let Hud { message, kill, .. } = hud;
    let t_upd = ticks();
    if let Some(m) = game.trophy_buttons(pad) {
        *message = Some((m, frame + 120));
    }
    if debrief.is_some_and(|d| d.blocks_hunt()) {
        game.idle(dt.min(0.1));
    } else {
        game.update(pad, dt.min(0.1));
    }
    if let Some(s) = sound {
        s.update(&game.events, &game.hunt, dt.min(0.1));
    }
    let m_upd = ms_of(t_upd);
    if frame % 120 == 0 {
        game.hunt.prof.reset_worst();
    }
    for e in game.events.drain(..) {
        match e {
            GameEvent::Message(m) => *message = Some((m, frame + 180)),
            GameEvent::Scored { ctype, score, .. } => {
                let name = game
                    .hunt
                    .herd
                    .species
                    .get(ctype)
                    .map_or_else(String::new, |s| s.info.name.clone());
                *kill = Some((name, score, frame + 240));
            }
            _ => {}
        }
    }
    m_upd
}

/// The hunt's end, if it has come: what [`hunt`] returns.
fn hunt_over(
    vfs: &Vfs,
    game: &mut Game,
    debrief: Option<&mut debrief::Debrief>,
    restart: bool,
) -> Option<Option<String>> {
    if let Some(d) = debrief {
        if let Some(step) = d.after_ticks(game) {
            return Some(after(step, d, game));
        }
    } else if let Some(end) = classic_end::end(&game.hunt, restart) {
        // Written now, or kept and tried again (`save::hunt_end`).
        let books = game.books(vfs);
        let kept = classic_end::keep(&mut game.hunt, end, &books);
        return Some(kept.write(save::hunt_end));
    }
    None
}

/// Draws both screens; ms spent drawing the world, the 2D, and waiting.
#[allow(clippy::too_many_arguments)]
fn draw_frame(
    gpu: &mut Gpu,
    game: &Game,
    world: &mut World,
    ui: &mut Ui,
    debrief: Option<&debrief::Debrief>,
    sound: Option<&sound::Sound>,
    hud: &Hud,
    frame: u32,
    posed: bool,
) -> [f32; 3] {
    let Hud {
        message,
        fps,
        kill,
        ms,
    } = hud;
    // Interpolated camera.
    let (pos, alpha, beta) = game.hunt.camera();
    let t = game.alpha().clamp(0.0, 1.0);
    let pos = Vec3::from(game.prev_cam).lerp(Vec3::from(pos), t);
    let (view, fwd) = camera(pos, alpha, beta);
    let fovy = 2.0 * (0.6 / game.hunt.zoom().max(0.1)).atan();
    let t_wait = ticks();
    // Dead with the death camera off: black, with the prompt.
    let black = game.hunt.death.is_some() && !game.hunt.opts.death_anim;
    gpu.begin(if black { [0; 3] } else { world.sky });
    let m_wait = ms_of(t_wait);
    let t_draw = ticks();
    let poser = Poser {
        cars: &game.cars,
        weapon_cars: &game.weapon_cars,
    };
    if !black {
        world.draw(gpu, &game.area, &game.hunt, &poser, &view, pos, fwd, fovy);
    }
    let m_draw = ms_of(t_draw);
    let msg = message
        .as_ref()
        .filter(|m| m.1 > frame)
        .map(|m| m.0.clone());
    let debug = format!(
        "{} {fps:.0}fps cmd {:.0}% {}\n{}\nms: sim {:.1} world {:.1} 2d {:.1} wait {:.1}\n{}\n{}",
        game.info.target,
        gpu.cmdbuf_usage() * 100.0,
        mem_line(),
        sound.map_or("no sound".into(), sound::Sound::status),
        ms[0],
        ms[1],
        ms[2],
        ms[3],
        tick_line(game),
        plan_line(game),
    );
    let t_ui = ticks();
    ui.new_frame();
    let shown = kill
        .as_ref()
        .filter(|k| k.2 > frame)
        .map(|k| (k.0.as_str(), k.1));
    let scope = world.aim_point.filter(|_| !black).map(|p| (p, fovy));
    let show = !(posed && game.hunt.paused);
    ui.screen = debrief.filter(|_| show).and_then(|d| d.scene(game));
    ui.banner = debrief.and_then(|d| d.banner(game));
    ui.draw_top(gpu, game, &game.hunt, &debug, shown, scope);
    ui.draw_bottom(gpu, game, msg.as_deref());
    ui.draw_save_notice(gpu);
    gpu.end();
    let m_ui = ms_of(t_ui);
    [m_draw, m_ui, m_wait]
}

/// What a DHC OS screen's answer makes of [`hunt`]'s result.
fn after(step: Step, d: &debrief::Debrief, game: &Game) -> Option<String> {
    match step {
        Step::Restart => None,
        Step::Menu => Some(d.note(game)),
    }
}
