//! A backup clone: an instance copied with every file it plays with, so a
//! change to the original never reaches the clone, nor the other way round.
//!
//! An instance is a recipe, its saves and settings (`config::instance_data_dir`)
//! and folders it only points at: the base game, overlays and mods, wherever
//! the player keeps them. An ordinary Clone points at the same folders; a
//! backup clone gets its own in `clones/` in the data folder, with its own
//! patches and, on a PC, the game program it was made with.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use c2_mods::recipe::{recipe_file_path, Recipe};

use crate::config::{Config, RecipeUse};
use crate::publish::Staged;

/// The folder in `data` that holds every backup clone's own files.
fn clones(data: &Path) -> PathBuf {
    data.join("clones")
}

/// Instance `id`'s own files in the data folder `data`.
pub(crate) fn clone_dir(data: &Path, id: &str) -> PathBuf {
    let instance = c2_core::user_data::instance_dir(data, id);
    clones(data).join(instance.file_name().unwrap_or_default())
}

/// What a backup clone is made from.
pub(crate) struct Request {
    pub data: PathBuf,
    pub from: PathBuf,
    /// The clone's recipe file, which must not exist.
    pub to: PathBuf,
    pub name: String,
    /// The original's folders, with the overlays it plays with.
    pub used: RecipeUse,
    /// The game program (none on a phone, where the app is the game).
    pub engine: Option<PathBuf>,
}

/// A finished backup clone.
pub(crate) struct Made {
    pub used: RecipeUse,
    pub engine: Option<PathBuf>,
    pub name: String,
    pub files: usize,
    /// Original folder -> the clone's own.
    pub moved: BTreeMap<PathBuf, PathBuf>,
}

/// Copies everything, the recipe last: an instance is listed only once it is
/// complete. One that fails leaves nothing behind.
pub(crate) fn make(req: Request, log: impl Fn(String)) -> Result<Made, String> {
    let r = Recipe::load(&req.from).map_err(|e| e.to_string())?;
    let mut clone = crate::recipe_edit::renamed_for(&r, &req.to);
    clone.recipe.name = req.name.trim().to_string();
    let (from_id, id) = (own_id(&r, &req.from), clone.recipe.id.clone());
    let (dir, saves) = (
        clone_dir(&req.data, &id),
        c2_core::user_data::instance_dir(&req.data, &id),
    );
    if !is_free(&req.data, &req.to, &id) {
        return Err(format!("{} exists already", req.to.display()));
    }
    let staged = Staged::new(&dir)?;
    let mut copies = Copies {
        staged: staged.path.clone(),
        dir: dir.clone(),
        moved: BTreeMap::new(),
        files: 0,
        log: &log,
    };
    let filled = copies.all(&req);
    let Copies {
        moved, mut files, ..
    } = copies;
    let engine = match filled {
        Ok(engine) => engine,
        Err(e) => return Err(staged.abort(e)),
    };
    // Nothing is swapped in for a folder that appeared meanwhile.
    staged.publish()?;
    let mut undo = Undo(vec![dir.clone()]);

    let patches = patches_dir(&req.to, &id);
    undo.0.push(patches.clone());
    files += own_patches(&mut clone, &req.from, &patches, &id)?;
    undo.0.push(saves);
    files += crate::config::copy_instance_data_in(&req.data, &from_id, &id)?;

    let old = fs::read_to_string(&req.from).unwrap_or_default();
    crate::app::write_new(&req.to, &clone.to_toml_over(&old))
        .map_err(|e| format!("{}: {e}", req.to.display()))?;
    undo.0.clear();

    let own = |p: &PathBuf| moved.get(p).cloned().unwrap_or_else(|| p.clone());
    Ok(Made {
        used: RecipeUse {
            path: req.to,
            game: req.used.game.as_ref().map(own),
            overlays: req.used.overlays.map(|o| o.iter().map(own).collect()),
            folders: req
                .used
                .folders
                .iter()
                .map(|(id, p)| (id.clone(), own(p)))
                .collect(),
            on: false,
            base_removed: req.used.base_removed,
        },
        engine,
        name: clone.recipe.name,
        files,
        moved,
    })
}

