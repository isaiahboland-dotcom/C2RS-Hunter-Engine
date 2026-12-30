//! The classic main board's button lettering, changed in memory. When MORE
//! is offered, OPTIONS becomes MORE on the main board and the other four
//! buttons are lettered in the same face (HUNT, TROPHY, CREDITS, QUIT), and
//! the MORE page is the same board with its five buttons relettered
//! (OPTIONS, SURVIVAL, HARDCORE HUNT or MULTIPLAYER, MISSIONS, GO BACK;
//! [`PAGE_TEXT`]).
//!
//! The board is baked art (`MENUM`, `MENUM_ON`, `MENUS`, 800x600) with a hit
//! map (`MAIN_MAP.RAW`, regions 1 to 5 = hunt, options, trophy, credits,
//! quit), so the lettering cannot be changed by drawing a label. The wording is erased by vertical
//! margin-strip mirror-tiling (a clean strip beside the text is mirrored
//! across it, so bevels, shading and grain continue; no blur, which would
//! smear the bright letters into a cloud) and "MORE" is stamped in the
//! button's own idle and hover colours with a vendored display face (Cinzel,
//! SIL OFL 1.1: `assets/fonts/Cinzel-OFL.txt`). Nothing is written to the
//! game folder. When the art does not look like a button this can read (see
//! [`plan::plan`]), the art stays and a drawn badge stands in ([`Prepared::Badge`],
//! [`Page::badges`]). The page's wording is returned as transparent sprites
//! over the erased art, so a slot the pack does not offer simply stays blank.

use super::wording as w;
use super::*;

mod erase;
mod lettering;
mod overlay;
mod page;
mod plan;
mod regions;
mod relabel;
#[cfg(test)]
mod tests;

pub(super) use overlay::{blur_rect, column_slots, overlay_art, STATS_REGION, WORDING_BLUR};
use page::build_page;
use regions::button_box;
use relabel::{lettered_main, replace_options, stamp_wording};

pub(super) const W: usize = 800;
pub(super) const H: usize = 600;
/// The hit map's options region.
const REGION: u8 = 2;

/// The three 800x600 RGBA8 pictures of the board that show the button.
#[derive(Clone)]
pub(super) struct Art {
    pub idle: Vec<u8>,
    pub hover: Vec<u8>,
    pub stats: Vec<u8>,
}

/// The MORE page's wording and the main board region each goes on. Region 3
/// has two: Hardcore Hunt and Multiplayer share its slot
/// (`Offer::more_slots`).
pub(super) fn page_text() -> [(u8, &'static str); 6] {
    [
        (1, w::options()),
        (2, w::survival()),
        (3, w::hardcore_hunt()),
        (3, w::multiplayer()),
        (4, w::missions()),
        (5, w::go_back()),
    ]
}

/// The main board's region 4 wording where the Fallen Kings Dinopedia art
/// stands: the Android build cannot run the Dinopedia, so its button says so.
pub(super) const INCOMPATIBLE_REGION: u8 = 4;
pub(super) fn incompatible_text() -> &'static str {
    w::incompatible()
}

/// Everything [`prepare`] makes from the board's art.
pub(super) struct Patch {
    /// The main board: OPTIONS lettered MORE.
    pub main: Prepared,
    pub page: Page,
    /// The main board without MORE, for a board whose OPTIONS stays: the
    /// art with [`incompatible_text()`] on region 4 when that was asked for.
    pub plain: Option<Art>,
}

/// One MORE page button's lettering: RGBA sprites (straight alpha) the size
/// of the region's box, in the idle and the hover colour.
pub(super) struct PageLabel {
    pub region: u8,
    pub text: &'static str,
    pub rect: Rect,
    pub idle: Vec<u8>,
    pub hover: Vec<u8>,
}

/// The MORE page: the board with every button's wording erased, and the
/// wording of each as a sprite. A button whose art cannot be read keeps its
/// wording and is listed in `badges` (region and box) to be covered by a
/// drawn badge.
pub(super) struct Page {
    pub idle: Vec<u8>,
    pub hover: Vec<u8>,
    pub labels: Vec<PageLabel>,
    pub badges: Vec<(u8, Rect)>,
}

/// What loading the board's art for the MORE button came to.
pub(super) enum Prepared {
    /// The art, with MORE where OPTIONS was.
    Patched(Art),
    /// The art could not be read as a lettered button: it stays as it is
    /// and a drawn MORE badge covers the button's rectangle.
    Badge(Rect),
}

/// The PC board for a phone overlay: its idle picture (the PC's background,
/// logo and top bar) with its button wording blurred out, and the box of the
/// left column, where the phone's touch buttons are laid over the blur. The
/// top bar's STATISTICS keeps its wording and is the PC's own button (`stats`).
pub(super) struct OverlayArt {
    pub rgba: Vec<u8>,
    pub column: Rect,
    pub stats: Option<Rect>,
}

/// Reads the board's art from `dir` and makes the MORE button and page;
/// `None` when the board is missing or not the 800x600 one (left untouched).
/// `incompatible` also letters region 4 [`incompatible_text()`] (see
/// [`Patch::plain`]).
pub(super) fn prepare(dir: &Path, incompatible: bool) -> Option<Patch> {
    let rgba = |name: &str| {
        let t = board::read_tga(dir, name).filter(|t| t.width == W && t.height == H)?;
        Some(c2_core::color::image_to_rgba8(&t.pixels, false))
    };
    let hit = std::fs::read(find_file(dir, "MAIN_MAP.RAW")?)
        .ok()
        .filter(|h| h.len() == W / 2 * (H / 2))?;
    let art = Art {
        idle: rgba("MENUM.TGA")?,
        hover: rgba("MENUM_ON.TGA")?,
        stats: rgba("MENUS.TGA")?,
    };
    let page = build_page(&art.idle, &art.hover, &hit)?;
    let mut plain = None;
    if incompatible {
        let mut relabelled = art.clone();
        if stamp_wording(
            &mut relabelled,
            &hit,
            INCOMPATIBLE_REGION,
            incompatible_text(),
        )
        .is_some()
        {
            plain = Some(relabelled);
        }
    }
    let main = match lettered_main(&art, &hit, incompatible).or_else(|| {
        // Only MORE: the fallback when a sibling button will not letter.
        let mut only_more = plain.clone().unwrap_or_else(|| art.clone());
        replace_options(&mut only_more, &hit).map(|()| only_more)
    }) {
        Some(main) => Prepared::Patched(main),
        None => Prepared::Badge(button_box(&hit, REGION)?.0.rect()),
    };
    Some(Patch { main, page, plain })
}
