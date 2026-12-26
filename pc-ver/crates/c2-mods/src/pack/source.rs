//! What gets layered: a mod's loaded source and the base game's files.

use std::path::{Path, PathBuf};

use c2_formats::res_txt::Block;
use c2_vfs::{key, Backend, DirBackend, Vfs, VfsError};

use super::paths::{find_path, find_root, is_zip, mod_root, open_root_noted};
use crate::detect::{detect, is_data, RES_TXT};
use crate::manifest::{slug, Manifest};
use crate::res_merge::{block_id, Change};
use crate::ModError;

/// Only some files of a layer.
pub(super) struct Subset {
    pub(super) dir: Box<dyn Backend>,
    pub(super) keep: Vec<String>,
    /// `(path in the game, its own path)`: files served under another name
    /// ([`ModSource::moved`]).
    pub(super) moved: Vec<(String, String)>,
}

impl Subset {
    fn own<'a>(&'a self, path: &'a str) -> &'a str {
        let k = key(path);
        self.moved
            .iter()
            .find(|(to, _)| key(to) == k)
            .map_or(path, |(_, from)| from.as_str())
    }
}

impl Backend for Subset {
    fn files(&self) -> Vec<String> {
        self.keep.clone()
    }
    fn read(&self, path: &str) -> Result<Vec<u8>, VfsError> {
        self.dir.read(self.own(path))
    }
    fn disk_path(&self, path: &str) -> Option<PathBuf> {
        self.dir.disk_path(self.own(path))
    }
}

/// A mod ready to layer.
#[derive(Default)]
pub struct ModSource {
    /// Recipe source and stable collection child identity (not load order).
    pub variant_origin: Option<(String, Option<String>)>,
    pub manifest: Manifest,
    pub root: PathBuf,
    /// Data files it adds or replaces (its spelling, relative to `root`).
    pub files: Vec<String>,
    pub res_changes: Vec<Change>,
    /// Files identical to vanilla that were skipped.
    pub identical: usize,
    /// The manifest was inferred (no `mod.toml`).
    pub inferred: bool,
    /// A loose add-on (`crate::loose`): its files' game paths -> disk
    /// (`files` holds the game paths then).
    pub map: Vec<(String, PathBuf)>,
    /// A loose add-on's hunter model, merged at build time.
    pub hunter: Option<PathBuf>,
    /// How a loose add-on was read, for the report.
    pub notes: Vec<String>,
    /// Loose add-on entries that get a menu slot of their own.
    pub slots: Vec<crate::loose::SlotAdd>,
    /// A loose add-on's text files its entries came from.
    pub texts: Vec<PathBuf>,
    /// Characters renamed to stay distinct when added: `(new id, source
    /// name)`, so the source's own name stays recoverable.
    pub renamed: Vec<(String, String)>,
    /// Its weapon additions with their index in its own `_RES.TXT` (C2,
    /// `crate::weapon_merge::bound`); empty when that is not known.
    pub weapon_own: Vec<(Block, usize)>,
    /// Files it provides under another path than its own (C2: menu files
    /// renumbered to where its weapon went): `(path in the game, its own
    /// path)`. `files` holds the game path.
    pub moved: Vec<(String, String)>,
}

impl ModSource {
    /// Read as a loose add-on (not from a `HUNTDAT` layout).
    pub fn is_loose(&self) -> bool {
        !self.map.is_empty() || self.hunter.is_some() || !self.texts.is_empty()
    }

    /// The files on disk a loose add-on was built from.
    pub fn loose_inputs(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = self.map.iter().map(|(_, p)| p.clone()).collect();
        v.extend(self.hunter.iter().cloned());
        v.extend(self.texts.iter().cloned());
        v.sort();
        v.dedup();
        v
    }
}

