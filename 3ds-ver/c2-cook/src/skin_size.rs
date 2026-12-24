//! Which character skins stay at the profile's ordinary model texture size.
//! The hunter's does; every animal's takes the profile's `dino_tex`.

use std::collections::BTreeSet;

use c2_core::dino::DinoInfo;
use c2_formats::cooked::model_key;
use c2_formats::res_txt::{ResData, ResTxt};

use crate::Profile;

/// The models, by `model_key`, of the hunters: the characters with AI 0, as
/// `c2-3ds` (`hunt::Role::Hunter`) has them. In a Modder's Edition game
/// (`raw`: its `_RES.TXT`) that includes the files a hunter's area, time or
/// pick overrides name.
pub(crate) fn hunter_models(res: &ResData, raw: Option<&ResTxt>) -> BTreeSet<String> {
    let blocks = raw
        .and_then(|r| r.section("characters"))
        .map_or(&[][..], |s| &s.blocks);
    let mut out = BTreeSet::new();
    for (i, def) in res.characters.iter().enumerate() {
        let info = DinoInfo::from_def(def);
        if info.ai != 0 {
            continue;
        }
        out.insert(model_key(&info.file));
        if let Some(b) = blocks.get(i) {
            let mut files = Vec::new();
            crate::files_in(b, &mut files);
            out.extend(files.iter().map(|f| model_key(f)));
        }
    }
    out
}

/// The largest side of the skin of character model `key`. A model a hunter
/// shares with an animal stays at the hunter's size.
pub(crate) fn skin_side(profile: &Profile, hunters: &BTreeSet<String>, key: &str) -> usize {
    if hunters.contains(key) {
        profile.model_tex
    } else {
        profile.dino_tex
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{N3DS, O3DS};

    /// A `_RES.TXT` with a hunter that has an override skin, and an animal.
    const RES: &str = "
weapons {
}
characters {
    {
        name = 'Hunter'
        file = 'hunter1.car'
        ai = 0
        overwrite area1 {
            file = 'hunter2.car'
        }
    }
    {
        name = 'Rex'
        file = 'trex.car'
        ai = 10
    }
}
.
";

    #[test]
    fn only_the_hunters_keep_the_ordinary_skin_size() -> anyhow::Result<()> {
        let raw = ResTxt::parse(RES)?;
        let res = raw.to_data();
        let hunters = hunter_models(&res, Some(&raw));
        let keys = ["hunter1.car", "hunter2.car", "trex.car"].map(model_key);
        let sides = |p: &Profile| {
            keys.iter()
                .map(|k| skin_side(p, &hunters, k))
                .collect::<Vec<_>>()
        };
        assert_eq!(sides(&O3DS), [64, 64, 128]);
        assert_eq!(sides(&N3DS), [128, 128, 128]);
        Ok(())
    }

    /// The pack's `cost.m:` figure, which the 3DS plans by, counts the
    /// larger skin: 24 KiB more at 2 bytes a texel.
    #[test]
    fn a_larger_skin_costs_more_linear_memory() {
        let skin = [9, 9, 9, 255].repeat(256 * 256);
        let mut c = crate::cook::Cooker {
            profile: &O3DS,
            entries: Vec::new(),
            linear: Default::default(),
            scope: String::new(),
            sound_rate: O3DS.sound_rate,
            sound_on: false,
            heap: Default::default(),
            corners: Default::default(),
        };
        for side in [64, 128] {
            c.scope = format!("m:{side}");
            c.model_texture_at(format!("{side}.TX"), &skin, side);
        }
        assert_eq!(c.linear["m:64"]["textures"], 8);
        assert_eq!(c.linear["m:128"]["textures"], 32);
    }
}
