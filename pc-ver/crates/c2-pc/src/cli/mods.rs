//! The mod tools: balance, the mobile and Ice Age imports, `combine`,
//! `mod` and `recipe`.

use super::args::{accepted_overlays, ambients, skips, Opts};
use crate::mods_cli;
use anyhow::{bail, Context, Result};
use std::path::PathBuf;

pub(super) fn balance(o: &Opts) -> Result<()> {
    let mods: Vec<PathBuf> = o
        .values("mod")
        .into_iter()
        .flat_map(|m| c2_mods::expand_addons(std::path::Path::new(m)))
        .collect();
    mods_cli::print_balance(
        &mods_cli::bases(
            o.positional.first().map(String::as_str),
            &o.values("overlay"),
        )?,
        &mods,
    )
}

pub(super) fn mobile(o: &Opts) -> Result<()> {
    let apk = o
        .positional
        .first()
        .context("c2-pc mobile <APK> --base GAME --out DIR")?;
    if o.has("values") {
        for (k, v) in c2_mods::mobile::values(std::path::Path::new(apk))? {
            println!("{k} {v:?}");
        }
        return Ok(());
    }
    let bases = mods_cli::bases(o.value("base"), &o.values("overlay"))?;
    let out = PathBuf::from(o.value("out").context("--out DIR")?);
    let base = c2_mods::vanilla(&bases)?;
    let import = c2_mods::mobile::import(std::path::Path::new(apk), &base, &out)?;
    for s in &import.skipped {
        println!("not imported: {s}");
    }
    for a in import.added {
        println!("{} (kind of the {}): {}", a.name, a.donor, a.dir.display());
        for n in &a.notes {
            println!("  {n}");
        }
    }
    Ok(())
}

pub(super) fn mobile_base(o: &Opts) -> Result<()> {
    let apk = o
        .positional
        .first()
        .context("c2-pc mobile-base <APK> --out DIR")?;
    let out = PathBuf::from(o.value("out").context("--out DIR")?);
    let built = c2_mods::mobile_base::build(std::path::Path::new(apk), &out)?;
    for a in built.areas {
        println!("{}", a.display());
    }
    for a in built.animals {
        println!("animal: {a}");
    }
    for w in built.weapons {
        println!("weapon: {w}");
    }
    for n in built.notes {
        println!("note: {n}");
    }
    Ok(())
}

pub(super) fn mobile_ui(o: &Opts) -> Result<()> {
    if let Some(dir) = o.value("digest") {
        println!(
            "{}",
            c2_mods::mobile_base::overlay_digest(std::path::Path::new(dir))?
        );
        return Ok(());
    }
    let apk = o
        .positional
        .first()
        .context("c2-pc mobile-ui <APK> --out DIR")?;
    let out = PathBuf::from(o.value("out").context("--out DIR")?);
    let built = c2_mods::mobile_base::build_ui(std::path::Path::new(apk), &out)?;
    println!(
        "{} sprites kept, {} per-item sprites left out, {} files in {}",
        built.sprites,
        built.dropped,
        built.files,
        out.display()
    );
    println!("source: {}", built.source);
    println!("digest: {}", built.digest);
    for n in built.notes {
        println!("note: {n}");
    }
    Ok(())
}

pub(super) fn iceage(o: &Opts) -> Result<()> {
    let ia = o
        .positional
        .first()
        .context("c2-pc iceage <ICE_AGE_DIR> --base GAME --out DIR")?;
    let bases = mods_cli::bases(o.value("base"), &o.values("overlay"))?;
    let out = PathBuf::from(o.value("out").context("--out DIR")?);
    let base = c2_mods::vanilla(&bases)?;
    let import = c2_mods::ice_age::import(std::path::Path::new(ia), &base, &out)?;
    for s in &import.skipped {
        println!("not imported: {s}");
    }
    for d in import.added {
        println!("{}", d.display());
    }
    Ok(())
}

