//! The app's folder on the SD card.

/// The app's folder on the SD card: where it was started from
/// (`sdmc:/3ds/<name>/<name>.3dsx`; one put straight in `sdmc:/3ds/` uses
/// `sdmc:/3ds/<name>/` if there is one), or for an installed `.cia` the
/// name the launcher put in it, so installs under different names keep
/// their packs, saves and settings apart; `sdmc:/3ds/c2rs` otherwise.
pub fn dir() -> &'static str {
    static D: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    D.get_or_init(|| {
        std::env::args()
            .next()
            .and_then(|a| from_path(&a))
            .or_else(cia_dir)
            .unwrap_or_else(|| "sdmc:/3ds/c2rs".into())
    })
}

/// The folder for a start path (`sdmc:/3ds/x/x.3dsx`, `/3ds/x/x.3dsx`,
/// `sdmc:/3ds/x.3dsx` with a `sdmc:/3ds/x/` beside it).
fn from_path(start: &str) -> Option<String> {
    let p = start.replace('\\', "/");
    let p = match p.strip_prefix("sdmc:") {
        Some(rest) => rest.to_string(),
        None => p,
    };
    let (d, file) = p.rsplit_once('/')?;
    let d = format!("sdmc:{d}");
    if d.len() > "sdmc:/3ds/".len() && d.starts_with("sdmc:/3ds/") {
        return Some(d);
    }
    // Straight in /3ds/: its own folder, if there.
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    let own = format!("sdmc:/3ds/{stem}");
    (d == "sdmc:/3ds" && !stem.is_empty() && std::path::Path::new(&own).is_dir()).then_some(own)
}

/// How [`dir`] decided, for the "no pack" screen.
pub(crate) static DIR_NOTE: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// An installed `.cia` has no path to go by: the launcher writes the
/// install name to `name.txt` in its RomFS (a `.3dsx` has none).
fn cia_dir() -> Option<String> {
    let dev = c"romfs";
    let rc = unsafe { ctru_sys::romfsMountSelf(dev.as_ptr()) };
    if rc < 0 {
        let _ = DIR_NOTE.set(format!("no RomFS (0x{rc:08X})"));
        return None;
    }
    let name = std::fs::read_to_string("romfs:/name.txt");
    let _ = unsafe { ctru_sys::romfsUnmount(dev.as_ptr()) };
    let name = match name {
        Ok(n) => n.trim().to_string(),
        Err(e) => {
            let _ = DIR_NOTE.set(format!("RomFS name.txt: {e}"));
            return None;
        }
    };
    let _ = DIR_NOTE.set(format!("RomFS name {name:?}"));
    let safe = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    (!name.is_empty() && name.chars().all(safe)).then(|| format!("sdmc:/3ds/{name}"))
}
