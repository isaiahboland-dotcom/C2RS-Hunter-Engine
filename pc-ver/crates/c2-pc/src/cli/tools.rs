//! The checking and measuring commands: menu parity, area layers, reviews,
//! the benchmark, script tests and regression runs.

use super::args::Opts;
#[cfg(feature = "lua")]
use super::game::game_dir;
use crate::save;
use anyhow::{bail, Context, Result};
use std::path::PathBuf;

pub(super) fn menu_parity(o: &Opts) -> Result<()> {
    let game = o
        .positional
        .first()
        .context("c2-pc menu-parity <GAME_DIR> --data DIR [--out FILE.json]")?;
    // The hunt starts store the hunter's save: never the player's own.
    let data = o
        .value("data")
        .context("--data DIR: a scratch folder for the hunter's save and settings")?;
    std::fs::create_dir_all(data)?;
    let _ = save::DATA_DIR.set(PathBuf::from(data));
    crate::menu::run_parity(
        std::path::Path::new(game),
        o.value("out").map(std::path::Path::new),
    )
}

pub(super) fn area_layers(o: &Opts) -> Result<()> {
    let base = o
        .positional
        .first()
        .with_context(|| format!("usage: {}", crate::area_layers::USAGE))?;
    let out = o.value("out").context("--out DIR")?;
    crate::area_layers::run(base, &o.values("layer"), out)
}

pub(super) fn scene_review(o: &Opts) -> Result<()> {
    crate::scene_review::run(
        std::path::Path::new(
            o.value("manifest")
                .context("scene-review needs --manifest")?,
        ),
        std::path::Path::new(o.value("out").context("scene-review needs --out")?),
    )
}

pub(super) fn texture_review(o: &Opts) -> Result<()> {
    crate::texture_review::run(
        std::path::Path::new(
            o.value("manifest")
                .context("texture-review needs --manifest FILE")?,
        ),
        std::path::Path::new(
            o.value("out")
                .context("texture-review needs --out NEW_DIR")?,
        ),
        o.value("baseline").map(std::path::Path::new),
        o.value("limit").map(str::parse).transpose()?,
        o.has("keep-models"),
    )
}

pub(super) fn benchmark(o: &Opts) -> Result<()> {
    let game = o
    .positional
    .first()
    .context("c2-pc benchmark <GAME_DIR> [--pass fast|full] [--maps 1,3,5] [--seconds N] [--shots-only] [--window] [--out DIR] [--size WxH]")?;
    crate::benchmark::cli::run(crate::benchmark::cli::Args {
        game_dir: PathBuf::from(game),
        pass: match o.value("pass").unwrap_or("full") {
            "fast" => crate::benchmark::Pass::Fast,
            "full" => crate::benchmark::Pass::Full,
            v => bail!("--pass fast|full, not {v:?}"),
        },
        areas: o
            .value("maps")
            .map(crate::benchmark::cli::parse_maps)
            .transpose()?,
        seconds: o
            .value("seconds")
            .map(str::parse)
            .transpose()
            .context("--seconds N")?,
        shots_only: o.has("shots-only"),
        out: o.value("out").map(PathBuf::from),
        size: crate::regress::size(o.value("size").unwrap_or("1280x720"))?,
        window: o.has("window"),
    })
}

/// `c2-pc script-test <TEST_DIR> <GAME_DIR> [--hunt]`.
pub(super) fn script_test(o: &Opts) -> Result<()> {
    let synthetic = o.has("synthetic");
    let (Some(test), game) = (o.positional.first(), o.positional.get(1)) else {
        bail!("c2-pc script-test <TEST_DIR> <GAME_DIR | --synthetic> [--hunt] [--timeout SECONDS] [--seed N]");
    };
    anyhow::ensure!(
        synthetic != game.is_some(),
        "script-test: give the game's folder or --synthetic, not both or neither"
    );
    #[cfg(feature = "lua")]
    {
        let args = crate::scripts::test_run::Args {
            test: PathBuf::from(test),
            hunt: o.has("hunt"),
            timeout_s: o.num("timeout", 60)?,
            seed: o.num("seed", 1)?,
        };
        let passed = match game {
            None => crate::scripts::test_run::run(&args, crate::scripts::test_run::synthetic_game)?,
            Some(game) => {
                let mut rest = Opts {
                    positional: vec![game.clone()],
                    flags: o.flags.clone(),
                };
                rest.flags.retain(|(k, _)| k != "hunt");
                crate::scripts::test_run::run(&args, || game_dir(&rest, PathBuf::from(game)))?
            }
        };
        anyhow::ensure!(passed, "script test {test} failed");
        Ok(())
    }
    #[cfg(not(feature = "lua"))]
    {
        let _ = (test, game);
        bail!("script-test: this c2-pc was built without Lua (cargo feature `lua`)")
    }
}

pub(super) fn regress(o: &Opts) -> Result<()> {
    let need = |k: &str| o.value(k).with_context(|| format!("regress needs --{k}"));
    crate::regress::run(&crate::regress::Args {
        scenario: need("scenario")?,
        game_id: need("game-id")?,
        game: need("game")?,
        out: need("out")?,
        size: o.value("size").unwrap_or("960x540"),
        inject: o.value("inject"),
    })
}
