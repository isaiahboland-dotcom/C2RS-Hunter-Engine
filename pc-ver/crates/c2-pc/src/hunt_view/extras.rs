//! In-hunt toggles not in the original (each also a setting or bought):
//! - K (`beam_key`): the flashlight's beam, wide (the original) or narrow (reaching
//!   farther, lighting less); remembered in `c2rs.cfg`.
//! - T (`swap_key`): multi ammo's swap between lethal rounds and tranquilizer darts.
//! - C (`dismiss_key`): dismisses the kill notice and the trophy plaque (`kill_cards`).
//! - Advanced observer mode: F (`fly_key`) flies, T stops time (P still pauses all).
//!
//! Keys bound to something in the hunter's key map are left to that.
use super::*;

impl HuntView {
    /// A PC-only key (`PcSettings`'s rebindable ones) went down, and the
    /// hunter bound it to nothing.
    pub(super) fn tap_vk(&self, input: &Input, vk: i32) -> bool {
        keys::pressed(input, vk) && !self.key_bound(vk)
    }

    /// The toggles' keys, once a frame while the hunt is live.
    pub(super) fn update_extras(&mut self, input: &Input) {
        let h = &self.hunt;
        if h.show_exit() || h.paused || h.death.is_some() || h.opts.trophy {
            return;
        }
        self.update_hide_hud_key(input);
        self.update_kill_cards(input);
        if self.setup.flashlight
            && self.view.area.cycle.is_some()
            && self.tap_vk(input, self.setup.pc.beam_key)
        {
            self.toggle_beam();
        }
        if self.hunt.free_observer() {
            let now = std::time::Instant::now();
            let jump = input.pad.pressed(c2_pad::Action::Jump);
            let double_jump = jump
                && self
                    .last_jump_tap
                    .is_some_and(|t| now.duration_since(t).as_secs_f32() <= 0.3);
            if jump {
                self.last_jump_tap = if double_jump { None } else { Some(now) };
            }
            if self.tap_vk(input, self.setup.pc.fly_key) || double_jump {
                let on = self.hunt.toggle_fly();
                self.message = Some((
                    if on {
                        c2_core::text::tr(c2_core::text::Key::InHuntFlying)
                    } else {
                        c2_core::text::tr(c2_core::text::Key::InHuntWalking)
                    }
                    .into(),
                    2.0,
                ));
            }
            if self.tap_vk(input, self.setup.pc.swap_key) || input.pad.pressed(c2_pad::Action::Call)
            {
                let on = self.hunt.toggle_time_stop();
                self.message = Some((
                    if on {
                        c2_core::text::tr(c2_core::text::Key::InHuntTimeStopped)
                    } else {
                        c2_core::text::tr(c2_core::text::Key::InHuntTimeGoing)
                    }
                    .into(),
                    2.0,
                ));
            }
        } else if self.hunt.weapons.multi_ammo() && self.tap_vk(input, self.setup.pc.swap_key) {
            if let Some(m) = self.hunt.swap_ammo() {
                self.message = Some((m.into(), 2.0));
            }
        }
    }

    pub(super) fn toggle_beam(&mut self) {
        if !self.setup.flashlight || self.view.area.cycle.is_none() {
            return;
        }
        self.view.narrow_flashlight = !self.view.narrow_flashlight;
        let narrow = self.view.narrow_flashlight;
        // No message: the beam itself shows which it is.
        // Kept for the next hunt.
        let mut pc = crate::settings::PcSettings::load();
        pc.narrow_flashlight = i32::from(narrow);
        pc.store();
        self.setup.pc.narrow_flashlight = pc.narrow_flashlight;
    }

    /// The hint bar's entries for these toggles.
    pub(super) fn extra_hints(&self, pad: bool) -> Vec<(String, &'static str)> {
        if pad {
            let mut hints = Vec::new();
            if self.hunt.free_observer() {
                hints.push((
                    c2_core::text::tr(c2_core::text::Key::InHuntATwice).into(),
                    c2_core::text::tr(c2_core::text::Key::InHuntFly),
                ));
                hints.push((
                    "X".into(),
                    c2_core::text::tr(c2_core::text::Key::InHuntStopResumeTime),
                ));
            } else if self
                .hunt
                .weapons
                .mee()
                .is_some_and(|m| m.semi_auto && m.full_auto)
                && self.hunt.weapons.cur_anims().ms[c2_core::game::weapon_anim::MODE] > 0
            {
                hints.push((
                    "B".into(),
                    c2_core::text::tr(c2_core::text::Key::InHuntFiringMode),
                ));
            }
            return hints;
        }
        let mut v = Vec::new();
        if self.setup.flashlight && self.view.area.cycle.is_some() {
            v.push((
                "K".into(),
                c2_core::text::tr(c2_core::text::Key::InHuntBeam),
            ));
        }
        if self.hunt.free_observer() {
            v.push(("F".into(), c2_core::text::tr(c2_core::text::Key::InHuntFly)));
            v.push((
                "T".into(),
                c2_core::text::tr(c2_core::text::Key::InHuntStopTime),
            ));
        } else if self.hunt.weapons.multi_ammo() {
            v.push((
                "T".into(),
                c2_core::text::tr(c2_core::text::Key::InHuntLethalTranq),
            ));
        }
        v
    }
}
