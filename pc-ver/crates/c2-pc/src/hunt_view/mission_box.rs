//! The mission box on PC and Android: the mission's name, each kill it asks
//! for, the time left, the exit and the locked guns and gear, in the DHC OS
//! terminal's frame and phosphor colours (the kill notice's look). It sits
//! top left under the rounds, where the survival's box goes. The 3DS and the
//! Wii U draw their status screens from the same figures
//! (`c2_core::game::mission_hud`).

use super::dhc_cards::framed;
use super::*;
use crate::menu::palette::{set_theme, AMBER, HI, LO, MD, PANEL};
use c2_core::game::mission_hud::{clock, MissionStatus};

/// The longest text line drawn, in characters: a long name or gear list is
/// cut short rather than run off the screen.
const LINE_CHARS: usize = 44;

/// One line of the box and its ink.
#[derive(Debug, Clone, PartialEq)]
struct Line {
    text: String,
    ink: [f32; 4],
}

/// The box's lines for `s`, in order: the title, the kill requirements, the
/// time, the exit, and the guns and gear.
fn lines(s: &MissionStatus) -> Vec<Line> {
    let mut out = vec![Line {
        text: s.title.clone(),
        ink: HI(),
    }];
    if s.kills.is_empty() {
        out.push(Line {
            text: c2_core::text::tr(c2_core::text::Key::MissionsNoKillsToMake).into(),
            ink: LO(),
        });
    }
    for k in &s.kills {
        let who = if k.name.is_empty() {
            c2_core::text::tr(c2_core::text::Key::MissionsAnyOfItsAnimals)
        } else {
            k.name.as_str()
        };
        let met = k.done >= k.need;
        out.push(Line {
            text: c2_core::text::trf(
                c2_core::text::Key::MissionsKillWho,
                &[&who, &k.done.min(k.need), &k.need],
            ),
            ink: if met { MD() } else { AMBER() },
        });
    }
    out.push(match s.time_left {
        Some(t) => Line {
            text: c2_core::text::trf(
                c2_core::text::Key::MissionsTimeOf,
                &[&clock(t), &clock(s.limit_s)],
            ),
            ink: if t <= 30 { AMBER() } else { MD() },
        },
        None => Line {
            text: c2_core::text::tr(c2_core::text::Key::MissionsNoTimeLimit).into(),
            ink: LO(),
        },
    });
    out.push(match (s.exits, s.exit_open) {
        (0, _) => Line {
            text: c2_core::text::tr(c2_core::text::Key::MissionsNoExitTheKillsEndIt).into(),
            ink: LO(),
        },
        (_, true) => Line {
            text: c2_core::text::tr(c2_core::text::Key::MissionsExitOpen).into(),
            ink: HI(),
        },
        _ => Line {
            text: c2_core::text::tr(c2_core::text::Key::MissionsExitOnceTheKillsAreMet).into(),
            ink: LO(),
        },
    });
    let gear: Vec<&str> = s
        .weapons
        .iter()
        .chain(&s.equipment)
        .map(|g| g.trim())
        .filter(|g| !g.is_empty())
        .collect();
    if !gear.is_empty() {
        out.push(Line {
            text: c2_core::text::trf(c2_core::text::Key::MissionsGear, &[&gear.join(", ")]),
            ink: LO(),
        });
    }
    for l in &mut out {
        if l.text.chars().count() > LINE_CHARS {
            l.text = l.text.chars().take(LINE_CHARS - 1).collect::<String>() + "…";
        }
    }
    out
}

impl HuntView {
    /// The mission box, while the mission goes on; `ammo_bottom` is where
    /// the rounds end (the box goes under them).
    pub(super) fn draw_mission(&self, sprites: &mut Vec<Sprite>, ammo_bottom: f32, scale: f32) {
        if !self.hunt.mission_hud_shown() {
            return;
        }
        let Some(status) = self.hunt.mission_status() else {
            return;
        };
        set_theme(self.setup.pc.dhc_theme);
        let lines = lines(&status);
        let px = 8.0 * scale;
        let step = 12.0 * scale;
        let x = 12.0 * scale;
        let y = (ammo_bottom + 4.0 * scale).max(12.0 * scale);
        let w = lines
            .iter()
            .map(|l| self.hud.label_width(px, &l.text))
            .fold(0.0, f32::max)
            + 16.0 * scale;
        let h = 12.0 * scale + step * lines.len() as f32;
        framed(&self.hud, [x, y, w, h], scale.max(1.0), PANEL(), sprites);
        for (i, l) in lines.iter().enumerate() {
            let ly = y + (6.0 * scale) + step * i as f32;
            sprites.extend(self.hud.label(x + 8.0 * scale, ly, px, l.ink, &l.text));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use c2_core::game::mission_hud::KillLine;

    fn status() -> MissionStatus {
        MissionStatus {
            title: "Rex run".into(),
            kills: vec![
                KillLine {
                    name: "Rex".into(),
                    done: 1,
                    need: 2,
                },
                KillLine {
                    name: String::new(),
                    done: 3,
                    need: 3,
                },
            ],
            time_left: Some(95),
            limit_s: 300,
            entries: 1,
            exits: 1,
            weapons: vec!["Rifle".into()],
            equipment: vec![],
            exit_open: false,
        }
    }

    #[test]
    fn lines_follow_the_status_and_colour_progress() {
        let l = lines(&status());
        let text: Vec<&str> = l.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(
            text,
            [
                "Rex run",
                "Hunt Rex: 1/2",
                "Hunt any of its animals: 3/3",
                "Time 1:35 of 5:00",
                "Exit: opens after trophies",
                "Gear: Rifle",
            ]
        );
        assert_eq!(l[1].ink, AMBER());
        assert_eq!(l[2].ink, MD());
    }

    #[test]
    fn no_limit_no_exit_and_long_lines_are_cut() {
        let mut s = status();
        s.time_left = None;
        s.exits = 0;
        s.kills.clear();
        s.weapons = vec!["x".repeat(80)];
        let l = lines(&s);
        assert!(l.iter().any(|x| x.text == "No time limit"));
        assert!(l.iter().any(|x| x.text == "No exit: trophies end it"));
        assert!(l.iter().any(|x| x.text == "No trophies needed"));
        let gear = l.last().unwrap();
        assert_eq!(gear.text.chars().count(), LINE_CHARS);
        assert!(gear.text.ends_with('…'));
    }

    #[test]
    fn the_clock_turns_amber_in_the_last_half_minute() {
        let mut s = status();
        s.time_left = Some(30);
        let time = lines(&s)
            .into_iter()
            .find(|l| l.text.starts_with("Time"))
            .unwrap();
        assert_eq!(time.ink, AMBER());
    }
}