/// The id whose saves the instance `r` at `path` has.
pub(crate) fn own_id(r: &Recipe, path: &Path) -> String {
    if r.recipe.id.is_empty() {
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned());
        stem.unwrap_or_default()
    } else {
        r.recipe.id.clone()
    }
}

/// The clone's patches as files of its own in `patches/<id>/`, and the
/// recipe naming those. One that is missing stays as it is named: the build
/// reports it.
fn own_patches(r: &mut Recipe, from: &Path, dir: &Path, id: &str) -> Result<usize, String> {
    let source = from.parent().unwrap_or(Path::new("."));
    let mut copied = 0;
    for (i, p) in r.patches.iter_mut().enumerate() {
        let Some(rel) = recipe_file_path(&p.patch) else {
            return Err(format!("patch {}: not a file beside the recipe", p.patch));
        };
        let file = source.join(&rel);
        if !file.is_file() {
            continue;
        }
        let name = rel.file_name().unwrap_or_default().to_string_lossy();
        let name = format!("{}-{name}", i + 1);
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        fs::copy(&file, dir.join(&name)).map_err(|e| format!("{}: {e}", file.display()))?;
        p.patch = format!("patches/{id}/{name}");
        copied += 1;
    }
    Ok(copied)
}

/// Folders removed again unless the clone was finished.
struct Undo(Vec<PathBuf>);

