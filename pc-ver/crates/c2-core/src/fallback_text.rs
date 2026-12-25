//! The description lines the menus show for a huntable whose text file is
//! missing or blank (`c2_formats::menu_txt::MenuItem::fallback_lines`), in
//! the active language. Shared by the PC and 3DS menus.

use alloc::string::String;
use alloc::vec::Vec;

use c2_formats::menu_txt::{FallbackLine, MenuItem};

use crate::text::{trf, Key};

/// The description of `item` as its menu shows it. `us` = feet and pounds.
pub fn lines(item: &MenuItem, us: bool) -> Vec<String> {
    item.fallback_lines(us)
        .iter()
        .map(|line| match line {
            FallbackLine::Name(name) => trf(Key::MainMenuFallbackName, &[name]),
            FallbackLine::LengthFt(ft) => {
                trf(Key::MainMenuFallbackLengthFt, &[&format_args!("{ft:.0}")])
            }
            FallbackLine::LengthM(m) => {
                trf(Key::MainMenuFallbackLengthM, &[&format_args!("{m:.1}")])
            }
            FallbackLine::WeightLbs(lbs) => {
                trf(Key::MainMenuFallbackWeightLbs, &[&format_args!("{lbs:.0}")])
            }
            FallbackLine::WeightT(t) => {
                trf(Key::MainMenuFallbackWeightT, &[&format_args!("{t:.1}")])
            }
        })
        .collect()
}
