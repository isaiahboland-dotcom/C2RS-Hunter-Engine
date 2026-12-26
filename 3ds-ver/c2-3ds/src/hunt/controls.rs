//! Turning 3DS input into the simulation's controls, frame by frame.

use c2_core::game::{GameEvent, HuntInput};
use c2_core::player::Controls;
use c2_formats::car::Car;

use super::{Game, TrophyAsk, MAX_TICKS, TICK_MS};

/// What the hunter does with the 3DS controls.
#[derive(Debug, Clone, Copy, Default)]
pub struct Pad {
    /// Circle Pad, -1..1 (x right, y up).
    pub stick: (f32, f32),
    /// Look: C-Stick, touch drag (pixels this frame).
    pub look: (f32, f32),
    pub turn_left: bool,
    pub turn_right: bool,
    pub look_up: bool,
    pub look_down: bool,
    pub fire: bool,
    pub run: bool,
    pub jump: bool,
    pub crouch: bool,
    /// ZL pressed this frame (stealth crouch toggles).
    pub crouch_down: bool,
    /// L held, and released this frame (crouch on L: hold / tap).
    pub l_held: bool,
    pub l_up: bool,
    // Pressed this frame:
    pub toggle_weapon: bool,
    pub next_weapon: bool,
    pub binoculars: bool,
    pub call: bool,
    pub pause: bool,
    pub escape: bool,
    pub confirm: bool,
    pub cancel: bool,
    /// Y / X at the leave prompt (or once dead): a new hunt, same setup.
    pub restart: bool,
    /// Pressed this frame: L, R (the trophy room's controls).
    pub l_down: bool,
    pub r_down: bool,
    /// From the bottom screen: a weapon (index), a call (AI).
    pub select_weapon: Option<usize>,
    pub select_call: Option<i32>,
    /// Use one extra ammo refill.
    pub resupply: bool,
    /// From the bottom screen: switch the gun's firing mode.
    pub switch_mode: bool,
}

impl Game {
    /// The trophy room's buttons: L / R move the trophy shown to the next
    /// free stand that way, D-Pad Down removes it, D-Pad Right locks or
    /// unlocks it (both asked: A yes, B no); X / Y look, as in a hunt (the
    /// owner's ask). They don't do their hunt jobs here. A message to show,
    /// if any.
    pub fn trophy_buttons(&mut self, pad: &mut Pad) -> Option<String> {
        if !self.hunt.opts.trophy {
            return None;
        }
        let mut msg = None;
        let asked = self.ask.is_some();
        if let Some(a) = self.ask {
            if pad.confirm {
                match a {
                    TrophyAsk::Remove => self.hunt.remove_current_trophy(),
                    TrophyAsk::Lock => {
                        let _ = self.hunt.toggle_lock_current();
                    }
                }
                self.ask = None;
            } else if pad.cancel {
                self.ask = None;
            }
        } else if let Some(slot) = self.hunt.trophy_body {
            let locked = self.hunt.room.bodies.get(slot).is_some_and(|b| b.locked());
            for (on, dir) in [(pad.l_down, -1), (pad.r_down, 1)] {
                if on && !self.hunt.move_current_trophy(&self.area, dir) {
                    msg = Some(c2_core::text::tr(c2_core::text::Key::InHuntNoFreeStand).into());
                }
            }
            if pad.next_weapon {
                if locked {
                    msg = Some(c2_core::text::tr(c2_core::text::Key::InHuntTrophyLocked).into());
                } else {
                    self.ask = Some(TrophyAsk::Remove);
                }
            }
            if pad.toggle_weapon {
                self.ask = Some(TrophyAsk::Lock);
            }
        }
        // Not their hunt jobs.
        (pad.fire, pad.jump, pad.restart) = (false, false, false);
        (pad.next_weapon, pad.toggle_weapon) = (false, false);
        // A / B answered the question (else they answer the leave prompt).
        if asked {
            (pad.confirm, pad.cancel) = (false, false);
        }
        msg
    }

