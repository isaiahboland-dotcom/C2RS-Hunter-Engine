//! c2rs for the Nintendo 3DS: opens a pack made by `c2-cook` from
//! `sdmc:/3ds/c2rs/`, then menu -> hunt -> menu.
//!
//! Hunting: the world on the top screen, weapons | map | calls on the
//! bottom. Menu: the picks on the top screen, touch steps on the bottom.

#![feature(alloc_error_hook)]

mod app_dir;
mod bench;
mod bench_modes;
mod bench_plan;
mod bench_run;
mod benchmark;
mod bodies;
mod budget;
mod classic_end;
mod damaged_screen;
mod debrief;
mod dhc_look;
mod draw2d;
mod draw_log;
mod get;
mod gpu;
mod hunt;
mod indexed;
mod input;
mod instance_rules;
mod menu;
mod menu_loop;
mod pack_info;
mod packs;
mod perf_ab;
mod play;
mod rules;
mod save;
mod save_notice;
mod screens;
mod script;
mod settings;
mod shadow;
mod shot;
mod skin_cost;
mod skin_order;
mod sound;
mod stands;
mod sys;
mod ui;
mod world;

use anyhow::{Context, Result};
use c2_vfs::Vfs;
use ctru::console::Console;
use ctru::prelude::*;

pub use crate::app_dir::dir;
use crate::gpu::Gpu;
use crate::hunt::PackInfo;
use crate::input::{Io, Touch};
use crate::menu_loop::menu_loop;
use crate::packs::{pick_game, wait_for_start};
use crate::play::{camera, hunt};
use crate::screens::loading_screen;
use crate::sys::{
    __ctru_heap_size, fpscr, mallinfo, out_of_memory, run_fast, text_console, ticks, FPSCR_BOOT,
    TICKS_PER_SEC,
};

/// libctru: linear (GPU- and DSP-visible) memory to reserve at start; the
/// rest of the app's memory becomes the heap. libctru's default is 32 MiB,
/// which leaves an Old 3DS only ~30 MiB of heap; textures, vertex buffers
/// and sounds need under 16 (`c2-cook` checks each pack).
#[no_mangle]
static mut __ctru_linear_heap_size: u32 = 24 << 20;

/// The menu and hunts until the player leaves; `true`: for the PC screens.
fn run(vfs: Vfs, info: PackInfo, apt: &Apt, hid: &mut Hid, gfx: &Gfx) -> Result<bool> {
    let mut gpu = Gpu::new().context("citro3d init failed")?;
    let (script, mut note) = shot::load_script(dir());
    let mut io = Io {
        apt,
        gfx,
        hid,
        script,
        frame: 0,
        touch: Touch::default(),
        shot_n: 0,
        to_pc: false,
    };
    if benchmark::requested() {
        match benchmark::offer(&vfs, &mut gpu, &mut io) {
            benchmark::Choice::Run(modes) => {
                return benchmark::run(&vfs, &info, modes, &mut gpu, &mut io).map(|()| false)
            }
            benchmark::Choice::Play => {}
            benchmark::Choice::Quit => return Ok(false),
        }
    }
    // A save that cannot be read is never written over: delete it, or leave.
    if let Some(path) = save::damaged(settings::Settings::load().hunter) {
        if !damaged_screen::ask(&vfs, &mut gpu, &mut io, &path) {
            return Ok(false);
        }
    }
    loop {
        let Some(setup) = menu_loop(&vfs, &info, &mut gpu, &mut io, note.take())? else {
            return Ok(io.to_pc);
        };
        loop {
            match hunt(&vfs, &info, setup.clone(), &mut gpu, &mut io) {
                Ok(Some(n)) => note = Some(n),
                Ok(None) if !io.quit() && io.apt.main_loop() => continue,
                Ok(None) => {}
                Err(e) => note = Some(format!("{e:#}")),
            }
            break;
        }
        if io.quit() || !io.apt.main_loop() {
            return Ok(false);
        }
    }
}

fn main() {
    let apt = Apt::new().ok();
    let hid = Hid::new().ok();
    let gfx = Gfx::new().ok();
    let (Some(apt), Some(mut hid), Some(gfx)) = (apt, hid, gfx) else {
        return;
    };
    let _console = Console::new(gfx.bottom_screen.borrow_mut());
    std::alloc::set_alloc_error_hook(out_of_memory);
    unsafe {
        // 804 MHz and the extra cache on New 3DS (no effect on Old 3DS).
        ctru_sys::osSetSpeedupEnable(true);
        // C-Stick and ZL/ZR on New 3DS.
        let _ = ctru_sys::irrstInit();
    }
    FPSCR_BOOT.store(fpscr(), std::sync::atomic::Ordering::Relaxed);
    run_fast();
    // Before any text is built: menu lists and HUD labels are made once.
    c2_core::text::set_lang(settings::Settings::saved_lang());
    println!("c2rs for 3DS (test build)\n");
    get::recover();
    let Some((pack, vfs, info)) = pick_game(&apt, &mut hid, &gfx) else {
        unsafe { ctru_sys::irrstExit() };
        return;
    };
    save::use_pack(&pack);
    println!("pack: {}", pack.display());
    let ran = run(vfs, info, &apt, &mut hid, &gfx);
    // What couldn't be saved is copied elsewhere before it is dropped.
    let unsaved = save::close();
    let to_pc = matches!(ran, Ok(true)) && unsaved.is_empty();
    if ran.is_err() || !unsaved.is_empty() {
        text_console();
        if let Err(e) = ran {
            println!(
                "{}",
                c2_core::text::trf(
                    c2_core::text::Key::OtherCrashError,
                    &[&format_args!("{e:#}")]
                )
            );
        }
        for line in &unsaved {
            println!("\n{line}");
        }
        // Closed from the HOME menu, this returns at once.
        wait_for_start(&apt, &mut hid, &gfx);
    }
    // The pack and the graphics are closed, so either can be replaced.
    if to_pc {
        text_console();
        let detail = vec![
            c2_core::text::tr(c2_core::text::Key::OtherUpdateOrDownload).into(),
            c2_core::text::tr(c2_core::text::Key::OtherGoingBackCloses).into(),
        ];
        if let Err(e) = get::offer(
            c2_core::text::tr(c2_core::text::Key::OtherGetFromPc2),
            detail,
            Vec::new(),
            true,
            &apt,
            &mut hid,
            &gfx,
        ) {
            println!("{e}");
            wait_for_start(&apt, &mut hid, &gfx);
        }
    }
    unsafe { ctru_sys::irrstExit() };
}
