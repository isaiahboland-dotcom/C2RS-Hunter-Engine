//! The places and text lines of the 3DS mission briefing: the top screen's
//! gun pictures, dinosaur and map, the bottom screen's lines (each gun with
//! its rounds and tranquilizers, then the rules) and buttons. What it says
//! is `c2_core::dhc::briefing`. Pure (no GPU, no pack), so `c2-cook` runs
//! its tests on the host.

use c2_core::dhc::briefing::Briefing;

use super::missions_view::{fit, wrap};

// The top screen, 400x240, under the title line.
pub const GUN_PICS: [f32; 4] = [4.0, 20.0, 124.0, 216.0];
/// More guns than this stand in two columns, without their names.
const GUNS_NAMED: usize = 3;
/// Gun pictures at most.
pub const GUN_PICTURES: usize = 10;
/// A menu picture's height over its width.
const PIC_SHAPE: f32 = 0.58;
pub const SHOW: [f32; 4] = [134.0, 44.0, 132.0, 77.0];
pub const SHOW_COUNT_Y: f32 = 30.0;
pub const SHOW_NAME_Y: f32 = 130.0;
/// Characters across a line of the middle column.
pub const SHOW_CHARS: usize = 16;
pub const MAP: [f32; 4] = [272.0, 20.0, 124.0, 124.0];
pub const LEGEND_Y: f32 = 150.0;
pub const STATUS_Y: f32 = 178.0;
/// Characters across the map's column.
pub const SIDE_CHARS: usize = 15;
/// Characters across the title line.
pub const TITLE_CHARS: usize = 48;

// The bottom screen, 320x240.
pub const LINE_X: f32 = 8.0;
pub const LINE_TOP: f32 = 6.0;
pub const LINE_PITCH: f32 = 12.0;
/// Characters across a line.
pub const CHARS: usize = 38;
/// Lines on a page: the only one, and one of several (over "More").
pub const LINES: usize = 14;
pub const LINES_PAGED: usize = 12;
pub const MORE: [f32; 4] = [4.0, 152.0, 312.0, 24.0];
/// The hint, or why the mission did not start.
pub const MESSAGE_Y: f32 = 184.0;
pub const BACK: [f32; 4] = [4.0, 200.0, 100.0, 36.0];
pub const PREV: [f32; 4] = [108.0, 200.0, 34.0, 36.0];
pub const NEXT: [f32; 4] = [146.0, 200.0, 34.0, 36.0];
pub const START: [f32; 4] = [184.0, 200.0, 132.0, 36.0];

/// How a line stands out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// A gun or the goal.
    Strong,
    Plain,
}

/// The bottom screen's lines: each gun with its rounds and tranquilizers at
/// the line's right end, then the rules.
pub fn lines(b: &Briefing) -> Vec<(Tone, String)> {
    let mut out: Vec<(Tone, String)> = b
        .guns
        .iter()
        .map(|g| {
            let load = format!("{}, {}", g.ammo(), g.tranq_label());
            let name = fit(&g.name, CHARS.saturating_sub(load.chars().count() + 1));
            let gap = CHARS.saturating_sub(name.chars().count() + load.chars().count());
            (Tone::Strong, format!("{name}{}{load}", " ".repeat(gap)))
        })
        .collect();
    for (i, r) in b.rules.iter().enumerate() {
        let tone = if i == 0 { Tone::Strong } else { Tone::Plain };
        for (k, l) in wrap(r, CHARS - 2).into_iter().enumerate() {
            let lead = if k == 0 { "- " } else { "  " };
            out.push((tone, format!("{lead}{l}")));
        }
    }
    out
}

/// Lines on a page, and the pages, for `n` lines.
pub fn pages(n: usize) -> (usize, usize) {
    if n <= LINES {
        (LINES, 1)
    } else {
        (LINES_PAGED, n.div_ceil(LINES_PAGED))
    }
}

/// Gun `i` of `n`: its picture's place, and whether its name goes under it.
pub fn gun_pic(i: usize, n: usize) -> ([f32; 4], bool) {
    let [x, y, w, h] = GUN_PICS;
    if n <= GUNS_NAMED {
        let ph = 54.0;
        let pw = ph / PIC_SHAPE;
        return ([x + (w - pw) / 2.0, y + i as f32 * (h / 3.0), pw, ph], true);
    }
    let pw = (w - 4.0) / 2.0;
    let (col, row) = ((i % 2) as f32, (i / 2) as f32);
    (
        [x + col * (pw + 4.0), y + row * 42.0, pw, pw * PIC_SHAPE],
        false,
    )
}

