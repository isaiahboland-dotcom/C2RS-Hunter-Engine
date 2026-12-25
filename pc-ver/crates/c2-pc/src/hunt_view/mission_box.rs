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

/// The box's lines for `s`, in order: the title, the kind, the kill
/// requirements, the wave figures, the zone's hold, the time, the exit, and
/// the guns and gear.
fn lines(s: &MissionStatus) -> Vec<Line> {
    let mut out = vec![Line {
        text: s.title.clone(),
        ink: HI(),
    }];
    if let Some(kind) = s.kind {
        out.push(Line {
            text: kind.into(),
            ink: HI(),
        });
    }
    if s.kills.is_empty() && s.waves.is_none() {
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
    if let Some(w) = &s.waves {
        if let Some((n, in_s)) = w.next_wave {
            out.push(Line {
                text: c2_core::text::trf(c2_core::text::Key::MissionsWaveIn, &[&n, &clock(in_s)]),
                ink: MD(),
            });
        }
        if let Some(in_s) = w.refill_in {
            out.push(Line {
                text: c2_core::text::trf(c2_core::text::Key::MissionsResupplyIn, &[&clock(in_s)]),
                ink: MD(),
            });
        }
        if let Some((done, need)) = w.wave_kills {
            out.push(Line {
                text: c2_core::text::trf(
                    c2_core::text::Key::MissionsWaveKills,
                    &[&done.min(need), &need],
                ),
                ink: if done >= need { MD() } else { AMBER() },
            });
        }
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
    // A defend has no exit, and a zone is the extraction; no exit line then.
    if s.shows_exit() {
        out.push(match (s.has_exits(), s.exit_open) {
            (false, _) => Line {
                text: c2_core::text::tr(c2_core::text::Key::MissionsNoExitTheTrophiesEndIt).into(),
                ink: LO(),
            },
            (true, true) => Line {
                text: c2_core::text::tr(c2_core::text::Key::MissionsExitOpen).into(),
                ink: HI(),
            },
            (true, false) => Line {
                text: c2_core::text::tr(c2_core::text::Key::MissionsExitOnceTheKillsAreMet).into(),
                ink: LO(),
            },
        });
    }
    if let Some(sec) = s.zone_hold_s {
        out.push(Line {
            text: c2_core::text::trf(c2_core::text::Key::MissionsExtractIn, &[&clock(sec)]),
            ink: AMBER(),
        });
    }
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
            kind: None,
            waves: None,
            zone: false,
            exit_wins: true,
            zone_hold_s: None,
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
    fn an_on_kill_trophy_with_exits_says_the_kills_end_it() {
        let mut s = status();
        s.exit_wins = false;
        s.exits = 2;
        let l = lines(&s);
        assert!(l.iter().any(|x| x.text == "No exit: the trophies end it"));
        assert!(!l.iter().any(|x| x.text.starts_with("Exit")));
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
        assert!(l.iter().any(|x| x.text == "No exit: the trophies end it"));
        assert!(l.iter().any(|x| x.text == "No trophies needed"));
        let gear = l.last().unwrap();
        assert_eq!(gear.text.chars().count(), LINE_CHARS);
        assert!(gear.text.ends_with('…'));
    }

    #[test]
    fn a_horde_shows_its_kind_waves_and_wave_kills() {
        use c2_core::game::mission_hud::WaveStatus;
        let mut s = status();
        s.kind = Some("Horde");
        s.kills.clear();
        s.exits = 0;
        s.waves = Some(WaveStatus {
            next_wave: Some((3, 40)),
            refill_in: None,
            wave_kills: Some((4, 10)),
        });
        let text: Vec<String> = lines(&s).into_iter().map(|l| l.text).collect();
        assert_eq!(text[1], "Horde");
        assert_eq!(text[2], "Wave 3 in 0:40");
        assert_eq!(text[3], "Wave kills 4/10");
        assert!(!text
            .iter()
            .any(|t| t.starts_with("No exit") || t.starts_with("Exit")));
        assert!(!text.iter().any(|t| t == "No kills to make"));
    }

    #[test]
    fn an_extract_in_its_zone_shows_the_hold_and_no_exit() {
        let mut s = status();
        s.kind = Some("Extract");
        s.kills.clear();
        s.zone = true;
        s.exits = 0;
        s.zone_hold_s = Some(12);
        let text: Vec<String> = lines(&s).into_iter().map(|l| l.text).collect();
        assert_eq!(text[1], "Extract");
        assert!(text.contains(&String::from("Extract in 0:12")));
        assert!(!text
            .iter()
            .any(|t| t.starts_with("No exit") || t.starts_with("Exit")));
        s.zone_hold_s = None;
        let text: Vec<String> = lines(&s).into_iter().map(|l| l.text).collect();
        assert!(!text.iter().any(|t| t.starts_with("Extract in")));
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
