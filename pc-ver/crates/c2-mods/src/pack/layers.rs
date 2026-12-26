//! Layers put over the bases: each add-on's files, and the recipe's patches.

use c2_vfs::{key, Backend, MemBackend, Vfs};

use super::open_root;
use super::source::Subset;
use super::ModSource;
use crate::ModError;

/// One VFS layer per add-on, in load order, with their notes.
pub(super) fn push_mod_layers(
    vfs: &mut Vfs,
    mods: &[ModSource],
    notes: &mut Vec<String>,
) -> Result<(), ModError> {
    for m in mods {
        if !m.notes.is_empty() {
            for n in &m.notes {
                notes.push(format!("`{}`: {n}", m.manifest.info.id));
            }
        }
        let layer: Box<dyn Backend> = if m.map.is_empty() {
            Box::new(Subset {
                dir: open_root(&m.root)?,
                keep: m.files.clone(),
                moved: m.moved.clone(),
            })
        } else {
            Box::new(crate::loose::MapBackend {
                map: m
                    .map
                    .iter()
                    .filter(|(p, _)| m.files.contains(p))
                    .cloned()
                    .collect(),
            })
        };
        vfs.push(m.manifest.info.id.clone(), layer);
    }
    Ok(())
}

/// Applies the recipe's patches in order, each as its own layer.
pub(super) fn apply_patches(
    vfs: &mut Vfs,
    patches: &[(String, String, String)],
    notes: &mut Vec<String>,
) -> Result<(), ModError> {
    for (target, name, diff) in patches {
        let path = if key(target).starts_with("huntdat/") {
            target.clone()
        } else {
            format!("HUNTDAT/{target}")
        };
        let text = String::from_utf8_lossy(&vfs.read(&path)?).into_owned();
        let patched = crate::patch::apply(&text, diff)
            .map_err(|e| ModError::Recipe(format!("patch {name} on {path}: {e}")))?;
        let spelled = vfs.resolve(&path).map_or(path.clone(), |r| r.path.clone());
        let mut mem = MemBackend::new();
        mem.insert(&spelled, patched.into_bytes());
        vfs.push(format!("(patch {name})"), Box::new(mem));
        notes.push(format!("patch `{name}` applied to `{spelled}`"));
    }
    Ok(())
}
