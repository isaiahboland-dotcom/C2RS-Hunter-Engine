//! Writing a pack out as a folder the engine can run from.

use std::path::{Path, PathBuf};

use super::{Pack, PACK_MARKER, REPORT_FILE};
use crate::{io, ModError};

/// Links (or copies) a file into the pack.
fn place(src: &Path, dst: &Path) -> Result<(), ModError> {
    #[cfg(unix)]
    if std::os::unix::fs::symlink(src, dst).is_ok() {
        return Ok(());
    }
    if std::fs::hard_link(src, dst).is_ok() {
        return Ok(());
    }
    std::fs::copy(src, dst).map(|_| ()).map_err(io(dst))
}

/// Default cap on the uncompressed bytes a pack may read from archives (and
/// generate): 8 GiB, the same cap the launcher puts on unpacking add-ons.
/// A small zip can expand to far more than it weighs; each entry is capped
/// on its own (`c2_vfs` zip layer), this caps their sum. Change it per call
/// with [`materialize_with_budget`].
pub const DEFAULT_PACK_BUDGET: u64 = 8 * 1024 * 1024 * 1024;

/// Running total of bytes read for one pass over a pack's files that have no
/// path on disk (archive entries, generated files).
struct Spent {
    limit: u64,
    used: u64,
}

impl Spent {
    fn new(limit: u64) -> Self {
        Self { limit, used: 0 }
    }

    /// Reads `path`, failing as soon as the total passes the limit.
    fn read(&mut self, pack: &Pack, path: &str) -> Result<Vec<u8>, ModError> {
        let data = pack.vfs.read(path)?;
        self.used = self.used.saturating_add(data.len() as u64);
        if self.used > self.limit {
            return Err(ModError::PackTooLarge { limit: self.limit });
        }
        Ok(data)
    }
}

/// Records the inputs a written pack was built from (see [`pack_key`]).
pub const KEY_FILE: &str = ".c2rs-pack-key";

/// What a pack is built from: every file's path with its size and time
/// (generated files: their bytes), and the merge report (which holds the
/// balance and the add-on decisions). A folder whose key matches is current.
fn pack_key(pack: &Pack, budget: u64) -> Result<String, ModError> {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    let mut spent = Spent::new(budget);
    for (path, _) in pack.vfs.files() {
        h.update(path.as_bytes());
        h.update([0]);
        match pack.vfs.disk_path(path) {
            Some(src) => {
                let m = std::fs::metadata(&src).map_err(io(&src))?;
                h.update(m.len().to_le_bytes());
                let t = m
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_nanos());
                h.update(t.to_le_bytes());
            }
            None => h.update(Sha256::digest(spent.read(pack, path)?)),
        }
    }
    h.update(pack.report().as_bytes());
    Ok(crate::recipe::hex_lower(&h.finalize()))
}

/// Where a pack is written before it replaces `out`: beside it.
pub(crate) fn staging_dir(out: &Path) -> PathBuf {
    let mut s = out.as_os_str().to_owned();
    s.push(".partial");
    PathBuf::from(s)
}

/// Writes the pack to `out`: every visible file linked (or copied) from its
/// layer, generated files written, plus the merge report. `out` must be
/// empty, missing, or an earlier pack (which is replaced).
///
/// An earlier pack built from the same inputs is kept as it is (copying a
/// large game again on every launch is slow, on a phone very slow). The pack
/// is written beside `out` and swapped in only when complete, so an
/// interrupted copy never leaves a folder that a later run refuses.
pub fn materialize(pack: &Pack, out: &Path) -> Result<(), ModError> {
    materialize_with_budget(pack, out, DEFAULT_PACK_BUDGET)
}

/// [`materialize`] with a cap on the total uncompressed bytes read from
/// archives (and generated), instead of [`DEFAULT_PACK_BUDGET`]. Over it,
/// this fails before anything is written and an earlier pack at `out` stays.
pub fn materialize_with_budget(pack: &Pack, out: &Path, budget: u64) -> Result<(), ModError> {
    // Check every backend's original path before touching an existing pack.
    for (_, file) in pack.vfs.files() {
        if !c2_vfs::is_safe_relative_path(&file.path) {
            return Err(ModError::Vfs(c2_vfs::VfsError::InvalidPack {
                path: file.path.clone(),
                reason: "unsafe output path".into(),
            }));
        }
    }
    let key = pack_key(pack, budget)?;
    let current = out.join(PACK_MARKER).is_file()
        && std::fs::read_to_string(out.join(KEY_FILE)).is_ok_and(|k| k.trim() == key);
    if current {
        return Ok(());
    }
    if out.exists() {
        let empty = std::fs::read_dir(out).map_err(io(out))?.next().is_none();
        if !empty && !out.join(PACK_MARKER).exists() {
            return Err(ModError::NotAPack(out.to_path_buf()));
        }
    }
    let stage = staging_dir(out);
    if stage.exists() {
        std::fs::remove_dir_all(&stage).map_err(io(&stage))?;
    }
    std::fs::create_dir_all(&stage).map_err(io(&stage))?;
    let mut spent = Spent::new(budget);
    for (_, r) in pack.vfs.files() {
        let dst = stage.join(&r.path);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent).map_err(io(parent))?;
        }
        match pack.vfs.disk_path(&r.path) {
            Some(src) => {
                let src = std::fs::canonicalize(&src).map_err(io(&src))?;
                place(&src, &dst)?;
            }
            None => match spent.read(pack, &r.path) {
                Ok(data) => std::fs::write(&dst, data).map_err(io(&dst))?,
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&stage);
                    return Err(e);
                }
            },
        }
    }
    std::fs::write(stage.join(REPORT_FILE), pack.report()).map_err(io(&stage))?;
    std::fs::write(stage.join(KEY_FILE), &key).map_err(io(&stage))?;
    std::fs::write(stage.join(PACK_MARKER), "built by c2rs\n").map_err(io(&stage))?;
    if out.exists() {
        std::fs::remove_dir_all(out).map_err(io(out))?;
    }
    std::fs::rename(&stage, out).map_err(io(out))?;
    Ok(())
}
