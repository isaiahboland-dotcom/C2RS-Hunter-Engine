//! The setup menu's frame loop.

use anyhow::Result;
use c2_vfs::Vfs;
use ctru::prelude::*;

use crate::gpu::Gpu;
use crate::hunt::{PackInfo, Setup};
use crate::input::{read_pad, Io};
use crate::menu::Menu;
use crate::screens::loading_screen;
use crate::{get, menu, save, ticks, TICKS_PER_SEC};

/// The setup menu until a hunt is picked (`None`: quit).
pub(crate) fn menu_loop(
    vfs: &Vfs,
    info: &PackInfo,
    gpu: &mut Gpu,
    io: &mut Io,
    note: Option<String>,
) -> Result<Option<Setup>> {
    // A big pack's menu takes a moment to open on an Old 3DS.
    loading_screen(
        vfs,
        gpu,
        c2_core::text::tr(c2_core::text::Key::CommonLoadingMenu),
    );
    let mut m = Menu::new(vfs, info.clone())?;
    if let Some(n) = note {
        m.set_message(n);
    }
    m.offer_waiting();
    // L was used for L+SELECT (a screenshot) while held: its release is
    // not the terminal's Back.
    let mut l_combo = false;
    let mut confirmed = false;
    let mut last = ticks();
    while io.apt.main_loop() {
        let now = ticks();
        save::tick(((now - last) as f64 / TICKS_PER_SEC * 1000.0) as u32);
        last = now;
        let (held, down) = io.keys();
        let (_, mut tap) = read_pad(io.hid, held, down, &mut io.touch);
        if let Some(t) = io.script_tap() {
            tap = Some(t);
        }
        if held.contains(KeyPad::L) && down.contains(KeyPad::SELECT) {
            l_combo = true;
        }
        let l_up = io.hid.keys_up().contains(KeyPad::L);
        let l_back = l_up && !l_combo;
        if l_up {
            l_combo = false;
        }
        let k = menu::Keys {
            up: down.contains(KeyPad::DPAD_UP),
            down: down.contains(KeyPad::DPAD_DOWN),
            left: down.contains(KeyPad::DPAD_LEFT),
            right: down.contains(KeyPad::DPAD_RIGHT),
            a: down.contains(KeyPad::A),
            b: down.contains(KeyPad::B),
            x: down.contains(KeyPad::X),
            y: down.contains(KeyPad::Y),
            l: l_back,
            r: down.contains(KeyPad::R),
            start: down.contains(KeyPad::START),
            select: down.contains(KeyPad::SELECT) && !held.contains(KeyPad::L),
        };
        let pick = if m.terminal_active() || m.terminal_booting() {
            // The DHC OS terminal: lists and pages (`menu::terminal`).
            m.term_input(k, tap)
        } else if m.missions_active() {
            // The Missions tab: rows and the unlock question (`menu::missions`).
            m.missions_input(k, tap)
        } else if m.guide_active() {
            // The Field Guide: lists and files (`menu::guide`).
            m.guide_input(k, tap);
            None
        } else if m.trophy_archive_active() {
            // The Trophy Room choice / Archive (`menu::archive`).
            m.trophy_archive_input(k, tap)
        } else {
            let mut pick = tap.and_then(|(x, y)| m.tap(x, y));
            if down.contains(KeyPad::A) {
                pick = pick.or_else(|| m.next());
            }
            if down.contains(KeyPad::B) {
                m.back();
            }
            if down.contains(KeyPad::START) {
                m.start_button();
            }
            // A grid with pages: the D-Pad turns them.
            if down.contains(KeyPad::DPAD_LEFT) {
                m.flip_page(-1);
            }
            if down.contains(KeyPad::DPAD_RIGHT) {
                m.flip_page(1);
            }
            pick
        };
        let pick = pick.filter(|setup| m.trophies_ready(setup));
        // Not on the terminal's pages, where X has its own use.
        if down.contains(KeyPad::X) && !m.terminal_active() && m.pc_button() {
            io.to_pc = true;
            return Ok(None);
        }
        if m.quit || io.quit() {
            return Ok(None);
        }
        if std::mem::take(&mut m.reload) {
            loading_screen(
                vfs,
                gpu,
                c2_core::text::tr(c2_core::text::Key::CommonLoadingMenu),
            );
            m = Menu::new(vfs, info.clone())?;
        }
        // A new profile: the name on the system keyboard.
        if std::mem::take(&mut m.want_name) {
            use ctru::applets::swkbd::{
                Button, ButtonConfig, Filters, Kind, SoftwareKeyboard, ValidInput,
            };
            let mut kb = SoftwareKeyboard::new(Kind::Normal, ButtonConfig::LeftRight);
            kb.set_hint_text(Some(c2_core::text::tr(
                c2_core::text::Key::MainMenuProfileNameHint,
            )));
            kb.set_max_text_len(20);
            // `set_max_text_len` also asks for exactly that many letters
            // (OK stayed greyed out): any name, up to 20.
            kb.set_validation(ValidInput::NotEmptyNotBlank, Filters::empty());
            if let Ok((name, Button::Right)) = kb.launch(io.apt, io.gfx) {
                m.new_hunter(name.trim());
            }
        }
        m.sync_pics(vfs);
        gpu.begin([0, 0, 0]);
        m.draw(gpu);
        m.draw_save_notice(gpu);
        gpu.end();
        if !std::mem::replace(&mut confirmed, true) {
            get::confirm();
        }
        if let Some(msg) = io.screenshot(held, down) {
            m.set_message(msg);
        }
        io.frame += 1;
        if pick.is_some() {
            return Ok(pick);
        }
    }
    Ok(None)
}
