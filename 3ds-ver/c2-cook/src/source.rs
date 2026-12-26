//! The game to cook: vanilla, overlays, add-ons or a recipe merged into one
//! VFS, with the layers the consoles add over it.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use c2_net::PackIdentity;
use c2_vfs::{MemBackend, Vfs};

use crate::args::Args;
use crate::cook::phone_pictures;
use crate::{base_check, overlay_check};

/// The game as the engine would see it: vanilla (with any overlays), plus
/// mods or a recipe.
/// The game, add-ons and recipe merged, with the balance file's prices and
/// scores over them (`c2_mods::balance`, as `c2-pc play --balance`); and the
/// content fingerprint of the merged game before anything added here.
pub(crate) fn merged(a: &Args, game: &Path) -> Result<(Vfs, PackIdentity)> {
    let mut vfs = merged_game(a, game)?;
    let identity =
        PackIdentity::new(c2_mods::fingerprint::compute(&vfs).context("fingerprinting the game")?);
    println!("content fingerprint {}", identity.fingerprint);
    if let Some(layer) = species_registry(&vfs)? {
        vfs.push("species registry", Box::new(layer));
    }
    // The Field Guide pictures modders supply (D56), when the game was not
    // built by `c2-pc` (which places them already).
    let pictures = c2_mods::skin_pictures::layer_console(&vfs);
    for n in &pictures.skipped {
        eprintln!("  skin picture left out: {n}");
    }
    if pictures.copied > 0 {
        vfs.push("skin pictures", Box::new(pictures.layer));
    }
    if let Some(f) = &a.balance {
        let b = c2_mods::balance::Balance::load(f)?;
        let layer = c2_mods::balance::apply(&vfs, &b)
            .with_context(|| format!("applying {}", f.display()))?;
        vfs.push("balance", Box::new(layer));
    }
    if let (Some(dir), Some(want)) = (&a.phone_game, &a.phone_pictures) {
        let layer = phone_pictures(&vfs, dir, want)
            .with_context(|| format!("taking pictures from {}", dir.display()))?;
        vfs.push("phone pictures", Box::new(layer));
    }
    // Survival in the menus: the launcher's switch, or a game built from
    // the APK (its menus always offer it).
    if a.offer_survival || c2_mods::pack::find_path(game, "HUNTDAT/MOBILE").is_some() {
        vfs.push("survival", Box::new(offer_survival(&vfs)));
    }
    Ok((vfs, identity))
}

/// The game's `_RULES.TXT` with the `survival` line (the rest kept).
/// An active build's species registry, cooked for the consoles
/// (`HUNTDAT/_SPECIES.TXT`, docs/SPECIES-VARIANTS.md P11): the record's
/// names, trophy identity and skin groups, which the game applies at hunt
/// load. `None`: the build has none, or a shadow one (report only).
pub(crate) fn species_registry(vfs: &Vfs) -> Result<Option<MemBackend>> {
    let Ok(text) = vfs.read(c2_mods::species::packed::PATH) else {
        return Ok(None);
    };
    let p = c2_mods::species::packed::Packed::parse(&String::from_utf8_lossy(&text))
        .map_err(anyhow::Error::msg)
        .context(c2_mods::species::packed::PATH)?;
    if !p.active {
        return Ok(None);
    }
    let mut reg = c2_mods::species::cooked::cook(&p);
    // The record guard's base: each character's top-level identity in the
    // game's written `_RES.TXT`, as the PC game reads it at hunt load.
    if let Some(res) = vfs
        .read("HUNTDAT/_RES.TXT")
        .ok()
        .and_then(|b| c2_formats::res_txt::ResTxt::parse(&String::from_utf8_lossy(&b)).ok())
    {
        reg.set_bases(&res);
    }
    if let Err(e) = guide_classes(vfs, &p, &mut reg) {
        eprintln!("  {e}; the Field Guide uses the game's own classes");
    }
    let mut m = MemBackend::new();
    m.insert(c2_formats::species_reg::PATH, reg.to_text().into_bytes());
    Ok(Some(m))
}

/// The recipe's Field Guide classes (`HUNTDAT/_GUIDE.TXT`, D63) set on the
/// cooked registry. Nothing without the file; an error (the registry left as
/// it was) when there is one that can't be read.
fn guide_classes(
    vfs: &Vfs,
    p: &c2_mods::species::packed::Packed,
    reg: &mut c2_formats::species_reg::Registry,
) -> std::result::Result<(), String> {
    use c2_mods::species::guide_class::{cook_in, PATH};
    if vfs.resolve(PATH).is_none() {
        return Ok(());
    }
    let file = vfs.read(PATH).map_err(|e| format!("{PATH}: {e}"))?;
    cook_in(reg, p, &file)
}

