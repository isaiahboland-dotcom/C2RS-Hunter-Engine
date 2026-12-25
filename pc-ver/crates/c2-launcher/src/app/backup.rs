//! Making a backup clone (`crate::backup_clone`) of an instance.

use super::*;
use crate::backup_clone::{self, Made, Request};

/// `"<base> backup"`, then `"<base> backup 2"` and on: the first with
/// nothing left under its name, not even a deleted clone's saves.
fn free_name(from: &Path, base: &str) -> (String, PathBuf) {
    let data = crate::config::data_dir();
    let mut n = 1;
    loop {
        let name = match n {
            1 => format!("{base} backup"),
            n => format!("{base} backup {n}"),
        };
        let id = crate::instances::id_from(&name);
        let to = from.with_file_name(format!("{id}.toml"));
        if backup_clone::is_free(&data, &to, &id) {
            return (name, to);
        }
        n += 1;
    }
}

impl Launcher {
    /// Starts copying the instance at `from`; `backup_clone_done` follows.
    pub(super) fn start_backup_clone(&mut self, from: &Path) -> Result<(), String> {
        let r = c2_mods::recipe::Recipe::load(from).map_err(|e| e.to_string())?;
        let (name, to) = free_name(from, &crate::instances::display_name(&r));
        let mut used = self.cfg.remembered(from).cloned().unwrap_or_default();
        // The overlays it plays with, wherever they are set: the clone's
        // must not follow the Game tab's.
        let game = self.recipe_game_with_overlays(&used);
        if used.game.is_some() {
            used.overlays = Some(game.into_iter().skip(1).collect());
        }
        let request = Request {
            data: crate::config::data_dir(),
            from: from.to_path_buf(),
            to,
            name,
            used,
            engine: find_tool("c2-pc", self.cfg.tools.as_deref()),
        };
        let from = from.to_path_buf();
        self.job.start_task("Creating a backup clone", move |job| {
            let made = backup_clone::make(request, |line| job.log(line));
            if let Err(e) = &made {
                job.log(e.clone());
            }
            Ok(crate::jobs::Completion::BackupClone(Box::new((from, made))))
        })
    }

    /// The copy is finished: the clone is listed, with what was chosen for
    /// the original, and the dialog that asked for it says so.
    pub(super) fn backup_clone_done(&mut self, from: &Path, made: Result<Made, String>) {
        let status = made.map(|made| self.keep_backup_clone(from, made));
        let shown = match &mut self.ui.dialog {
            Some(home::Dialog::MultiTrophy(prompt)) => prompt.backed_up(from, &status),
            _ => false,
        };
        if shown {
            return;
        }
        // The dialog was closed meanwhile.
        self.ui.note = Some(match status {
            Ok(b) => (b.text(self.ui.mode == Mode::Phone), theme::text()),
            Err(e) => (multi_trophy::failed(&e), theme::red()),
        });
    }

    fn keep_backup_clone(&mut self, from: &Path, made: Made) -> multi_trophy::BackupStatus {
        let to = made.used.path.clone();
        let own = |dir: &PathBuf| made.moved.get(dir).unwrap_or(dir).clone();
        if let Some(game) = self.cfg.accepted_bases.get(from).map(own) {
            self.cfg.accepted_bases.insert(to.clone(), game);
        }
        if let Some(overlays) = self.cfg.accepted_overlays.get(from) {
            let overlays = overlays.iter().map(|(id, dir)| (id.clone(), own(dir)));
            let overlays = overlays.collect();
            self.cfg.accepted_overlays.insert(to.clone(), overlays);
        }
        for (dir, copy) in &made.moved {
            if let Some(origin) = self.cfg.addon_origins.get(dir).cloned() {
                self.cfg.addon_origins.insert(copy.clone(), origin);
            }
        }
        if let Some(art) = self.cfg.card_art.get(from).cloned() {
            self.cfg.card_art.insert(to.clone(), art);
        }
        if let Some(apks) = self.cfg.instance_apks.get(from).cloned() {
            self.cfg.instance_apks.insert(to.clone(), apks);
        }
        if let Some(engine) = made.engine {
            self.cfg.instance_engines.insert(to.clone(), engine);
        }
        self.cfg.remember(&made.used);
        self.save();
        // Its settings came with its files.
        crate::game_cfg::refresh();
        self.ui.instances.refresh(&self.cfg);
        multi_trophy::BackupStatus {
            name: made.name,
            path: to,
            files_copied: made.files,
        }
    }
}
