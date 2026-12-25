//! The MORE page: every button erased and its wording made as sprites.

use super::erase::erase;
use super::lettering::{font, lettering, sprite};
use super::plan::plan;
use super::regions::button_box;
use super::*;

/// The MORE page from the main board's idle and hover art: every button
/// (regions 1 to 5) erased and its [`page_text()`] made as sprites. `None`
/// only for art of the wrong size.
pub(super) fn build_page(idle: &[u8], hover: &[u8], hit: &[u8]) -> Option<Page> {
    if idle.len() != W * H * 4 || hover.len() != W * H * 4 {
        return None;
    }
    let font = font()?;
    let mut page = Page {
        idle: idle.to_vec(),
        hover: hover.to_vec(),
        labels: Vec::new(),
        badges: Vec::new(),
    };
    for (region, text) in page_text() {
        // Measured on the original art; the buttons do not overlap.
        let read =
            plan(idle, hover, hit, region).and_then(|p| Some((lettering(&font, &p, text)?, p)));
        let Some((cov, p)) = read else {
            let badged = page.badges.iter().any(|&(r, _)| r == region);
            if let Some((b, _)) = button_box(hit, region).filter(|_| !badged) {
                page.badges.push((region, b.rect()));
            }
            continue;
        };
        erase(&mut page.idle, p.erase, p.strip);
        erase(&mut page.hover, p.erase, p.strip);
        page.labels.push(PageLabel {
            region,
            text,
            rect: cov.bx.rect(),
            idle: sprite(&cov, p.idle_fg, false),
            hover: sprite(&cov, p.hover_fg, true),
        });
    }
    Some(page)
}