pub(crate) fn offer_survival(vfs: &Vfs) -> MemBackend {
    let mut r = c2_core::load::rules(vfs);
    r.survival = true;
    let mut m = MemBackend::new();
    m.insert(c2_formats::rules::PATH, r.to_text().into_bytes());
    m
}

/// Whether the game has add-ons: given here (`--mod`, a recipe's mods), or
/// built in by `c2-pc` (`MERGE_REPORT.md` lists layers past the base's).
/// The 3DS offers "random ambients" only then (owner, 2026-11-01).
pub(crate) fn has_addons(a: &Args, game: &Path) -> bool {
    if !a.mods.is_empty() {
        return true;
    }
    if let Some(r) = &a.recipe {
        if c2_mods::recipe::Recipe::load(r).is_ok_and(|r| !r.mods.is_empty()) {
            return true;
        }
    }
    let report = std::fs::read_to_string(game.join("MERGE_REPORT.md")).unwrap_or_default();
    report
        .split("## ")
        .find(|s| s.starts_with("Load order"))
        .is_some_and(|s| {
            s.lines().any(|l| {
                l.split_once(". ")
                    .is_some_and(|(n, _)| n.parse::<u32>().is_ok_and(|n| n > 0))
            })
        })
}

pub(crate) fn refuse_script_mods(dir: &Path) -> Result<()> {
    if let Some(why) = c2_mods::script_mod::refusal(dir) {
        bail!("{why}");
    }
    Ok(())
}

/// Refuses the games (base, overlays and the recipe's own overlays) and each
/// mod folder or `.zip` a recipe's mods were found in.
pub(crate) fn refuse_recipe_script_mods(
    bases: &[PathBuf],
    found: &[c2_mods::recipe::Located],
) -> Result<()> {
    for dir in bases
        .iter()
        .chain(found.iter().filter_map(|l| l.root.as_ref()))
    {
        refuse_script_mods(dir)?;
    }
    Ok(())
}

pub(crate) fn merged_game(a: &Args, game: &Path) -> Result<Vfs> {
    let mut bases: Vec<PathBuf> = std::iter::once(game.to_path_buf())
        .chain(a.overlays.iter().cloned())
        .collect();
    for dir in bases.iter().chain(&a.mods) {
        refuse_script_mods(dir)?;
    }
    if let Some(r) = &a.recipe {
        let (recipe, warnings) = c2_mods::recipe::Recipe::load_checked(r)?;
        for w in warnings {
            eprintln!("{}: {w}", r.display());
        }
        if !recipe.standalones.is_empty() {
            bail!(
                "{} combines standalone games: build it first (c2-pc recipe build ... --out DIR), then --game DIR",
                r.display()
            );
        }
        if a.mods_dirs.is_empty() && !(recipe.mods.is_empty() && recipe.overlays.is_empty()) {
            bail!("--recipe needs --mods DIR");
        }
        base_check::check(r, &recipe, game, a.accept_base)?;
        // The recipe's own overlays, when it lists them, over the game.
        if !recipe.overlays.is_empty() {
            bases.truncate(1);
            bases.extend(overlay_check::folders(
                &recipe,
                &a.mods_dirs,
                &a.accept_overlays,
            )?);
        }
        let mut pack = recipe_pack(a, r, &recipe, &bases, true)?;
        // The consoles have no variant-card runtime: each card cooks as the
        // species-registry link it converts to (D50), in memory; the recipe
        // file is not touched.
        if pack.vfs.resolve(c2_mods::variants::PATH).is_some() {
            let recipe = cards_as_links(&pack, recipe)?;
            pack = recipe_pack(a, r, &recipe, &bases, false)?;
        }
        return Ok(pack.vfs);
    }
    let game = &bases[..];
    if a.mods.is_empty() {
        return Ok(c2_mods::vanilla(game)?);
    }
    let vanilla = c2_mods::vanilla(game)?;
    let mods = a
        .mods
        .iter()
        .map(|m| c2_mods::load_mod(&vanilla, m))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(c2_mods::build(game, mods)?.vfs)
}

