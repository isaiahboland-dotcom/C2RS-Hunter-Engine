//! What drawing asks for many times a frame and is costly to read again:
//! recipes (a big modpack's is hundreds of KB of TOML) and facts about game
//! folders (directory scans, slow on a phone's storage).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use c2_mods::recipe::{Base, Recipe};

/// A file as last read: changed when its time or length is.
type Stamp = (SystemTime, u64);

struct Entry {
    stamp: Stamp,
    recipe: Arc<Recipe>,
    /// Its base profile, read when first asked for.
    base: Option<Option<Arc<Base>>>,
}

#[derive(Default)]
pub(super) struct Cache {
    recipes: RefCell<HashMap<PathBuf, Entry>>,
    /// Folder facts, kept only while a frame is drawn: the folders change
    /// outside the launcher, so nothing is carried to the next one.
    folders: RefCell<Option<HashMap<(Fact, PathBuf), bool>>>,
    /// Recipe files parsed so far.
    parses: Cell<usize>,
}

/// A question about a game folder.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Fact {
    /// [`crate::config::is_phone_game`].
    PhoneGame,
    /// [`crate::android::has_phone_kit`].
    PhoneKit,
}

impl Cache {
    /// The recipe at `path`, parsed again only when the file changed.
    pub(super) fn recipe(&self, path: &Path) -> Option<Arc<Recipe>> {
        let meta = std::fs::metadata(path).ok()?;
        let stamp = (meta.modified().ok()?, meta.len());
        if let Some(e) = self.recipes.borrow().get(path) {
            if e.stamp == stamp {
                return Some(e.recipe.clone());
            }
        }
        self.parses.set(self.parses.get() + 1);
        let recipe = Arc::new(Recipe::load(path).ok()?);
        self.recipes.borrow_mut().insert(
            path.to_path_buf(),
            Entry {
                stamp,
                recipe: recipe.clone(),
                base: None,
            },
        );
        Some(recipe)
    }

    /// The base profile of the recipe at `path` ([`c2_mods::recipe::load_base`]).
    pub(super) fn base(&self, path: &Path) -> Option<Arc<Base>> {
        let recipe = self.recipe(path)?;
        if let Some(base) = self.recipes.borrow().get(path).and_then(|e| e.base.clone()) {
            return base;
        }
        let base = c2_mods::recipe::load_base(path, &recipe).map(Arc::new);
        if let Some(e) = self.recipes.borrow_mut().get_mut(path) {
            e.base = Some(base.clone());
        }
        base
    }

    /// Forgets the recipes read, after the launcher writes one (two writes
    /// inside the file system's clock tick could look the same).
    pub(super) fn forget_recipes(&self) {
        self.recipes.borrow_mut().clear();
    }

    /// From here to [`Self::end_frame`] each folder is looked at once.
    pub(super) fn begin_frame(&self) {
        *self.folders.borrow_mut() = Some(HashMap::new());
    }

    pub(super) fn end_frame(&self) {
        *self.folders.borrow_mut() = None;
    }

    pub(super) fn folder(&self, fact: Fact, dir: &Path) -> bool {
        let read = || match fact {
            Fact::PhoneGame => crate::config::is_phone_game(dir),
            Fact::PhoneKit => crate::android::has_phone_kit(dir),
        };
        match &mut *self.folders.borrow_mut() {
            Some(seen) => *seen.entry((fact, dir.to_path_buf())).or_insert_with(read),
            None => read(),
        }
    }

    /// Recipe files parsed since the launcher started.
    #[cfg(test)]
    pub(super) fn parses(&self) -> usize {
        self.parses.get()
    }
}
