//! The end of a hunt with DHC OS off: what the leave prompt says and its
//! buttons do, what ends the hunt, and what that writes. Nothing here touches
//! the console, so `c2-cook` builds it on the host and tests it.

use c2_core::dhc::hunt_end::console::Books;
use c2_core::game::{Hunt, HuntEnd, HuntRecord, Outcome};
use c2_core::trophy_collection::Trophy;
use c2_formats::sav::Save;

/// Over a dead hunter's prompt, the bottom screen's button to the main menu
/// (x, y, w, h), on the map.
pub const MENU_BUTTON: [f32; 4] = [96.0, 120.0, 128.0, 36.0];

/// The prompt is up over a dead hunter: there is nothing to resume.
pub fn dead_prompt(hunt: &Hunt) -> bool {
    hunt.death.is_some() && hunt.show_exit()
}

/// A and B at the leave prompt. Alive, they answer a prompt that was asked
/// for (START): yes and no. Over a dead hunter both leave for the main menu
/// at once, as the end 12 s after the death would.
pub fn answer(hunt: &mut Hunt, confirm: bool, cancel: bool) {
    if dead_prompt(hunt) {
        if confirm || cancel {
            hunt.confirm_exit();
        }
    } else if hunt.exit_prompt {
        if confirm {
            hunt.confirm_exit();
        }
        if cancel {
            hunt.exit_prompt = false;
        }
    }
}

/// Whether a tap at bottom-screen pixel (x, y) is on [`MENU_BUTTON`].
pub fn menu_tap(hunt: &Hunt, x: f32, y: f32) -> bool {
    let [left, top, w, h] = MENU_BUTTON;
    dead_prompt(hunt) && x >= left && y >= top && x < left + w && y < top + h
}

/// The top screen's prompt, line by line.
pub fn prompt_lines(hunt: &Hunt) -> [&'static str; 3] {
    let answers = if dead_prompt(hunt) {
        c2_core::text::tr(c2_core::text::Key::InHuntExitHintMenu)
    } else {
        c2_core::text::tr(c2_core::text::Key::InHuntExitHintNo)
    };
    [
        c2_core::text::tr(c2_core::text::Key::InHuntLeaveTitle),
        answers,
        c2_core::text::tr(c2_core::text::Key::InHuntRestartHint),
    ]
}

/// The prompt's line under the map; `None`: it has none to say.
pub fn status(hunt: &Hunt) -> Option<&'static str> {
    if dead_prompt(hunt) {
        Some(c2_core::text::tr(
            c2_core::text::Key::InHuntStatusMenuRestart,
        ))
    } else if hunt.exit_prompt {
        Some(c2_core::text::tr(c2_core::text::Key::InHuntStatusLeave))
    } else {
        None
    }
}

/// Why a hunt is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// Y or X at the prompt: the same hunt again, this one unsaved.
    Restart,
    /// Left alive: saved, back to the menu.
    Left,
    /// A survival's death (or its end after confirming while dead).
    Survival,
    /// Died: nothing saved, back to the menu.
    Died,
}

/// Whether this frame ends the hunt (`restart`: Y or X pressed).
pub fn end(hunt: &Hunt, restart: bool) -> Option<End> {
    if restart && hunt.show_exit() && !hunt.opts.trophy {
        return Some(End::Restart);
    }
    Some(match hunt.outcome()? {
        Outcome::Exited => End::Left,
        Outcome::Died if hunt.survival.is_some() => End::Survival,
        Outcome::Died => End::Died,
    })
}

/// What an ended hunt writes.
pub struct Kept {
    end: End,
    /// The save, of a hunt left alive: dying and restarting drop this hunt's
    /// trophies and score.
    pub room: Option<Save>,
    /// The trophies that found no stand in it, kept with it.
    pub overflow: Vec<Trophy>,
    /// The record's lines, as on the PC: the kills, the hunt for one left
    /// alive, the deploy, rounds and scans. A hunt gives them once.
    pub lines: Option<HuntRecord>,
    wave: u32,
    kills: usize,
}

/// Takes what the hunt that ends with `end` keeps.
pub fn keep(hunt: &mut Hunt, end: End, books: &Books) -> Kept {
    let (wave, kills) = (hunt.wave(), hunt.kills.len());
    let weapon = |i: usize| books.weapons.get(i).cloned().unwrap_or_default();
    let lines = hunt.take_record(&HuntEnd {
        completed: end == End::Left,
        map: &books.map,
        area: &books.area,
        weapon: &weapon,
        best_score: 0,
    });
    let (room, overflow) = hunt.take_trophies(end == End::Left);
    Kept {
        end,
        room,
        overflow,
        lines,
        wave,
        kills,
    }
}

impl Kept {
    /// Hands the save (with its overflow) and the lines to `write`, which answers whether they
    /// are written, and returns the title's line (`None`: a new hunt
    /// follows).
    pub fn write(
        self,
        write: impl FnOnce((Option<Save>, Vec<Trophy>), Option<HuntRecord>) -> bool,
    ) -> Option<String> {
        let score = self.room.as_ref().map_or(0, |r| r.score);
        let saved = write((self.room, self.overflow), self.lines);
        match self.end {
            End::Restart => None,
            End::Left if saved => Some(c2_core::text::trf(
                c2_core::text::Key::InHuntSavedScore,
                &[&score],
            )),
            End::Left => Some(c2_core::text::trf(
                c2_core::text::Key::InHuntNotSavedScore,
                &[&score],
            )),
            // A survival ends this way: its kills and wave are recorded.
            End::Survival => Some(c2_core::text::trf(
                c2_core::text::Key::InHuntSurvivedKills,
                &[&self.wave, &self.kills],
            )),
            End::Died => Some(c2_core::text::tr(c2_core::text::Key::InHuntDebriefDied).into()),
        }
    }
}