    /// Runs the simulation for `dt` seconds of real time.
    pub fn update(&mut self, pad: &Pad, dt: f32) {
        use crate::settings::CrouchKey;
        let key = self.setup.crouch_key;
        if pad.run {
            if key == CrouchKey::DpadUp {
                self.gait = (self.gait + 1) % 3;
                self.run = self.gait == 1;
            } else {
                self.run = !self.run;
            }
        }
        // Crouch on L: held a quarter second it crouches (or toggles the
        // stealth crouch), a tap jumps.
        let mut l_jump = false;
        let mut l_crouch = false;
        if key == CrouchKey::L {
            if pad.l_held {
                let was = self.l_ms;
                self.l_ms += dt * 1000.0;
                if was < 250.0 && self.l_ms >= 250.0 && self.setup.stealth {
                    self.crouched = !self.crouched;
                }
                l_crouch = self.l_ms >= 250.0;
            } else {
                l_jump = pad.l_up && self.l_ms < 250.0;
                self.l_ms = 0.0;
            }
        }
        // DHC OS: its field menu answers instead of the prompt, and a dead
        // hunter's camera can't be paused (the recap follows it).
        let dhc = self.setup.dhc_terminal;
        if pad.pause && !(dhc && self.hunt.death.is_some()) {
            self.hunt.toggle_pause();
        }
        if pad.escape {
            self.hunt.press_escape();
        }
        if !dhc {
            crate::classic_end::answer(&mut self.hunt, pad.confirm, pad.cancel);
        }
        if self.setup.stealth && key == CrouchKey::Zl && pad.crouch_down {
            self.crouched = !self.crouched;
        }
        let crouch = match key {
            CrouchKey::DpadUp => self.gait == 2,
            _ if self.setup.stealth => self.crouched,
            CrouchKey::Zl => pad.crouch,
            CrouchKey::L => l_crouch,
        };
        let jump = match key {
            CrouchKey::L => l_jump,
            _ => pad.jump,
        };
        // Crouched in stealth: aim by turning the console.
        let mut look = pad.look;
        if let (Some(k), true) = (self.gyro, crouch) {
            let mut r = ctru_sys::angularRate { x: 0, z: 0, y: 0 };
            unsafe { ctru_sys::hidGyroRead(&mut r) };
            // Degrees turned this frame, as look units (0.0025 rad each,
            // as the core turns them), scaled by the setting; a hand's
            // tremor (under GYRO_DEADZONE degrees/s) ignored.
            let gain = self.setup.gyro_k;
            let units = |raw: i16| {
                let dps = f32::from(raw) * k;
                let dps = dps.signum() * (dps.abs() - GYRO_DEADZONE).max(0.0);
                dps * gain * dt * (std::f32::consts::PI / 180.0) / 0.0025
            };
            look.0 -= units(r.z);
            look.1 -= units(r.y);
        }
        let (sx, sy) = pad.stick;
        let controls = Controls {
            forward: sy > 0.35,
            backward: sy < -0.35,
            strafe_left: sx < -0.35,
            strafe_right: sx > 0.35,
            turn_left: pad.turn_left,
            turn_right: pad.turn_right,
            look_up: pad.look_up,
            look_down: pad.look_down,
            crouch,
            jump,
            run: self.run,
            mouse: look,
            mouse_sens: f32::from(128u8),
        };
        if let Some(ai) = pad.select_call {
            self.hunt.target_call = ai;
        }
        if pad.resupply && self.resupplies > 0 && self.hunt.death.is_none() {
            self.hunt.weapons.resupply();
            self.resupplies -= 1;
            self.events.push(GameEvent::Message(
                c2_core::text::tr(c2_core::text::Key::InHuntAmmoRefilled).into(),
            ));
        }
        let select = if let Some(w) = pad.select_weapon {
            Some(w)
        } else if pad.next_weapon {
            let w = &self.hunt.weapons;
            let carried = self.setup.carried();
            let cur = carried.iter().position(|&i| i == w.current);
            let next = cur.map_or(0, |c| (c + 1) % carried.len().max(1));
            carried.get(next).copied()
        } else {
            None
        };
        let input = HuntInput {
            controls,
            fire: pad.fire,
            toggle_weapon: pad.toggle_weapon,
            select_weapon: select,
            toggle_binoculars: pad.binoculars,
            switch_mode: pad.switch_mode,
            call: pad.call && self.setup.callable(self.hunt.target_call),
            ..Default::default()
        };
        self.run_ticks(input, dt);
    }

    /// A frame with the controls elsewhere (a DHC OS screen): the hunt goes
    /// on without them, a toggled crouch kept; a finished one with no death
    /// camera stands still.
    pub fn idle(&mut self, dt: f32) {
        self.l_ms = 0.0;
        if c2_core::dhc::hunt_end::console::frozen(&self.hunt) {
            self.ticks_last = 0;
            return;
        }
        let crouch = match self.setup.crouch_key {
            crate::settings::CrouchKey::DpadUp => self.gait == 2,
            _ => self.setup.stealth && self.crouched,
        };
        let input = HuntInput {
            controls: Controls {
                crouch,
                mouse_sens: f32::from(128u8),
                ..Controls::default()
            },
            ..Default::default()
        };
        self.run_ticks(input, dt);
    }

    fn run_ticks(&mut self, mut input: HuntInput, dt: f32) {
        // At most `MAX_TICKS` per frame: past that the game slows down
        // instead of spending ever longer catching up (a slow tick would
        // otherwise make the next frame need more of them).
        self.acc_ms = (self.acc_ms + dt * 1000.0).min((MAX_TICKS * TICK_MS) as f32);
        self.ticks_last = 0;
        let cars: Vec<Option<&Car>> = self.cars.iter().map(Option::as_deref).collect();
        while self.acc_ms >= TICK_MS as f32 {
            self.prev_cam = self.hunt.camera().0;
            self.hunt
                .tick(&self.area, &cars, &input, TICK_MS as i32, &mut self.events);
            input.controls.mouse = (0.0, 0.0);
            input.toggle_weapon = false;
            input.select_weapon = None;
            input.toggle_binoculars = false;
            input.switch_mode = false;
            input.call = false;
            self.acc_ms -= TICK_MS as f32;
            self.ticks_last += 1;
        }
    }

    /// Fraction of a tick since the last one (for camera interpolation).
    pub fn alpha(&self) -> f32 {
        self.acc_ms / TICK_MS as f32
    }
}

/// Gyro rates below this (degrees/s) are a hand's tremor, not aim.
const GYRO_DEADZONE: f32 = 2.5;

/// Turns the gyroscope on for a stealth hunt: its raw-to-degrees/s factor.
pub(super) fn gyro_on(stealth: bool) -> Option<f32> {
    if !stealth || unsafe { ctru_sys::HIDUSER_EnableGyroscope() } < 0 {
        return None;
    }
    let mut k = 0.0f32;
    let ok = unsafe { ctru_sys::HIDUSER_GetGyroscopeRawToDpsCoefficient(&mut k) } >= 0;
    Some(if ok && k > 0.0 { k } else { 1.0 / 14.375 })
}

impl Drop for Game {
    fn drop(&mut self) {
        if self.gyro.is_some() {
            let _ = unsafe { ctru_sys::HIDUSER_DisableGyroscope() };
        }
    }
}