/// A cell on the map picture.
pub fn on_map(cell: [f32; 2]) -> (f32, f32) {
    let k = MAP[2] / c2_formats::map::MAP_SIZE as f32;
    (
        MAP[0] + (cell[0] * k).clamp(0.0, MAP[2]),
        MAP[1] + (cell[1] * k).clamp(0.0, MAP[3]),
    )
}

/// An exit's radius on the map picture, never too small to see.
pub fn exit_radius(cells: f32) -> f32 {
    (cells * MAP[2] / c2_formats::map::MAP_SIZE as f32).max(3.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tap {
    Back,
    Start,
    Prev,
    Next,
    More,
}

/// What a tap lands on, with `shows` dinosaurs and `pages` of text.
pub fn hit(x: f32, y: f32, shows: usize, pages: usize) -> Option<Tap> {
    let inside = |r: [f32; 4]| x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3];
    [
        (BACK, Tap::Back, true),
        (START, Tap::Start, true),
        (PREV, Tap::Prev, shows > 1),
        (NEXT, Tap::Next, shows > 1),
        (MORE, Tap::More, pages > 1),
    ]
    .into_iter()
    .find(|&(r, _, live)| live && inside(r))
    .map(|(_, t, _)| t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use c2_core::dhc::briefing::{Gun, Tranq};

    fn briefing(guns: usize, rules: usize) -> Briefing {
        Briefing {
            title: "A".into(),
            kind: None,
            hard: false,
            shows: Vec::new(),
            guns: (0..guns)
                .map(|i| Gun {
                    item: i,
                    name: "A gun with a very long name indeed".into(),
                    rounds: Some(120),
                    tranq: Tranq::On,
                })
                .collect(),
            starts: Vec::new(),
            exits: Vec::new(),
            rules: (0..rules)
                .map(|_| "A rule that is longer than one line of the screen".into())
                .collect(),
        }
    }

    #[test]
    fn every_line_fits_and_a_guns_figures_are_never_cut() {
        let b = briefing(2, 2);
        let l = lines(&b);
        assert!(l.iter().all(|(_, s)| s.chars().count() <= CHARS));
        assert!(l[0].1.ends_with("120 rounds, Tranq on"), "{}", l[0].1);
        assert_eq!(l[0].1.chars().count(), CHARS);
        assert!(l[2].1.starts_with("- ") && l[3].1.starts_with("  "));
        assert_eq!((l[2].0, l[4].0), (Tone::Strong, Tone::Plain));
    }

    #[test]
    fn long_text_turns_pages_above_the_more_button() {
        assert_eq!(pages(LINES), (LINES, 1));
        assert_eq!(pages(LINES + 1), (LINES_PAGED, 2));
        let end = |n: usize| LINE_TOP + n as f32 * LINE_PITCH;
        assert!(end(LINES_PAGED) <= MORE[1]);
        assert!(end(LINES) <= MESSAGE_Y);
        const { assert!(MORE[1] + MORE[3] <= MESSAGE_Y) };
    }

    #[test]
    fn taps_hit_only_what_is_drawn() {
        assert_eq!(hit(10.0, 210.0, 1, 1), Some(Tap::Back));
        assert_eq!(hit(300.0, 210.0, 1, 1), Some(Tap::Start));
        assert_eq!(hit(120.0, 210.0, 1, 1), None);
        assert_eq!(hit(120.0, 210.0, 2, 1), Some(Tap::Prev));
        assert_eq!(hit(160.0, 210.0, 2, 1), Some(Tap::Next));
        assert_eq!(hit(160.0, 160.0, 2, 1), None);
        assert_eq!(hit(160.0, 160.0, 2, 2), Some(Tap::More));
    }

    #[test]
    fn gun_pictures_stay_in_their_column_apart_from_each_other() {
        for n in 1..=GUN_PICTURES {
            let all: Vec<_> = (0..n).map(|i| gun_pic(i, n)).collect();
            for (i, &(r, named)) in all.iter().enumerate() {
                let foot = r[1] + r[3] + if named { 12.0 } else { 0.0 };
                assert!(r[0] >= GUN_PICS[0] && r[0] + r[2] <= GUN_PICS[0] + GUN_PICS[2]);
                assert!(foot <= GUN_PICS[1] + GUN_PICS[3], "{n} guns, {i}");
                for (o, _) in &all[..i] {
                    assert!(o[0] + o[2] <= r[0] || o[1] + o[3] <= r[1]);
                }
            }
        }
    }

    #[test]
    fn points_lie_on_the_map() {
        assert_eq!(on_map([0.0, 0.0]), (MAP[0], MAP[1]));
        assert_eq!(on_map([1024.0, 512.0]), (MAP[0] + MAP[2], MAP[1] + 62.0));
        assert_eq!(exit_radius(1.0), 3.0);
        assert_eq!(exit_radius(1024.0 / 124.0 * 10.0), 10.0);
    }
}