/// Reads a loose add-on (`crate::loose`) as a mod, from the files `keep`
/// allows.
pub(crate) fn load_loose(
    vanilla: &Vfs,
    dir: &Path,
    keep: &dyn Fn(&Path) -> bool,
) -> Result<ModSource, ModError> {
    let l = crate::loose::read_only(dir, vanilla, keep)?;
    let name = dir
        .file_name()
        .map_or_else(|| "mod".into(), |n| n.to_string_lossy().into_owned());
    let mut manifest = Manifest::default();
    manifest.info.id = slug(&name);
    manifest.info.name = name;
    for (p, _) in &l.files {
        if vanilla.resolve(&key(p)).is_some() {
            manifest.files.replaces.push(p.clone());
        } else {
            manifest.files.adds.push(p.clone());
        }
    }
    for c in &l.res_changes {
        let (section, b, added) = match c {
            Change::Add { section, block } => (section, block, true),
            Change::Modify { section, block, .. } => (section, block, false),
            Change::Entry { .. } => continue,
        };
        let id = block_id(b).unwrap_or_else(|| "?".into());
        let r = &mut manifest.res;
        match (section.as_str(), added) {
            ("characters", true) => r.adds_dinos.push(id),
            ("characters", false) => r.modifies_dinos.push(id),
            ("weapons", true) => r.adds_weapons.push(id),
            _ => r.modifies_weapons.push(id),
        }
    }
    Ok(ModSource {
        variant_origin: None,
        manifest,
        root: dir.to_path_buf(),
        files: l.files.iter().map(|(p, _)| p.clone()).collect(),
        res_changes: l.res_changes,
        identical: 0,
        inferred: true,
        map: l.files,
        hunter: l.hunter,
        notes: l.notes,
        slots: l.slots,
        texts: l.texts,
        renamed: Vec::new(),
        weapon_own: Vec::new(),
        moved: Vec::new(),
    })
}

/// The base game data: the game folder, then any overlays over it (a
/// release shipped as changed files only, such as the Modder's Edition,
/// copied over the original game). A later layer's file wins, `_RES.TXT`
/// included.
pub fn vanilla_files(bases: &[PathBuf]) -> Result<Vfs, ModError> {
    let mut v = Vfs::new();
    for (i, base) in bases.iter().enumerate() {
        let root = find_root(base).ok_or_else(|| ModError::NoHuntdat(base.to_path_buf()))?;
        // Only the game data: not the executables, DLLs or wrapper files next to it.
        let dir: Box<dyn Backend> = Box::new(DirBackend::new(root)?);
        let keep = dir
            .files()
            .into_iter()
            .filter(|f| is_data(&key(f)))
            .collect();
        let name = if i == 0 {
            "vanilla".to_string()
        } else {
            format!("base overlay {}", base.display())
        };
        v.push(
            name,
            Box::new(Subset {
                dir,
                keep,
                moved: Vec::new(),
            }),
        );
    }
    Ok(v)
}

/// Base files with the engine's compatibility rules applied. Hash checks
/// use [`vanilla_files`] so generated rules do not change game identity.
pub fn vanilla(bases: &[PathBuf]) -> Result<Vfs, ModError> {
    let mut v = vanilla_files(bases)?;
    // Carnivores: Ice Age plays as a dialect game (its rules rewritten).
    if let Some(l) = crate::ice_age::layer(&v)? {
        v.push(crate::ice_age::LAYER, Box::new(l));
    }
    if let Some(l) = crate::triassic::layer(&v)? {
        v.push("Triassic compatibility rules", Box::new(l));
    }
    // A game for an older Modder's Edition: its animals and spawn groups
    // in today's keys, before the default tables below are fitted to them.
    if let Some(l) = crate::legacy::layer(&v)? {
        v.push(crate::legacy::LAYER, Box::new(l));
    }
    // A dialect game without spawn tables (an engine placing by its own
    // rules): the Modder's Edition's default ones, so its animals come.
    if let Some(l) = crate::standalone::spawn_layer(&v)? {
        v.push(crate::standalone::SPAWN_LAYER, Box::new(l));
    }
    Ok(v)
}

