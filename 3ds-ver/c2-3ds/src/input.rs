//! Keys and touches, and the test script's part in them.

use ctru::prelude::*;

use crate::hunt::Pad;
use crate::script::Script;
use crate::{dir, shot};

/// A touch in progress: where it started, where it was last frame, and
/// whether it has moved far enough to be a drag (look) rather than a tap.
#[derive(Default)]
pub(crate) struct Touch {
    start: Option<(f32, f32)>,
    last: (f32, f32),
    dragged: bool,
}

/// Keys to the hunt's controls, and a finished tap on the bottom screen.
pub(crate) fn read_pad(
    hid: &Hid,
    held: KeyPad,
    down: KeyPad,
    touch: &mut Touch,
) -> (Pad, Option<(f32, f32)>) {
    let (cx, cy) = hid.circlepad_position();
    let mut cs = ctru_sys::circlePosition { dx: 0, dy: 0 };
    unsafe { ctru_sys::irrstCstickRead(&mut cs) };
    let mut look = (f32::from(cs.dx) / 12.0, -f32::from(cs.dy) / 12.0);
    let mut tap = None;
    if held.contains(KeyPad::TOUCH) {
        let (x, y) = hid.touch_position();
        let p = (f32::from(x), f32::from(y));
        match touch.start {
            None => {
                *touch = Touch {
                    start: Some(p),
                    last: p,
                    dragged: false,
                }
            }
            Some(s) => {
                if !touch.dragged && (p.0 - s.0).hypot(p.1 - s.1) > 6.0 {
                    touch.dragged = true;
                }
                if touch.dragged {
                    look.0 += (p.0 - touch.last.0) * 2.0;
                    look.1 += (p.1 - touch.last.1) * 2.0;
                }
                touch.last = p;
            }
        }
    } else {
        if !touch.dragged {
            tap = touch.start;
        }
        *touch = Touch::default();
    }
    let stick = |v: i16| (f32::from(v) / 150.0).clamp(-1.0, 1.0);
    let pad = Pad {
        stick: (stick(cx), stick(cy)),
        look,
        // Face buttons look (a second stick for the Old 3DS); the D-Pad
        // does what they did. A / B still answer the leave prompt.
        turn_left: held.contains(KeyPad::Y),
        turn_right: held.contains(KeyPad::A),
        look_up: held.contains(KeyPad::X),
        look_down: held.contains(KeyPad::B),
        fire: held.contains(KeyPad::R),
        run: down.contains(KeyPad::DPAD_UP),
        jump: held.contains(KeyPad::L),
        crouch: held.contains(KeyPad::ZL),
        crouch_down: down.contains(KeyPad::ZL),
        l_held: held.contains(KeyPad::L),
        l_up: hid.keys_up().contains(KeyPad::L),
        toggle_weapon: down.contains(KeyPad::DPAD_RIGHT),
        next_weapon: down.contains(KeyPad::DPAD_DOWN),
        binoculars: down.contains(KeyPad::DPAD_LEFT),
        call: down.contains(KeyPad::ZR),
        pause: down.contains(KeyPad::SELECT) && !held.contains(KeyPad::L),
        escape: down.contains(KeyPad::START),
        confirm: down.contains(KeyPad::A),
        cancel: down.contains(KeyPad::B),
        restart: down.contains(KeyPad::Y) || down.contains(KeyPad::X),
        l_down: down.contains(KeyPad::L),
        r_down: down.contains(KeyPad::R),
        select_weapon: None,
        select_call: None,
        resupply: false,
        switch_mode: false,
    };
    (pad, tap)
}

/// Input and test-script state shared by the menu and the hunts.
pub(crate) struct Io<'a> {
    pub(crate) apt: &'a Apt,
    /// For the system keyboard (a new hunter's name).
    pub(crate) gfx: &'a Gfx,
    pub(crate) hid: &'a mut Hid,
    pub(crate) script: Option<Script>,
    /// Frames since start (the test script counts these).
    pub(crate) frame: u32,
    pub(crate) touch: Touch,
    pub(crate) shot_n: u32,
    /// The menu was left for the PC screens.
    pub(crate) to_pc: bool,
}

impl Io<'_> {
    /// Next frame's keys (held, pressed), with the test script's.
    pub(crate) fn keys(&mut self) -> (KeyPad, KeyPad) {
        self.hid.scan_input();
        let (mut held, mut down) = (self.hid.keys_held(), self.hid.keys_down());
        if let Some(s) = self.script.as_ref() {
            let (h, d) = shot::keys(s, self.frame);
            held |= h;
            down |= d;
        }
        (held, down)
    }

    pub(crate) fn script_tap(&self) -> Option<(f32, f32)> {
        self.script.as_ref().and_then(|s| s.tap(self.frame))
    }

    pub(crate) fn quit(&self) -> bool {
        self.script.as_ref().is_some_and(|s| s.done(self.frame))
    }

    /// L+SELECT, or the script: save the top screen.
    pub(crate) fn screenshot(&mut self, held: KeyPad, down: KeyPad) -> Option<String> {
        let name = (held.contains(KeyPad::L) && down.contains(KeyPad::SELECT))
            .then(|| {
                self.shot_n += 1;
                format!("shot{:03}", self.shot_n)
            })
            .or_else(|| {
                let s = self.script.as_ref()?;
                s.shot(self.frame).map(str::to_string)
            })?;
        let p = format!("{}/shots/{name}.tga", dir());
        Some(match shot::save_top(&p) {
            Ok(()) => c2_core::text::trf(c2_core::text::Key::OtherShotSaved, &[&p]),
            Err(e) => c2_core::text::trf(c2_core::text::Key::OtherShotFailed, &[&e]),
        })
    }
}