// Standalone games combined beside the base (README M16).
pub(super) fn combine(o: &Opts) -> Result<()> {
    let bases = mods_cli::bases(o.value("base"), &o.values("overlay"))?;
    let out = PathBuf::from(o.value("out").context("--out DIR")?);
    let games: Vec<PathBuf> = o.positional.iter().map(PathBuf::from).collect();
    if games.is_empty() {
        bail!("c2-pc combine GAME_DIR... --base GAME --overlay ME --out DIR");
    }
    let mods: Vec<PathBuf> = o
        .values("mod")
        .into_iter()
        .flat_map(|m| c2_mods::expand_addons(std::path::Path::new(m)))
        .collect();
    let balance = o.value("balance").map(std::path::Path::new);
    mods_cli::build_combined(
        &bases,
        &games,
        &mods,
        balance,
        ambients(o)?,
        skips(o, games.len())?,
        &out,
    )?;
    println!(
        "\nWritten to {}. Play: c2-pc play \"{}\"",
        out.display(),
        out.display()
    );
    Ok(())
}

// `mod estimate` reads a built game: no --base.
pub(super) fn estimate(o: &Opts) -> Result<()> {
    let game = o
        .positional
        .get(1)
        .context("mod estimate needs the built game's folder")?;
    let hunts = o.value("hunts").map(str::parse).transpose()?.unwrap_or(200);
    crate::species_estimate::run(std::path::Path::new(game), hunts)
}

// `mod species` reads game folders only: no --base.
pub(super) fn species(o: &Opts) -> Result<()> {
    let mods = o.values("mod");
    if !mods.is_empty() {
        return crate::species_cli::report_build(
            &mods_cli::bases(o.value("base"), &o.values("overlay"))?,
            &mods.into_iter().map(PathBuf::from).collect::<Vec<_>>(),
        );
    }
    crate::species_cli::report(
        &o.positional[1..],
        o.value("combined").map(std::path::Path::new),
    )
}

pub(super) fn mod_tool(o: &Opts) -> Result<()> {
    mods_cli::run(
        &o.positional,
        mods_cli::bases(o.value("base"), &o.values("overlay"))?,
        o.value("out"),
        o.has("write"),
    )
}

// `recipe preview`: the registry a build would make, no game written.
pub(super) fn recipe_preview(o: &Opts) -> Result<()> {
    let text = o
        .positional
        .get(1)
        .map(PathBuf::from)
        .context("recipe preview needs the recipe's file")?;
    let recipe_path = o
        .value("recipe-path")
        .map_or_else(|| text.clone(), PathBuf::from);
    let out = PathBuf::from(o.value("out").context("--out DIR is required")?);
    let bases = mods_cli::bases(o.value("base"), &o.values("overlay"))?;
    let r = c2_mods::recipe::Recipe::parse(&std::fs::read_to_string(&text)?)?;
    let mods: Vec<PathBuf> = o.values("mods").into_iter().map(PathBuf::from).collect();
    let dirs = mods_cli::mods_dirs(&r, &mods)?;
    let accept = accepted_overlays(o);
    crate::preview_cli::run(&text, &recipe_path, &bases, &dirs, &accept, &out)
}

pub(super) fn recipe(o: &Opts) -> Result<()> {
    if o.value("balance").is_some() {
        bail!(
            "`recipe` does not apply a balance file; use `c2-pc play --balance FILE` \
         or `c2-cook --balance FILE`"
        );
    }
    let a = mods_cli::RecipeArgs {
        bases: mods_cli::bases(o.value("base"), &o.values("overlay"))?,
        mods: o.values("mods").into_iter().map(PathBuf::from).collect(),
        out: o.value("out"),
        id: o.value("id"),
        name: o.value("name"),
        base_id: o.value("base-id"),
        standalones: o
            .values("standalone")
            .into_iter()
            .map(PathBuf::from)
            .collect(),
        accept_base: o.has("accept-base"),
        accept_overlays: accepted_overlays(o),
        classic: o.has("classic"),
        species: mods_cli::species_mode(
            o.has("species-registry"),
            o.has("species-registry-active"),
            o.has("no-species-registry"),
        ),
    };
    mods_cli::run_recipe(&o.positional, &a)
}