/// Whether the add-on folder `dir` (game data under `root`) has no
/// `_RES.TXT` or `mod.toml` of its own but a text file with an entry.
fn pasted_entries(dir: &Path, root: &Path) -> bool {
    if is_zip(root) || find_path(root, "HUNTDAT/_RES.TXT").is_some() {
        return false;
    }
    let texts = |d: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(d)
            .map(|rd| rd.flatten().map(|e| e.path()).collect())
            .unwrap_or_default()
    };
    let mut files = texts(dir);
    if root != dir {
        files.extend(texts(root));
    }
    let name = |p: &Path, n: &str| {
        p.file_name()
            .is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(n))
    };
    !files.iter().any(|p| name(p, "mod.toml"))
        && files.iter().any(|p| {
            p.is_file()
                && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt"))
                && !crate::loose::is_note(p)
        })
}

/// Reads a mod folder or `.zip`: its `mod.toml` if any (an empty `[files]`
/// is filled in by detection), and its `_RES.TXT` changes.
pub fn load_mod(vanilla: &Vfs, dir: &Path) -> Result<ModSource, ModError> {
    let Some(root) = mod_root(dir) else {
        if crate::loose::is_loose(dir) {
            return load_loose(vanilla, dir, &|_| true);
        }
        return Err(ModError::NoHuntdat(dir.to_path_buf()));
    };
    // Files laid out under `HUNTDAT` with the entry to paste in a readme
    // beside them: without rules of its own, only the readme says what the
    // models are, so it is read as a loose add-on.
    if pasted_entries(dir, &root) {
        return load_loose(vanilla, dir, &|_| true);
    }
    let (backend, link_notes) = open_root_noted(&root)?;
    let name = if is_zip(dir) {
        dir.file_stem()
    } else {
        dir.file_name()
    }
    .map_or_else(|| "mod".into(), |n| n.to_string_lossy().into_owned());
    let d = detect(vanilla, backend.as_ref(), &name)?;
    // mod.toml beside HUNTDAT inside a zip, or in the given folder.
    let toml_text = if is_zip(&root) {
        backend
            .files()
            .into_iter()
            .find(|f| key(f) == "mod.toml")
            .map(|f| {
                let data = backend.read(&f)?;
                Ok::<_, ModError>((root.join(&f), String::from_utf8_lossy(&data).into_owned()))
            })
            .transpose()?
    } else {
        ["mod.toml", "MOD.TOML"]
            .iter()
            .map(|n| dir.join(n))
            .find(|p| p.is_file())
            .map(|p| {
                std::fs::read_to_string(&p)
                    .map(|t| (p.clone(), t))
                    .map_err(|source| ModError::Io { path: p, source })
            })
            .transpose()?
    };
    let (mut manifest, inferred) = match toml_text {
        Some((p, text)) => {
            let m = Manifest::parse(&text).map_err(|e| ModError::Manifest {
                path: p,
                message: e.to_string(),
            })?;
            (m, false)
        }
        None => (d.manifest.clone(), true),
    };
    if manifest.info.id.is_empty() {
        manifest.info.id = slug(&name);
    }
    if manifest.files.is_empty() {
        manifest.files = d.manifest.files.clone();
    }
    // Resolve the manifest's paths to the mod's own spelling.
    let all = backend.files();
    let mut files = Vec::new();
    for f in manifest.files.adds.iter().chain(&manifest.files.replaces) {
        let k = key(f);
        match all.iter().find(|a| key(a) == k) {
            Some(a) if is_data(&k) && k != RES_TXT => files.push(a.clone()),
            Some(_) => {}
            None => return Err(ModError::MissingFile(root.join(f))),
        }
    }
    Ok(ModSource {
        manifest,
        root,
        files,
        res_changes: d.res_changes,
        identical: d.identical,
        inferred,
        notes: link_notes,
        ..Default::default()
    })
}
