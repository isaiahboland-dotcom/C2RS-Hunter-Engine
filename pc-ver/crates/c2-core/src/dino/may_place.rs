//! Which characters the placement can put on a map (`place.rs`), told from
//! the tables alone: no map, no random draw.

#[cfg(not(feature = "std"))]
use alloc::{vec, vec::Vec};

use c2_formats::mee::{SpawnLink, Tables};

use super::Herd;

impl Herd {
    /// The characters a spawn of `ct` can turn into: its skin group's, or
    /// itself.
    pub(crate) fn skins_of(&self, ct: usize) -> Vec<usize> {
        let variant = |i: usize| self.species.get(i).and_then(|s| s.variant.as_ref());
        match variant(ct).map(|v| variant(v.owner)) {
            None => vec![ct],
            Some(None) => Vec::new(),
            Some(Some(group)) => {
                let live = group.choices.iter().filter(|c| c.1 > 0.0);
                live.map(|c| c.0)
                    .filter(|&i| i < self.species.len())
                    .collect()
            }
        }
    }

    /// Whether [`Herd::spawn`] can add a character of `ct`: a skin of it has
    /// a model and the ecosystem's caps have room for one.
    pub(crate) fn can_be_placed(&self, ct: usize) -> bool {
        ct < self.species.len()
            && self
                .skins_of(ct)
                .iter()
                .any(|&i| self.species[i].placeable() && self.eco_room(i))
    }

    /// The characters the hunt's placement can put on the map unpicked: by
    /// `tables` as [`Herd::place_mee`] does, else the original's small
    /// animals and the seven species from AI 10 on that
    /// [`Herd::place`] draws its first animals from. The picks an original
    /// game adds are not among them.
    pub(crate) fn may_place(&self, tables: Option<&Tables>) -> Vec<usize> {
        let mut out = match tables {
            Some(t) => self.table_places(t),
            None => {
                let first = self.by_ai(10);
                (1..=5)
                    .chain(first.into_iter().flat_map(|f| f..=f + 6))
                    .collect()
            }
        };
        out.retain(|&i| self.can_be_placed(i));
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The characters `t`'s spawn groups can place: a character's own spawns
    /// where its share is not zero, and the members of the packs that are.
    fn table_places(&self, t: &Tables) -> Vec<usize> {
        let live = |links: &[SpawnLink], packs: bool| {
            links.iter().any(|l| {
                let group = t.spawn_groups.get(l.group);
                let here = group.filter(|g| g.min > 0 || g.max > 0);
                l.ratio > 0.0 && here.is_some_and(|g| !(packs && g.move_forward))
            })
        };
        let enabled = |ct: usize| self.variant_owner_enabled(ct);
        let mut out = Vec::new();
        for (ct, c) in t.characters.iter().enumerate() {
            if enabled(ct) && live(&c.spawn, false) {
                out.push(ct);
            }
        }
        for (g, pack) in t.pack_groups.iter().enumerate() {
            if !live(&pack.spawn, false) {
                continue;
            }
            let members = t.characters.iter().enumerate().flat_map(|(ct, c)| {
                let own = c.packs.iter().filter(move |l| l.group == g);
                own.map(move |l| (ct, l.ratio))
            });
            let mut members = members.filter(|m| enabled(m.0) && self.can_be_placed(m.0));
            // The first leads whatever its share is; the rest follow by it,
            // but not in a group whose animals keep moving ahead.
            out.extend(members.next().map(|m| m.0));
            if pack.max > 1 && live(&pack.spawn, true) {
                out.extend(members.filter(|m| m.1 > 0.0).map(|m| m.0));
            }
        }
        out
    }
}
