//! C2RS puppet management on [`c2_core::dino::Herd`].
//!
//! Spawns, updates, removes, and reads back `Character` puppets using C2RS's
//! shared-frame conversions ([`c2_core::frame`]) and puppet UID namespace
//! ([`Herd::set_puppet_uid`]).

use std::collections::BTreeMap;

use c2_core::dino::{Character, Herd, PUPPET_UID};
use c2_core::frame::{creature_alpha, creature_yaw, local, shared};
use hnet::record::ShownCreature;
use hnet::sync::CreatureSample;
use hnet_proto::msg::CreatureFlags;

use crate::synthetic::SpeciesMap;

/// Per-puppet metadata that `c2_core::dino::Character` does not directly carry
/// on the wire scale (visibility flag, wire life state).
#[derive(Debug, Clone, Copy, Default)]
struct PuppetMeta {
    wire_id: u16,
    hidden: bool,
    life: u8,
}

/// Bridges `hnet` creature samples to C2RS [`Herd`] puppets.
#[derive(Debug, Default)]
pub struct PuppetBridge {
    meta: BTreeMap<u16, PuppetMeta>,
}

impl PuppetBridge {
    /// Clears all puppet metadata (e.g. on hunt start / reconnect).
    pub fn clear(&mut self, herd: &mut Herd) {
        herd.chars.retain(|c| !c.puppet);
        self.meta.clear();
    }

    /// Ensures a C2RS puppet exists for `wire_id` and `ctype`, returning its index in `herd.chars`.
    pub fn ensure_puppet(&mut self, herd: &mut Herd, wire_id: u16, ctype: usize) -> Option<usize> {
        let target_uid = PUPPET_UID | u32::from(wire_id);
        if let Some(idx) = herd.chars.iter().position(|c| c.uid() == target_uid) {
            herd.chars[idx].ctype = ctype;
            return Some(idx);
        }
        let ch = Character {
            ctype,
            ..Default::default()
        };
        let idx = herd.chars.len();
        herd.chars.push(ch);
        herd.set_puppet_uid(idx, u32::from(wire_id))?;
        self.meta.insert(
            wire_id,
            PuppetMeta {
                wire_id,
                hidden: false,
                life: 0,
            },
        );
        Some(idx)
    }

    /// Removes the C2RS puppet for `wire_id` if present.
    pub fn despawn(&mut self, herd: &mut Herd, wire_id: u16) {
        let target_uid = PUPPET_UID | u32::from(wire_id);
        herd.chars.retain(|c| c.uid() != target_uid);
        self.meta.remove(&wire_id);
    }

    /// Applies sampled `hnet` creatures to C2RS's puppets in `herd`.
    pub fn apply_samples(
        &mut self,
        herd: &mut Herd,
        species: &SpeciesMap,
        samples: &[CreatureSample],
    ) {
        // Hide any puppets not in the current sample set; Spawn/Despawn manage lifetime.
        for meta in self.meta.values_mut() {
            meta.hidden = true;
        }

        for s in samples {
            let Some(ctype) = species.ctype_for(s.species) else {
                continue;
            };
            let Some(idx) = self.ensure_puppet(herd, s.id, ctype) else {
                continue;
            };
            let hidden = s.view.flags.has(CreatureFlags::HIDDEN);
            let life = s.view.flags.0 & CreatureFlags::LIFE_MASK;

            let (lx, lz) = local(f64::from(s.view.pos[0]), f64::from(s.view.pos[2]));
            let ch = &mut herd.chars[idx];
            ch.pos = [lx, s.view.pos[1], lz];
            ch.alpha = creature_alpha(f64::from(s.view.heading));
            ch.beta = s.view.tilt_pitch;
            ch.gamma = s.view.tilt_roll;
            ch.phase = usize::from(s.view.clip);
            ch.ftime = i32::from(s.view.clip_time);
            ch.health = i32::from(s.view.health.0);

            if let Some(meta) = self.meta.get_mut(&s.id) {
                meta.hidden = hidden;
                meta.life = life;
            }
        }
    }

    /// Reads the currently visible puppets directly from `herd.chars` in the dump's shared format.
    pub fn read_shown(&self, herd: &Herd, species: &SpeciesMap) -> Vec<ShownCreature> {
        let mut out = Vec::new();
        for ch in &herd.chars {
            if !ch.puppet {
                continue;
            }
            let wire_id = (ch.uid() & !PUPPET_UID) as u16;
            let Some(meta) = self.meta.get(&wire_id) else {
                continue;
            };
            if meta.hidden {
                continue;
            }
            let Some(species_id) = species.id_for_ctype(ch.ctype) else {
                continue;
            };
            let p = shared(ch.pos);
            out.push(ShownCreature {
                id: meta.wire_id,
                species: species_id.to_owned(),
                pos: [p[0] as f32, p[1] as f32, p[2] as f32],
                heading: creature_yaw(ch.alpha) as f32,
                tilt: [ch.beta.to_degrees(), ch.gamma.to_degrees()],
                clip: ch.phase as u8,
                clip_time: ch.ftime as u16,
                life: meta.life,
                health: ch.health as u8,
            });
        }
        out.sort_by_key(|c| c.id);
        out
    }
}