/// The recipe's pack: mods merged, settings applied, species answers made.
/// `report`: print what looks wrong in the settings (once per cook).
fn recipe_pack(
    a: &Args,
    r: &Path,
    recipe: &c2_mods::recipe::Recipe,
    bases: &[PathBuf],
    report: bool,
) -> Result<c2_mods::Pack> {
    let game = bases;
    let found = c2_mods::recipe::locate(recipe, &a.mods_dirs);
    refuse_recipe_script_mods(bases, &found)?;
    let vanilla = c2_mods::vanilla(game)?;
    for l in found.iter().filter(|l| !l.complete()) {
        eprintln!(
            "mod '{}': {} missing, {} different — get it from {}",
            l.id,
            l.missing.len(),
            l.mismatched.len(),
            if l.url.is_empty() { "?" } else { &l.url }
        );
    }
    let (sources, opts) = c2_mods::recipe::prepare(r, recipe, &found, &vanilla)?;
    let mut pack = c2_mods::build_with(game, sources, &opts)?;
    // The recipe's settings, as `c2-pc recipe build` writes them (no
    // standalones here, so no residents).
    c2_mods::recipe::apply_settings(&mut pack, recipe, &[])?;
    // What looks wrong in the recipe's settings (warnings only).
    use c2_mods::validate::{validate, Names, Platform};
    let platform = if a.target.as_deref() == Some("wiiu") {
        Platform::WiiU
    } else {
        Platform::ThreeDs
    };
    let names = Names::read(&pack.vfs).ok();
    if report {
        for w in validate(recipe, names.as_ref(), platform) {
            eprintln!("{}: {w}", r.display());
        }
    }
    species_answers(&mut pack, recipe, bases, names.as_ref())?;
    Ok(pack)
}

/// `recipe` with each variant card replaced by the registry link it
/// converts to, from `pack`'s own `VARIANTS.TOML` and `SPECIES.TOML`.
fn cards_as_links(
    pack: &c2_mods::Pack,
    mut recipe: c2_mods::recipe::Recipe,
) -> Result<c2_mods::recipe::Recipe> {
    let text = |path: &str| -> Result<String> {
        let b = pack
            .vfs
            .read(path)
            .with_context(|| format!("reading {path}"))?;
        Ok(String::from_utf8_lossy(&b).into_owned())
    };
    let legacy = c2_mods::variants::Packed::parse(&text(c2_mods::variants::PATH)?)
        .map_err(anyhow::Error::msg)
        .context(c2_mods::variants::PATH)?;
    let p = c2_mods::species::packed::Packed::parse(&text(c2_mods::species::packed::PATH)?)
        .map_err(anyhow::Error::msg)
        .context(c2_mods::species::packed::PATH)?;
    if !p.active {
        bail!("recipe variant cards cook as species-registry links, which need the registry on");
    }
    for card in std::mem::take(&mut recipe.variants) {
        let c = c2_mods::species::convert::convert(
            &card.id,
            &legacy,
            &p,
            &recipe.settings.species.link,
        )
        .map_err(|e| anyhow::anyhow!("variant card '{}' can't cook for a console: {e}", card.id))?;
        eprintln!(
            "  variant card '{}' cooked as link '{}'",
            card.id, c.link.id
        );
        recipe.settings.species.link.push(c.link);
    }
    Ok(recipe)
}

/// The recipe's species answers (identities, scores, radar dots, skins,
/// links, Field Guide classes), applied as `c2-pc recipe build` does, and
/// the registry they make as the game's `HUNTDAT/SPECIES.TOML` for
/// [`species_registry`]. The recipe's own registry mode decides (active by
/// default); a registry that can't be read from the base game leaves the
/// answers out with a warning, as `c2-pc` does.
fn species_answers(
    pack: &mut c2_mods::Pack,
    recipe: &c2_mods::recipe::Recipe,
    bases: &[PathBuf],
    names: Option<&c2_mods::validate::Names>,
) -> Result<()> {
    use c2_mods::species::{self, pipeline, settings::RegistryMode};
    let mode = recipe.settings.species.registry;
    let s = &recipe.settings.species;
    if mode == RegistryMode::Off {
        if !s.class.is_empty() {
            eprintln!("Field Guide classes need the species registry on; not applied");
        }
        return Ok(());
    }
    let wrong = [
        species::rarity::check(&s.rarity),
        species::links::check(&s.link),
    ]
    .concat();
    if !wrong.is_empty() {
        bail!("{}", wrong.join("; "));
    }
    let registries = match species::source::from_dirs(c2_mods::variants::BASE, bases, true) {
        Ok(r) => vec![r],
        Err(e) => {
            eprintln!(
                "species registry: the base game could not be read ({e}); answers not applied"
            );
            return Ok(());
        }
    };
    let mut unread = Vec::new();
    let others: Vec<&str> = registries.iter().map(|r| r.source.as_str()).collect();
    let addons = pipeline::addon_sources(pack, &others, &mut unread);
    let merged = pack.merged.res.clone();
    let menu = names.map(|n| n.animals.clone()).unwrap_or_default();
    let active = mode == RegistryMode::Active;
    let done = pipeline::apply_answers(pack, recipe, active, &registries, &addons, &merged, &menu)?;
    let layer = pipeline::registry_layer(
        &pack.vfs,
        &menu,
        &registries,
        &addons,
        &merged,
        s,
        &pipeline::BuildFacts {
            active,
            lost: &[],
            generated: &done.generated,
            changed: &done.changed,
            overridden: &done.overridden,
        },
    )?;
    pack.vfs.push("species registry", Box::new(layer));
    Ok(())
}