impl Drop for Undo {
    fn drop(&mut self) {
        for dir in &self.0 {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

struct Copies<'a> {
    staged: PathBuf,
    /// Where `staged` will be.
    dir: PathBuf,
    moved: BTreeMap<PathBuf, PathBuf>,
    files: usize,
    log: &'a dyn Fn(String),
}

impl Copies<'_> {
    /// The game, overlays, mods and program; the clone's own program.
    fn all(&mut self, req: &Request) -> Result<Option<PathBuf>, String> {
        let used = &req.used;
        let folders = used.game.iter().chain(used.overlays.iter().flatten());
        for folder in folders.chain(used.folders.values()) {
            self.folder(folder)?;
        }
        let Some(engine) = &req.engine else {
            return Ok(None);
        };
        let name = Path::new("engine").join(engine.file_name().unwrap_or_default());
        let to = self.staged.join(&name);
        fs::create_dir_all(self.staged.join("engine")).map_err(|e| e.to_string())?;
        fs::copy(engine, &to).map_err(|e| format!("{}: {e}", engine.display()))?;
        self.files += 1;
        Ok(Some(self.dir.join(name)))
    }

    /// One folder, once however often it is named. Its own name is kept:
    /// the game tells some folders by it.
    fn folder(&mut self, from: &Path) -> Result<(), String> {
        // One that is gone stays named, and is reported when it is played.
        if self.moved.contains_key(from) || !from.is_dir() {
            return Ok(());
        }
        (self.log)(format!("Copying {}", from.display()));
        let name = from.file_name().map_or("folder".into(), PathBuf::from);
        let rel = PathBuf::from((self.moved.len() + 1).to_string()).join(name);
        self.files += copy_tree(from, &self.staged.join(&rel))?;
        self.moved.insert(from.to_path_buf(), self.dir.join(rel));
        Ok(())
    }
}

/// Copies the folder `src` to `dst` as files of their own: a link's contents
/// are copied, not the link. A folder that `dst` is in, or a link to one, is
/// refused: that copy would never end. The number of files.
pub(crate) fn copy_tree(src: &Path, dst: &Path) -> Result<usize, String> {
    let at = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let real = fs::canonicalize(src).map_err(|e| at(src, e))?;
    let copy = nearest_existing(dst).map_err(|e| at(dst, e))?;
    if copy.starts_with(&real) {
        return Err(holds_copy(src));
    }
    copy_level(src, dst, &copy, &mut vec![real])
}

fn holds_copy(dir: &Path) -> String {
    format!("{} holds the copy itself", dir.display())
}

/// The real path of `path`, or of the nearest folder above it that exists. A
/// folder that exists holds `path` only if it holds this.
fn nearest_existing(path: &Path) -> std::io::Result<PathBuf> {
    let path = std::path::absolute(path)?;
    let mut at = path.as_path();
    loop {
        match (fs::canonicalize(at), at.parent()) {
            (Err(e), Some(up)) if e.kind() == std::io::ErrorKind::NotFound => at = up,
            (found, _) => return found,
        }
    }
}

/// `copy`: the real folder the whole copy is made in. `inside`: the real
/// folders above, so a link back to one ends there.
fn copy_level(
    src: &Path,
    dst: &Path,
    copy: &Path,
    inside: &mut Vec<PathBuf>,
) -> Result<usize, String> {
    let at = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    fs::create_dir_all(dst).map_err(|e| at(dst, e))?;
    let mut copied = 0;
    for entry in fs::read_dir(src).map_err(|e| at(src, e))? {
        let entry = entry.map_err(|e| at(src, e))?;
        let (from, to) = (entry.path(), dst.join(entry.file_name()));
        let meta = match fs::metadata(&from) {
            Ok(m) => m,
            // A link to nothing has nothing to copy.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(at(&from, e)),
        };
        if meta.is_dir() {
            let real = fs::canonicalize(&from).map_err(|e| at(&from, e))?;
            if inside.contains(&real) {
                return Err(format!("{} links to a folder it is in", from.display()));
            }
            if copy.starts_with(&real) {
                return Err(holds_copy(&from));
            }
            inside.push(real);
            copied += copy_level(&from, &to, copy, inside)?;
            inside.pop();
        } else if meta.is_file() {
            fs::copy(&from, &to).map_err(|e| at(&from, e))?;
            copied += 1;
        }
    }
    Ok(copied)
}

/// After the instance `id` at `recipe`, which had the folders `used`, is
/// removed from `cfg`: if it was a backup clone, deletes its own files,
/// unless another instance still uses them. Its saves stay, as any
/// instance's do.
pub(crate) fn remove_files(data: &Path, recipe: &Path, id: &str, used: &[PathBuf], cfg: &Config) {
    let clones = clones(data);
    // Records are only text: a first part such as `..` must never be joined
    // to a folder that is about to be deleted.
    let root = |p: &Path| match p.strip_prefix(&clones).ok()?.components().next()? {
        Component::Normal(first) => Some(clones.join(first)),
        _ => None,
    };
    let mut roots: Vec<PathBuf> = used.iter().filter_map(|p| root(p)).collect();
    roots.sort();
    roots.dedup();
    let others: Vec<PathBuf> = folders_in_use(cfg).iter().filter_map(|p| root(p)).collect();
    for dir in roots.iter().filter(|dir| !others.contains(dir)) {
        let _ = fs::remove_dir_all(dir);
        if is_single_name(id) && *dir == clone_dir(data, id) {
            let _ = fs::remove_dir_all(patches_dir(recipe, id));
        }
    }
}

/// Whether `name` is one plain file name: no separators, `.` or `..`.
fn is_single_name(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    matches!(
        (parts.next(), parts.next()),
        (Some(Component::Normal(part)), None) if part == name
    )
}

/// Where a backup clone's own patches are.
fn patches_dir(recipe: &Path, id: &str) -> PathBuf {
    let recipes = recipe.parent().unwrap_or(Path::new("."));
    recipes.join("patches").join(id)
}

/// Whether nothing is left under the name of a clone `id` at `recipe`.
pub(crate) fn is_free(data: &Path, recipe: &Path, id: &str) -> bool {
    [
        recipe.to_path_buf(),
        clone_dir(data, id),
        c2_core::user_data::instance_dir(data, id),
        patches_dir(recipe, id),
    ]
    .iter()
    .all(|p| p.symlink_metadata().is_err())
}

/// The folders and program of `u`.
pub(crate) fn folders_of(cfg: &Config, u: &RecipeUse) -> Vec<PathBuf> {
    let folders = u.game.iter().chain(u.overlays.iter().flatten());
    let folders = folders.chain(u.folders.values());
    let engine = cfg.instance_engines.get(&u.path);
    folders.chain(engine).cloned().collect()
}

fn folders_in_use(cfg: &Config) -> Vec<PathBuf> {
    let instances = cfg.recipe.iter().chain(&cfg.remembered);
    let mut all: Vec<PathBuf> = instances.flat_map(|u| folders_of(cfg, u)).collect();
    all.extend(cfg.instance_engines.values().cloned());
    all.extend(cfg.base.iter().chain(&cfg.overlays).cloned());
    all.extend(
        cfg.standalones
            .iter()
            .chain(&cfg.addons)
            .map(|a| a.path.clone()),
    );
    all
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::publish::tests::Temp;

    fn put(path: &Path, bytes: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn text(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    /// An instance with a game, an overlay, a mod, a patch, saves and the
    /// game's program.
    fn request(t: &Path) -> Request {
        put(&t.join("game/HUNTDAT/_RES.TXT"), "game");
        put(&t.join("over/HUNTDAT/A.MAP"), "overlay");
        put(&t.join("mods/dodo/HUNTDAT/DODO.CAR"), "mod");
        put(&t.join("bin/c2-pc"), "engine");
        put(&t.join("recipes/patches/x.patch"), "patch");
        put(
            &t.join("recipes/r.toml"),
            "[recipe]\nid = 'r'\n\n[[patches]]\ntarget = 'HUNTDAT/_RES.TXT'\npatch = 'patches/x.patch'\n",
        );
        let data = t.join("data");
        let saves = c2_core::user_data::instance_dir(&data, "r");
        put(&saves.join("trophy00.sav"), "save");
        put(&saves.join("trophy00.trm"), "collection");
        put(&saves.join("instance.cfg"), "multi_trophy_room = 1\n");
        Request {
            data,
            from: t.join("recipes/r.toml"),
            to: t.join("recipes/r-backup.toml"),
            name: "r backup".into(),
            used: RecipeUse {
                path: t.join("recipes/r.toml"),
                game: Some(t.join("game")),
                overlays: Some(vec![t.join("over")]),
                folders: [("dodo".to_string(), t.join("mods/dodo"))].into(),
                ..Default::default()
            },
            engine: Some(t.join("bin/c2-pc")),
        }
    }

    /// Every file under `dir`, with its text.
    fn all(dir: &Path) -> Vec<(PathBuf, String)> {
        let mut found = Vec::new();
        for e in fs::read_dir(dir).unwrap().flatten() {
            if e.path().is_dir() {
                found.extend(all(&e.path()));
            } else {
                found.push((e.path(), text(&e.path())));
            }
        }
        found.sort();
        found
    }

    #[test]
    fn removal_never_follows_a_record_out_of_its_folder() {
        let t = Temp::new();
        let data = t.0.join("data");
        let recipe = t.0.join("recipes/r.toml");
        put(&data.join("keep.txt"), "keep");
        put(&t.0.join("recipes/patches/x.patch"), "patch");
        let escaping = [clones(&data).join("..").join("x")];
        for id in ["..", "", ".", "a/b", "/"] {
            remove_files(&data, &recipe, id, &escaping, &Config::default());
        }
        assert_eq!(text(&data.join("keep.txt")), "keep");
        assert_eq!(text(&t.0.join("recipes/patches/x.patch")), "patch");
        assert!(is_single_name("r-backup"));
        for id in ["..", "", ".", "a/b", "/", "a/", "../a"] {
            assert!(!is_single_name(id), "{id}");
        }
    }

    #[test]
    fn a_backup_clone_shares_no_file_with_the_original() {
        let t = Temp::new();
        let req = request(&t.0);
        let (data, from) = (req.data.clone(), req.from.clone());
        let made = make(req, |_| {}).unwrap();
        assert_eq!(made.files, 8);
        let saves = c2_core::user_data::instance_dir(&data, "r-backup");
        let clone = Recipe::load(&made.used.path).unwrap();
        let patch = t.0.join("recipes").join(&clone.patches[0].patch);
        let game = made.used.game.clone().unwrap();
        let over = made.used.overlays.clone().unwrap().remove(0);
        let engine = made.engine.clone().unwrap();
        let files = || {
            [
                text(&game.join("HUNTDAT/_RES.TXT")),
                text(&over.join("HUNTDAT/A.MAP")),
                text(&made.used.folders["dodo"].join("HUNTDAT/DODO.CAR")),
                text(&engine),
                text(&patch),
                text(&saves.join("trophy00.sav")),
                text(&saves.join("trophy00.trm")),
                text(&saves.join("instance.cfg")),
            ]
        };
        let before = files();
        assert_eq!(before[..5], ["game", "overlay", "mod", "engine", "patch"]);
        assert_eq!(before[5..7], ["save", "collection"]);

        // Every file of the original written over in place, then removed.
        let originals = [
            t.0.join("game"),
            t.0.join("over"),
            t.0.join("mods"),
            t.0.join("bin"),
            c2_core::user_data::instance_dir(&data, "r"),
        ];
        for dir in &originals {
            for (file, _) in all(dir) {
                fs::write(file, "changed").unwrap();
            }
        }
        fs::write(t.0.join("recipes/patches/x.patch"), "changed").unwrap();
        assert_eq!(files(), before);
        for dir in &originals {
            fs::remove_dir_all(dir).unwrap();
        }
        fs::remove_file(from).unwrap();
        assert_eq!(files(), before);
    }

    #[test]
    fn changing_the_clone_leaves_the_original_alone() {
        let t = Temp::new();
        let req = request(&t.0);
        let data = req.data.clone();
        let watched = ["game", "over", "mods", "bin", "recipes/patches/x.patch"];
        let now = || {
            let mut found = all(&c2_core::user_data::instance_dir(&data, "r"));
            for p in watched.map(|w| t.0.join(w)) {
                if p.is_dir() {
                    found.extend(all(&p));
                } else {
                    found.push((p.clone(), text(&p)));
                }
            }
            found
        };
        let before = now();
        make(req, |_| {}).unwrap();
        for dir in [
            clone_dir(&data, "r-backup"),
            c2_core::user_data::instance_dir(&data, "r-backup"),
            t.0.join("recipes/patches/r-backup"),
        ] {
            for (file, _) in all(&dir) {
                fs::write(file, "changed").unwrap();
            }
        }
        assert_eq!(now(), before);
    }

    #[test]
    fn a_failed_clone_leaves_nothing() {
        let t = Temp::new();
        let mut req = request(&t.0);
        let data = req.data.clone();
        req.engine = Some(t.0.join("bin/missing"));
        assert!(make(req, |_| {}).is_err());
        assert!(!clone_dir(&data, "r-backup").exists());
        assert_eq!(fs::read_dir(clones(&data)).unwrap().count(), 0);
        assert!(!t.0.join("recipes/r-backup.toml").exists());
        // Saves left by a deleted clone of that name are not mixed in.
        let req = request(&t.0);
        let left = c2_core::user_data::instance_dir(&data, "r-backup").join("trophy03.sav");
        put(&left, "another hunter");
        assert!(make(req, |_| {}).is_err());
        assert_eq!(text(&left), "another hunter");
        assert!(!clone_dir(&data, "r-backup").exists());
    }

    /// `make` refuses `req` for a folder the copy would be made in, and
    /// leaves nothing.
    fn refused_as_holding_the_copy(req: Request) {
        let (data, to) = (req.data.clone(), req.to.clone());
        let saves = c2_core::user_data::instance_dir(&data, "r-backup");
        let error = make(req, |_| {}).err().unwrap();
        assert!(error.ends_with("holds the copy itself"), "{error}");
        assert_eq!(fs::read_dir(clones(&data)).unwrap().count(), 0);
        assert!(!to.exists() && !saves.exists());
    }

    #[test]
    fn a_folder_that_holds_the_data_folder_is_refused() {
        // The game, then a mod, with the data folder somewhere below it.
        let t = Temp::new();
        let mut req = request(&t.0);
        req.used.game = Some(t.0.clone());
        refused_as_holding_the_copy(req);
        let mut req = request(&t.0);
        req.used.folders.insert("all".into(), req.data.clone());
        refused_as_holding_the_copy(req);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_the_data_folder_is_refused() {
        let t = Temp::new();
        let req = request(&t.0);
        std::os::unix::fs::symlink(&req.data, t.0.join("game/HUNTDAT/data")).unwrap();
        refused_as_holding_the_copy(req);
    }

    #[test]
    fn a_folder_is_not_copied_into_itself() {
        let t = Temp::new();
        put(&t.0.join("src/A.CAR"), "a");
        let src = t.0.join("src");
        for to in ["src", "src/copy", "src/not/made/yet"] {
            assert!(copy_tree(&src, &t.0.join(to)).is_err(), "{to}");
        }
        assert_eq!(all(&src), [(src.join("A.CAR"), "a".to_string())]);
        assert_eq!(fs::read_dir(&src).unwrap().count(), 1);
        // One beside it, whose name only starts the same, is no part of it.
        assert_eq!(copy_tree(&src, &t.0.join("src2/not/yet")), Ok(1));
    }

    #[cfg(unix)]
    #[test]
    fn links_are_copied_as_what_they_name() {
        use std::os::unix::fs::symlink;
        let t = Temp::new();
        put(&t.0.join("outside/A.CAR"), "a");
        put(&t.0.join("src/B.CAR"), "b");
        symlink(t.0.join("outside"), t.0.join("src/linked")).unwrap();
        symlink(t.0.join("nowhere"), t.0.join("src/dead")).unwrap();
        assert_eq!(copy_tree(&t.0.join("src"), &t.0.join("dst")).unwrap(), 2);
        fs::write(t.0.join("outside/A.CAR"), "changed").unwrap();
        assert_eq!(text(&t.0.join("dst/linked/A.CAR")), "a");
        assert!(!t.0.join("dst/linked").is_symlink());
        // A link back up would never end.
        symlink(t.0.join("src"), t.0.join("src/again")).unwrap();
        assert!(copy_tree(&t.0.join("src"), &t.0.join("other")).is_err());
        // Nor would a copy into itself.
        assert!(copy_tree(&t.0.join("outside"), &t.0.join("outside/copy")).is_err());
    }

    #[test]
    fn a_deleted_clones_files_go_unless_another_uses_them() {
        let t = Temp::new();
        let req = request(&t.0);
        let data = req.data.clone();
        let made = make(req, |_| {}).unwrap();
        let mut cfg = Config::default();
        let mut second = made.used.clone();
        second.path = t.0.join("recipes/second.toml");
        cfg.remember(&second);
        let used = folders_of(&cfg, &made.used);
        remove_files(&data, &made.used.path, "r-backup", &used, &cfg);
        assert!(clone_dir(&data, "r-backup").exists(), "still used");
        assert!(t.0.join("recipes/patches/r-backup").exists());
        cfg.remembered.clear();
        remove_files(&data, &made.used.path, "r-backup", &used, &cfg);
        assert!(!clone_dir(&data, "r-backup").exists());
        assert!(!t.0.join("recipes/patches/r-backup").exists());
        assert!(t.0.join("recipes/patches/x.patch").exists());
        // The player's own folders are never touched.
        remove_files(
            &data,
            &made.used.path,
            "r-backup",
            &[t.0.join("game")],
            &cfg,
        );
        assert!(t.0.join("game").is_dir());
    }
}
