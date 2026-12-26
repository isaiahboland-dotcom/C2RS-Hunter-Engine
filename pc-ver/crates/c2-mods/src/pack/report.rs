//! What a built pack reports: file conflicts and the merge report.

use std::fmt::Write as _;

use super::Pack;

impl Pack {
    fn is_mod_layer(&self, l: usize) -> bool {
        l >= self.bases && l < self.bases + self.mods.len()
    }

    /// Files more than one mod provides: (path, mods in load order).
    pub fn file_conflicts(&self) -> Vec<(String, Vec<String>)> {
        let layers = self.vfs.layers();
        self.vfs
            .files()
            .filter_map(|(_, r)| {
                let mods: Vec<String> = r
                    .providers
                    .iter()
                    .filter(|&&l| self.is_mod_layer(l))
                    .map(|&l| layers[l].name.clone())
                    .collect();
                (mods.len() > 1).then(|| (r.path.clone(), mods))
            })
            .collect()
    }

    /// The human-readable merge report (Markdown).
    pub fn report(&self) -> String {
        let mut s = String::new();
        let _ = writeln!(s, "# Merge report\n");
        let _ = writeln!(s, "## Load order\n");
        let layers = self.vfs.layers();
        for (i, l) in layers.iter().take(self.bases).enumerate() {
            let _ = writeln!(s, "{i}. {}", l.name);
        }
        for (i, m) in self.mods.iter().enumerate() {
            let info = &m.manifest.info;
            let _ = writeln!(
                s,
                "{}. `{}` — {}{}{} ({} file{}, {} identical to vanilla skipped{})",
                i + self.bases,
                info.id,
                info.name,
                if info.version.is_empty() {
                    String::new()
                } else {
                    format!(" {}", info.version)
                },
                if info.source_url.is_empty() {
                    String::new()
                } else {
                    format!(" <{}>", info.source_url)
                },
                m.files.len(),
                if m.files.len() == 1 { "" } else { "s" },
                m.identical,
                if m.inferred {
                    ", manifest inferred"
                } else {
                    ""
                },
            );
        }
        let conflicts = self.file_conflicts();
        let _ = writeln!(s, "\n## Conflicts\n");
        if conflicts.is_empty() && self.merged.conflicts.is_empty() {
            let _ = writeln!(s, "None.");
        }
        for (p, mods) in &conflicts {
            let _ = writeln!(
                s,
                "- file `{p}`: {} — `{}` wins (last loaded)",
                mods.join(", "),
                mods.last().map_or("", String::as_str)
            );
        }
        for c in &self.merged.conflicts {
            let _ = writeln!(
                s,
                "- `_RES.TXT` {} {}: {} — `{}` wins (last loaded)",
                c.section,
                c.what,
                c.mods.join(", "),
                c.mods.last().map_or("", String::as_str)
            );
        }
        if !self.notes.is_empty() {
            let _ = writeln!(s, "\n## Decisions\n");
            for n in &self.notes {
                let _ = writeln!(s, "- {n}");
            }
        }
        let _ = writeln!(s, "\n## `_RES.TXT` changes\n");
        if self.merged.applied.is_empty() {
            let _ = writeln!(s, "None (vanilla `_RES.TXT`).");
        }
        for (m, c) in &self.merged.applied {
            let _ = writeln!(s, "- `{m}`: {}", c.describe(&self.vanilla_res));
        }
        let _ = writeln!(s, "\n## Files from mods\n");
        let layers = self.vfs.layers();
        let mut any = false;
        for (_, r) in self.vfs.files() {
            if !self.is_mod_layer(r.layer) {
                continue;
            }
            any = true;
            let how = if r.providers.first().is_some_and(|&l| l < self.bases) {
                "replaces vanilla"
            } else {
                "new"
            };
            let _ = writeln!(s, "- `{}` ← `{}` ({how})", r.path, layers[r.layer].name);
        }
        if !any {
            let _ = writeln!(s, "None.");
        }
        s
    }
}
