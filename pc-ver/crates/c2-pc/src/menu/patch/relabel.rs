//! Letters the main board's buttons in place: MORE, its siblings and
//! INCOMPATIBLE.

use super::erase::erase;
use super::lettering::{fit_size, font, lettering, lettering_with, metrics, stamp, Metrics};
use super::plan::plan;
use super::*;

/// The main board when MORE replaces OPTIONS: OPTIONS lettered MORE, and
/// HUNT, TROPHY, the fourth button (CREDITS, or INCOMPATIBLE where the
/// Dinopedia cannot run) and QUIT lettered in the same face, so the five
/// align. `None` (the art untouched) unless all five letter.
pub(super) fn lettered_main(art: &Art, hit: &[u8], incompatible: bool) -> Option<Art> {
    let fourth = if incompatible {
        incompatible_text()
    } else {
        w::credits()
    };
    let labels = [
        (REGION, w::more()),
        (1, w::hunt()),
        (3, w::trophy()),
        (INCOMPATIBLE_REGION, fourth),
        (5, w::quit()),
    ];
    // One face for all five: OPTIONS' size and offset (its own ink is the
    // vanilla cap height; QUIT's tail would otherwise enlarge its label),
    // condensed to the smallest size that fits every label, so the longest
    // wording (INCOMPATIBLE) sets the size for all of them.
    let font = font()?;
    let mut m = metrics(&font, &plan(&art.idle, &art.hover, hit, REGION)?)?;
    for (region, text) in labels {
        let p = plan(&art.idle, &art.hover, hit, region)?;
        m.size = m.size.min(fit_size(&font, &p, text, m.size));
    }
    let mut main = art.clone();
    for (region, text) in labels {
        stamp_wording_with(&mut main, hit, region, text, Some(m))?;
    }
    Some(main)
}

/// Replaces the OPTIONS wording on all three pictures with MORE. `None`
/// (the art untouched) when the button cannot be read with confidence.
pub(super) fn replace_options(art: &mut Art, hit: &[u8]) -> Option<()> {
    stamp_wording(art, hit, REGION, w::more())
}

/// Replaces region `region`'s wording on all three pictures with `text`.
/// `None` (the art untouched) when the button cannot be read with confidence
/// or the wording does not fit its plate.
pub(super) fn stamp_wording(art: &mut Art, hit: &[u8], region: u8, text: &str) -> Option<()> {
    stamp_wording_with(art, hit, region, text, None)
}

/// [`stamp_wording`] at the given metrics (`None`: the plate's own).
fn stamp_wording_with(
    art: &mut Art,
    hit: &[u8],
    region: u8,
    text: &str,
    m: Option<Metrics>,
) -> Option<()> {
    let full = W * H * 4;
    if art.idle.len() != full || art.hover.len() != full || art.stats.len() != full {
        return None;
    }
    let plan = plan(&art.idle, &art.hover, hit, region)?;
    let font = font()?;
    let cov = match m {
        Some(m) => lettering_with(&font, &plan, text, m)?,
        None => lettering(&font, &plan, text)?,
    };
    let (mut idle, mut hover, mut stats) = (art.idle.clone(), art.hover.clone(), art.stats.clone());
    for img in [&mut idle, &mut hover, &mut stats] {
        erase(img, plan.erase, plan.strip);
    }
    stamp(&mut idle, &cov, plan.idle_fg, false);
    stamp(&mut stats, &cov, plan.idle_fg, false);
    stamp(&mut hover, &cov, plan.hover_fg, true);
    (art.idle, art.hover, art.stats) = (idle, hover, stats);
    Some(())
}
