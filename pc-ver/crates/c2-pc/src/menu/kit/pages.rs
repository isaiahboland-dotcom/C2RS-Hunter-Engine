//! What the main menu's pages hold: the phone's grid, the touch column over
//! a PC game's picture, the MORE page and the statistics pop-up.

use super::*;

/// The PC board a phone overlay draws over: its picture, and the box of its
/// left button column (where the touch buttons go).
pub(crate) struct Overlay {
    pub(super) picture: Pic,
    pub(super) column: Rect,
    /// The PC's top-bar STATISTICS, which is the PC's own button.
    pub(super) stats: Option<Rect>,
}

impl Overlay {
    /// The overlay over the PC game whose MENU frames are in `dir`.
    pub(crate) fn load(dir: &Path) -> Option<Self> {
        let art = super::super::patch::overlay_art(dir)?;
        Some(Self {
            picture: Pic {
                w: CW as usize,
                h: CH as usize,
                px: art.rgba,
            },
            column: art.column,
            stats: art.stats,
        })
    }
}

/// The phone's main-menu buttons over its own art: (region, rectangle,
/// word). Two columns of rows (Hunt and Survive, Trophy and Statistics,
/// Options and Credits, Profile and Quit), and Multiplayer alone on a fifth.
/// The columns are 234 wide, 16 apart, centred on x 400. Survive's place is
/// empty unless offered, and so is the fifth row.
fn apk_grid(survive: bool, multiplayer: bool) -> Vec<(u8, Rect, &'static str)> {
    const LEFT: f32 = 158.0;
    const RIGHT: f32 = 408.0;
    let at = |x: f32, row: usize| (x, 254.0 + row as f32 * 73.0, 234.0, 58.0);
    [
        (1, at(LEFT, 0), w::hunt()),
        (7, at(RIGHT, 0), w::survive()),
        (3, at(LEFT, 1), w::trophy()),
        (6, at(RIGHT, 1), w::statistics()),
        (2, at(LEFT, 2), w::options()),
        (4, at(RIGHT, 2), w::credits()),
        (10, at(LEFT, 3), w::profile()),
        (5, at(RIGHT, 3), w::quit()),
        // Shorter than the rows above, to stay on the canvas.
        (11, (283.0, 546.0, 234.0, 50.0), w::multiplayer()),
    ]
    .into_iter()
    .filter(|&(id, ..)| (survive || id != 7) && (multiplayer || id != 11))
    .collect()
}

/// The phone's main menu over its own art: the background, the logo and the
/// [`apk_grid`] buttons.
pub(super) fn phone_main_parts(survive: bool, multiplayer: bool) -> Vec<Part<'static>> {
    use Part::*;
    let mut p = vec![
        Back("menu_main_background"),
        Art("menu_main_logo", (130.0, 44.0, 588.0, 156.0)),
        Art("menu_main_pro", (710.0, 168.0, 92.0, 50.0)),
    ];
    p.extend(
        apk_grid(survive, multiplayer)
            .into_iter()
            .map(|(id, rect, word)| Button(id, rect, "button_med_01", word)),
    );
    p
}

/// A PC board's picture with the touch buttons in its left column, cut into
/// one slot per entry of `words` (`None` leaves its slot empty).
fn pc_column_parts<'a>(o: &'a Overlay, words: &[Option<(u8, &'static str)>]) -> Vec<Part<'a>> {
    use Part::*;
    let mut p = vec![Picture(&o.picture)];
    p.extend(o.stats.map(|r| Hit(super::super::patch::STATS_REGION, r)));
    for (slot, word) in super::super::patch::column_slots(o.column, words.len()).zip(words) {
        if let &Some((id, word)) = word {
            p.push(Button(id, slot, "button_med_01", word));
        }
    }
    p
}

/// The main menu: the phone's over its art, or over a PC game's picture
/// its left column (Hunt, Survive when offered, Trophy, Profile, More).
pub(super) fn main_menu_parts(
    survive: bool,
    multiplayer: bool,
    overlay: Option<&Overlay>,
) -> Vec<Part<'_>> {
    match overlay {
        Some(o) => pc_column_parts(
            o,
            &[
                Some((1, w::hunt())),
                survive.then_some((7, w::survive())),
                Some((3, w::trophy())),
                Some((10, w::profile())),
                Some((8, w::more())),
            ],
        ),
        None => phone_main_parts(survive, multiplayer),
    }
}

/// The MORE page over a PC game's picture: Options, Credits, Multiplayer
/// when offered, Quit and Back in its left column. Statistics is the PC's
/// top-bar button, as on the main page.
pub(super) fn more_parts(o: &Overlay, multiplayer: bool) -> Vec<Part<'_>> {
    let words: Vec<_> = [
        (2, w::options()),
        (4, w::credits()),
        (11, w::multiplayer()),
        (5, w::quit()),
        (9, w::back()),
    ]
    .into_iter()
    .filter(|&(id, _)| multiplayer || id != 11)
    .map(Some)
    .collect();
    pc_column_parts(o, &words)
}

/// The statistics pop-up's parts, added over the board it opens from: a dim,
/// the popup's art and headings (the figures are drawn by `main_menu`), and
/// a button to close it. A click anywhere closes it (`update_main`).
pub(super) fn stats_popup_tail() -> Vec<Part<'static>> {
    use Part::*;
    vec![
        Panel(FULL),
        Art("base_popup_background", (150.0, 30.0, 500.0, 540.0)),
        Words(176.0, 52.0, w::statistics(), true),
        Words(176.0, 96.0, w::last_hunt(), true),
        Words(176.0, 236.0, w::overall(), true),
        Words(340.0, 96.0, w::records(), true),
        Button(1, (283.0, 486.0, 234.0, 52.0), "button_med_01", w::back()),
    ]
}

#[cfg(test)]
mod apk_grid_tests {
    use super::*;

    #[test]
    fn apk_grid_is_centred_without_overlaps_inside_the_canvas() {
        let grid = apk_grid(true, true);
        let mut ids: Vec<u8> = grid.iter().map(|b| b.0).collect();
        ids.sort_unstable();
        assert_eq!(ids, [1, 2, 3, 4, 5, 6, 7, 10, 11]);
        for (i, (_, a, _)) in grid.iter().enumerate() {
            assert!(a.0 >= 0.0 && a.0 + a.2 <= CW && a.1 + a.3 <= CH, "{a:?}");
            for (_, b, _) in &grid[i + 1..] {
                let apart =
                    a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1;
                assert!(apart, "{a:?} overlaps {b:?}");
            }
        }
        // The columns and the lone Multiplayer button are centred.
        let left = grid.iter().map(|b| b.1 .0).fold(f32::MAX, f32::min);
        let right = grid.iter().map(|b| b.1 .0 + b.1 .2).fold(0.0, f32::max);
        let alone = grid.iter().find(|b| b.0 == 11).expect("multiplayer").1;
        for mid in [(left + right) / 2.0, alone.0 + alone.2 / 2.0] {
            assert!((mid - CW / 2.0).abs() < 0.5, "{mid}");
        }
        // Without Survive or Multiplayer the rest keep their rectangles.
        let plain = apk_grid(false, false);
        assert_eq!(plain.len(), grid.len() - 2);
        assert!(plain.iter().all(|b| b.0 != 7 && b.0 != 11));
        assert!(plain.iter().all(|b| grid.iter().any(|g| g == b)));
    }
}
