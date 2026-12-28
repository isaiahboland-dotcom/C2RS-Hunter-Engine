//! Argument parsing and the option helpers the commands share.

use anyhow::{bail, Context, Result};
use c2_core::area::TimeOfDay;

/// Flags followed by a value (`--flag VALUE`).
const VALUE_FLAGS: &[&str] = &[
    "fire-mode",
    "layer",
    "click",
    "anim",
    "time",
    "yaw",
    "shot",
    "bench",
    "rt-tier",
    "pass",
    "maps",
    "seconds",
    "cam",
    "view",
    "foliage",
    "sim",
    "seed",
    "ship",
    "die",
    "weapon",
    "target",
    "fire",
    "dive",
    "screen",
    "player",
    "script",
    "message",
    "mod",
    "base",
    "out",
    "digest",
    "data",
    "recipe",
    "mods",
    "id",
    "name",
    "overlay",
    "standalone",
    "base-id",
    "ambients",
    "skip",
    "balance",
    "menu-art",
    "save-instance",
    "survival",
    "survival-waves",
    "max-picks",
    "pc-menu-advisory",
    // c2-pc mod species --combined BUILT_GAME_DIR.
    "combined",
    // c2-pc regress (started by c2-regress run).
    "scenario",
    "game-id",
    "game",
    "size",
    "inject",
    "manifest",
    "baseline",
    "limit",
    "hunts",
    "recipe-path",
    "accept-overlay",
    // Older launchers' survival choices (read and ignored: survival is
    // always Classic / Modded now).
    "survival-modes",
    "mobile-survival",
    // Lua script mods (the `lua` feature) and `script-test`.
    "script-mod",
    "timeout",
    // Multiplayer launch flags (`--mp-host`, `--mp-join`, `--mp-observe`).
    "mp-join",
    "mp-observe",
    "mp-name",
    "mp-port",
    "mp-session",
    "mp-password",
    "mp-bind",
];

pub(super) struct Opts {
    pub(super) positional: Vec<String>,
    pub(super) flags: Vec<(String, Option<String>)>,
}

impl Opts {
    pub(super) fn parse(args: impl Iterator<Item = String>) -> Self {
        let mut o = Opts {
            positional: Vec::new(),
            flags: Vec::new(),
        };
        let mut it = args.peekable();
        while let Some(a) = it.next() {
            if let Some(f) = a.strip_prefix("--") {
                let takes_value = VALUE_FLAGS.contains(&f);
                let v = if takes_value { it.next() } else { None };
                o.flags.push((f.to_string(), v));
            } else {
                o.positional.push(a);
            }
        }
        o
    }

    pub(super) fn has(&self, f: &str) -> bool {
        self.flags.iter().any(|(k, _)| k == f)
    }

    /// Every value of a repeatable flag.
    pub(super) fn values(&self, f: &str) -> Vec<&str> {
        self.flags
            .iter()
            .filter(|(k, _)| k == f)
            .filter_map(|(_, v)| v.as_deref())
            .collect()
    }

    pub(super) fn value(&self, f: &str) -> Option<&str> {
        self.flags
            .iter()
            .find(|(k, _)| k == f)
            .and_then(|(_, v)| v.as_deref())
    }

    pub(super) fn num<T: std::str::FromStr>(&self, f: &str, default: T) -> Result<T> {
        match self.value(f) {
            None => Ok(default),
            Some(v) => v
                .parse()
                .map_err(|_| anyhow::anyhow!("--{f}: invalid value {v:?}")),
        }
    }
}

/// `--accept-overlay ID` (repeatable): the pinned overlays used although
/// they differ.
pub(super) fn accepted_overlays(o: &Opts) -> Vec<String> {
    o.values("accept-overlay")
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// `--ambients tied|random`: where standalones' ambient animals live.
pub(super) fn ambients(o: &Opts) -> Result<c2_mods::standalone::Ambients> {
    use c2_mods::standalone::Ambients;
    Ok(match o.value("ambients") {
        None | Some("tied") => Ambients::Tied,
        Some("random") => Ambients::Random,
        Some(v) => bail!("--ambients tied|random, not {v:?}"),
    })
}

/// `--skip N=area2,dino1,weapon3` (repeatable): what of the `N`th
/// `--standalone` (from 1) is left out.
pub(super) fn skips(o: &Opts, games: usize) -> Result<Vec<c2_mods::standalone::Skip>> {
    let mut out = vec![c2_mods::standalone::Skip::default(); games];
    for v in o.values("skip") {
        let (n, what) = v.split_once('=').context("--skip N=area2,dino1,weapon3")?;
        let slot = n
            .trim()
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .and_then(|i| out.get_mut(i))
            .with_context(|| format!("--skip: no --standalone number {n}"))?;
        *slot =
            c2_mods::standalone::Skip::parse(what).map_err(|e| anyhow::anyhow!("--skip: {e}"))?;
    }
    Ok(out)
}

pub(super) fn time_of_day(o: &Opts) -> TimeOfDay {
    if o.has("night") {
        TimeOfDay::Night
    } else if o.has("dusk") {
        TimeOfDay::Dusk
    } else {
        TimeOfDay::Day
    }
}
