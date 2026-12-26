//! Heap counting, and the peak the 3DS's loading of a pack takes.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::Result;
use c2_core::area::TimeOfDay;
use c2_core::dino::DinoInfo;
use c2_vfs::{MemBackend, Vfs};

/// Counts heap use, so the cooker can measure what loading a pack takes.
pub(crate) struct Counting;

static IN_USE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn note(grow: usize, shrink: usize) {
    let now = IN_USE.fetch_add(grow, Ordering::Relaxed) + grow;
    PEAK.fetch_max(now, Ordering::Relaxed);
    IN_USE.fetch_sub(shrink, Ordering::Relaxed);
}

// A GlobalAlloc must be unsafe; it only forwards to the system allocator.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            note(l.size(), 0);
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) };
        note(0, l.size());
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, new) };
        if !q.is_null() {
            // Old and new blocks briefly coexist.
            note(new, l.size());
        }
        q
    }
}

/// Peak heap bytes for loading the pack the way `c2-3ds` does
/// (`Game::load` in `c2-3ds/src/hunt.rs`; keep the two in step), with the
/// models in `models` (by `model_key`) and weapons in `weapons`. Measured
/// here on the PC, where pointers are wider, so it errs on the high side.
pub(crate) fn load_peak(
    entries: &[(String, Vec<u8>)],
    area: &str,
    dialect: bool,
    models: &[String],
    weapons: &[usize],
) -> Result<usize> {
    let mut mem = MemBackend::new();
    for (name, data) in entries {
        mem.insert(name, data.clone());
    }
    let mut vfs = Vfs::new();
    vfs.push("pack", Box::new(mem));
    let base = IN_USE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let area_data = c2_core::load::area_with(&vfs, area, TimeOfDay::Day, true)?;
    let res = if dialect {
        let raw = c2_formats::res_txt::ResTxt::parse(&String::from_utf8_lossy(
            &vfs.read("HUNTDAT/_RES.TXT")?,
        ))?;
        let h = c2_formats::mee::Hunt {
            area: c2_formats::mee::area_of(area),
            time: 1,
            picked: c2_formats::bits::Bits::ALL,
        };
        c2_core::mee::read(&raw, &h).res
    } else {
        c2_core::load::res(&vfs)?
    };
    let keys: Vec<String> = res
        .characters
        .iter()
        .map(|d| c2_formats::cooked::model_key(&DinoInfo::from_def(d).file))
        .collect();
    let s = c2_core::load::species_with(&vfs, &res, &|i| {
        keys.get(i).is_some_and(|k| models.contains(k))
    });
    let w = c2_core::load::weapons_with(&vfs, &res, &|i| weapons.contains(&i));
    let loaded = (area_data, res, s, w);
    let peak = PEAK.load(Ordering::Relaxed).saturating_sub(base);
    drop(loaded);
    Ok(peak)
}
