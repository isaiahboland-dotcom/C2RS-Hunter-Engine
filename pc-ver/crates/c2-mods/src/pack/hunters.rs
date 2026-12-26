//! Add-on hunter models merged into the base game's.

use c2_formats::res_txt::{Block, ResTxt};
use c2_vfs::{MemBackend, Vfs};

use super::ModSource;
use crate::res_merge::Change;
use crate::ModError;

/// Merges the hunter models loose add-ons ship (`crate::hunter`) into the
/// base one, moving each add-on's kill animations to their new numbers.
/// The merged model's path and bytes, if any add-on had one.
pub(super) fn merge_hunters(
    vfs: &mut Vfs,
    res: &ResTxt,
    mods: &mut [ModSource],
    notes: &mut Vec<String>,
) -> Result<Option<(String, Vec<u8>)>, ModError> {
    if mods.iter().all(|m| m.hunter.is_none()) {
        return Ok(None);
    }
    let Some(file) = res
        .section("characters")
        .and_then(|s| s.blocks.first())
        .and_then(|b| b.get(&["file"]))
        .map(|f| f.trim().trim_matches('\'').replace('\\', "/"))
    else {
        notes.push("no hunter entry in the base `_RES.TXT`: add-on hunters left out".into());
        return Ok(None);
    };
    let path = vfs
        .resolve(&format!("huntdat/{file}"))
        .map_or_else(|| format!("HUNTDAT/{file}"), |r| r.path.clone());
    let mut base = c2_formats::car::parse(&vfs.read(&path)?)?;
    for m in mods.iter_mut() {
        let Some(h) = &m.hunter else { continue };
        let data = std::fs::read(h).map_err(|source| ModError::Io {
            path: h.clone(),
            source,
        })?;
        let extra = c2_formats::car::parse(&data)?;
        let id = &m.manifest.info.id;
        // Its hunter entry names its own model, which is merged into the
        // base one (or left out), never copied: the entry keeps the base's,
        // or the hunter has no model and its body is not drawn.
        if keep_hunter_file(&mut m.res_changes, &file) {
            notes.push(format!(
                "`{id}`: its hunter entry keeps the model `{file}` (its own is merged into it)"
            ));
        }
        match crate::hunter::merge(&mut base, std::slice::from_ref(&extra)).remove(0) {
            crate::hunter::Outcome::Merged { map } => {
                crate::hunter::remap(&mut m.res_changes, &map);
                notes.push(format!(
                    "`{id}`: its hunter model's animations merged into `{path}` (now {})",
                    base.animations.len()
                ));
            }
            crate::hunter::Outcome::Incompatible(why) => {
                // A different mesh needs its own body, just like standalone
                // games. Keep its animation indices local to that model.
                let own = format!("MODS/{id}/hunter.car");
                let entry = |key: &str, value: String| c2_formats::res_txt::Entry {
                    key: key.into(),
                    value,
                };
                for change in &mut m.res_changes {
                    let (section, block) = match change {
                        Change::Add { section, block } | Change::Modify { section, block, .. } => {
                            (section, block)
                        }
                        Change::Entry { .. } => continue,
                    };
                    if section.eq_ignore_ascii_case("characters")
                        && block
                            .subs
                            .iter()
                            .any(|s| s.name.to_ascii_lowercase().contains("killtype"))
                    {
                        block.entries.push(entry("hunterFile", format!("'{own}'")));
                    }
                }
                m.res_changes.push(Change::Add {
                    section: "characters".into(),
                    block: Block {
                        entries: vec![
                            entry("name", format!("'Hunter ({id})'")),
                            entry("ai", "0".into()),
                            entry("file", format!("'{own}'")),
                        ],
                        ..Default::default()
                    },
                });
                let mut mem = MemBackend::new();
                mem.insert(&format!("HUNTDAT/{own}"), data);
                vfs.push(format!("({id} hunter)"), Box::new(mem));
                notes.push(format!("`{id}`: its hunter has another body ({why}); kept as `{own}` for its animals' kills"));
            }
        }
    }
    Ok(Some((path, c2_formats::car::write(&base))))
}

/// Sets `file` of the hunter entry (characters #0) in `changes` back to
/// `file`; whether one named another.
fn keep_hunter_file(changes: &mut [Change], file: &str) -> bool {
    let mut changed = false;
    for c in changes {
        let Change::Modify {
            section,
            index: 0,
            block,
            ..
        } = c
        else {
            continue;
        };
        if !section.eq_ignore_ascii_case("characters") {
            continue;
        }
        for e in &mut block.entries {
            let same = e
                .value
                .trim()
                .trim_matches('\'')
                .replace('\\', "/")
                .eq_ignore_ascii_case(file);
            if e.key.eq_ignore_ascii_case("file") && !same {
                e.value = format!("'{file}'");
                changed = true;
            }
        }
    }
    changed
}
