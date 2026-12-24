//! The 3DS benchmark's survival and hunt runs, beyond the observer scenes
//! it shares with the Wii U (`c2_core::bench_plan`): the scripted player,
//! the animal ladder, the source the pack came from and the results file's
//! own columns. No console code here: `c2-cook`'s tests build this file too.

use crate::pack_info::kv;

/// The 3DS workload's number, in the results file's first line. The
/// observer scenes are the shared ones; 2 added survival and hunt runs and
/// the columns below.
pub const NUMBER: u32 = 2;

/// The columns a 3DS row has after the shared ones.
pub const COLUMNS: &str =
    ",mode,invincible,source,requested,placed,planned,skins,secrets,secrets_dropped,ambient,\
     ambient_dropped,wave";

/// The area the hunt runs use (a pack without it: its first).
pub const HUNT_AREA: &str = "AREA1";

/// What the benchmark plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Modes {
    pub observer: bool,
    /// Survival and hunt runs.
    pub play: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Observer,
    Hunt,
    Survival,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Observer => "observer",
            Mode::Hunt => "hunt",
            Mode::Survival => "survival",
        }
    }

    /// Survival and hunt runs cannot end with the player's death; an
    /// observer is never harmed to begin with.
    pub fn invincible(self) -> bool {
        self != Mode::Observer
    }
}

/// The hunt ladder's animal counts, up to the planner's limit on picked
/// animals: an eighth, a quarter, half and all of it.
pub fn ladder(limit: usize) -> [usize; 4] {
    [limit / 8, limit / 4, limit / 2, limit]
}

/// Where the pack on the card came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// The pack's name; `None`: a game folder, cooked by the builder.
    pub pack: Option<String>,
    /// That game's name: the instance's id, or for a game folder cooked on
    /// the command line `vanilla` (the original) or the folder's name.
    pub game: String,
}

impl Source {
    /// From the builder's `benchmark.txt` (`source = vanilla`, `game` or
    /// `pack`, the last two with `name = ...`) and the pack's `INFO.TXT`, whose own `name` wins when it has one.
    pub fn read(marker: &str, info: &str) -> Self {
        let marker = kv(marker);
        let source = marker.get("source").map(String::as_str);
        let game = match (source, marker.get("name")) {
            (Some("game"), Some(name)) => clean(name),
            _ => "vanilla".into(),
        };
        let pack = (source == Some("pack")).then(|| {
            let name = kv(info).remove("name");
            let name = name.or_else(|| marker.get("name").cloned());
            clean(&name.unwrap_or_default())
        });
        Self { pack, game }
    }

    pub fn label(&self) -> &str {
        match self.pack {
            Some(_) => "pack",
            None => &self.game,
        }
    }

    pub fn line(&self) -> String {
        match &self.pack {
            Some(name) => format!("# source: pack \"{name}\"\n"),
            None => format!("# source: {}\n", self.game),
        }
    }
}

/// A pack's name as a results file can hold it: the last part of any path,
/// without commas, quotes or control characters.
fn clean(name: &str) -> String {
    let last = name.rsplit(['/', '\\', ':']).next().unwrap_or_default();
    let kept: String = last
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, ',' | '"'))
        .collect();
    match kept.trim() {
        "" => "unnamed".into(),
        k => k.into(),
    }
}

/// What produced a results file, for its header. A value nothing recorded
/// is `-`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Build {
    /// The app's commit (short hash), from its own build.
    pub commit: String,
    /// `clean` or `dirty`: the tree the app was built from.
    pub tree: String,
    /// The `.3dsx` and pack checksums, from the builder's `benchmark.txt`.
    pub app_sha256: String,
    pub pack_sha256: String,
    /// The hunter's model texture size, from the pack's `INFO.TXT`.
    pub model_tex: String,
    /// The dinosaurs' skin size. The cooker writes `dino_tex` only where it
    /// differs from `model_tex`, so its absence means the same size.
    pub dino_tex: String,
}

impl Build {
    pub fn read(commit: &str, tree: &str, marker: &str, info: &str) -> Self {
        let marker = kv(marker);
        let sha256 = |key: &str| {
            let v = marker.get(key).map(String::as_str);
            known(v.filter(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit())))
        };
        let mut info = kv(info);
        let model_tex = info.remove("model_tex");
        let dino_tex = info.remove("dino_tex").or_else(|| model_tex.clone());
        let size = |v: Option<String>| known(v.as_deref().filter(|v| v.parse::<u32>().is_ok()));
        Self {
            commit: known(Some(commit)),
            tree: known(Some(tree)),
            app_sha256: sha256("app_sha256"),
            pack_sha256: sha256("pack_sha256"),
            model_tex: size(model_tex),
            dino_tex: size(dino_tex),
        }
    }

    pub fn lines(&self) -> String {
        format!(
            "# build: commit {}, tree {}\n\
             # 3dsx sha256: {}\n\
             # pack sha256: {}\n\
             # model_tex: {}\n\
             # dino_tex: {}\n",
            self.commit,
            self.tree,
            self.app_sha256,
            self.pack_sha256,
            self.model_tex,
            self.dino_tex
        )
    }
}

fn known(value: Option<&str>) -> String {
    value.filter(|v| !v.is_empty()).unwrap_or("-").into()
}

/// The console's memory at a scene boundary, in bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Memory {
    pub heap_used: usize,
    pub heap_free: usize,
    /// The largest single block the heap could still hand out; `None`: not
    /// searched for (the build lacks `bench-largest-block`).
    pub heap_largest: Option<usize>,
    pub linear_free: usize,
}

impl Memory {
    /// The results file's line, `at` naming the boundary.
    pub fn line(&self, scene: &str, at: &str) -> String {
        let largest = self
            .heap_largest
            .map_or("-".into(), |b| (b / 1024).to_string());
        format!(
            "# mem {scene} {at}: heap_used_kib={} heap_free_kib={} heap_largest_kib={largest} \
             linear_free_kib={}\n",
            self.heap_used / 1024,
            self.heap_free / 1024,
            self.linear_free / 1024,
        )
    }
}

/// The largest size up to `limit` that `fits`, to within `step` below it.
pub fn largest(limit: usize, step: usize, mut fits: impl FnMut(usize) -> bool) -> usize {
    let (mut low, mut high) = (0, limit);
    while high - low > step {
        let mid = low + (high - low).div_ceil(2);
        if fits(mid) {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    low
}

/// What a run had on the map: the plan's figures and the herd's. `None`:
/// not applicable (no plan, say).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Figures {
    /// The ladder step's animal count.
    pub requested: Option<usize>,
    /// Main-population animals on the map as measuring starts.
    pub placed: usize,
    /// The most picked animals the plan allows.
    pub planned: Option<usize>,
    /// Picked characters loaded (a pick's skins each count).
    pub skins: usize,
    pub secrets: Option<usize>,
    pub secrets_dropped: Option<usize>,
    pub ambient: Option<usize>,
    pub ambient_dropped: Option<usize>,
    /// The survival wave reached.
    pub wave: Option<u32>,
}

impl Figures {
    /// The row's values for [`COLUMNS`].
    pub fn columns(&self, mode: Mode, source: &Source) -> String {
        let n = |v: Option<usize>| v.map_or("-".into(), |v| v.to_string());
        format!(
            ",{},{},{},{},{},{},{},{},{},{},{},{}",
            mode.name(),
            u8::from(mode.invincible()),
            source.label(),
            n(self.requested),
            self.placed,
            n(self.planned),
            self.skins,
            n(self.secrets),
            n(self.secrets_dropped),
            n(self.ambient),
            n(self.ambient_dropped),
            self.wave.map_or("-".into(), |w| w.to_string()),
        )
    }
}

/// `rows` with `columns` at the end of every line.
pub fn with_columns(rows: &str, columns: &str) -> String {
    rows.lines().map(|l| format!("{l}{columns}\n")).collect()
}

/// What the scripted player does in one frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Act {
    /// Walk forward.
    pub walk: bool,
    /// Turn right, with nothing to aim at.
    pub turn: bool,
    /// Take out the first weapon.
    pub draw: bool,
    pub next_weapon: bool,
    pub fire: bool,
    pub binoculars: bool,
    pub call: bool,
    /// Refill the ammunition.
    pub resupply: bool,
}

/// The player's frame `frame` of a run: the same every run. It walks and
/// stops in turn, shoots in bursts, goes round its weapons, looks through
/// the binoculars once and calls now and then.
pub fn act(frame: u32) -> Act {
    let cycle = frame % 200;
    Act {
        walk: cycle < 140,
        turn: true,
        draw: frame == 2,
        next_weapon: frame % 160 == 150,
        fire: frame >= 30 && frame % 30 < 6,
        binoculars: frame == 300 || frame == 340,
        call: frame % 120 == 60,
        resupply: frame.is_multiple_of(150),
    }
}

/// The view angles (the hunter's `alpha`, `beta`) from `eye` to `at`:
/// forward is (sin alpha, -cos alpha) on the ground, and a positive beta
/// looks down.
pub fn aim(eye: [f32; 3], at: [f32; 3]) -> (f32, f32) {
    let (dx, dy, dz) = (at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]);
    let alpha = dx.atan2(-dz).rem_euclid(std::f32::consts::TAU);
    (alpha, -dy.atan2(dx.hypot(dz)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ladder_ends_at_the_limit() {
        assert_eq!(ladder(256), [32, 64, 128, 256]);
    }

    #[test]
    fn a_source_is_the_marker_then_the_packs_own_name() {
        let vanilla = Source::read("c2rs benchmark install\nsource = vanilla\n", "name = X");
        assert_eq!(
            (vanilla.label(), vanilla.line().as_str()),
            ("vanilla", "# source: vanilla\n")
        );
        assert_eq!(
            Source::read("c2rs benchmark install\n", "").label(),
            "vanilla"
        );
        let marker = "source = pack\nname = modded\n";
        assert_eq!(Source::read(marker, "").pack.as_deref(), Some("modded"));
        assert_eq!(
            Source::read(marker, "name = Big, \"Pack\"").pack.as_deref(),
            Some("Big Pack")
        );
        assert_eq!(
            Source::read("source = pack\nname = /a/b/c\n", "")
                .pack
                .as_deref(),
            Some("c")
        );
    }

    #[test]
    fn a_games_name_reaches_the_header_and_the_rows() {
        let source = Source::read("c2rs benchmark install\nsource = game\nname = jphl\n", "");
        assert_eq!(source.line(), "# source: jphl\n");
        let columns = Figures::default().columns(Mode::Observer, &source);
        assert_eq!(columns.split(',').nth(3), Some("jphl"));
    }

    #[test]
    fn a_build_is_read_from_the_marker_and_the_pack() {
        let (app, pack) = ("a1".repeat(32), "B2".repeat(32));
        let marker = format!(
            "c2rs benchmark install\nsource = game\nname = jphl\n\
             app_sha256 = {app}\npack_sha256 = {pack}\n"
        );
        let build = Build::read("7085c3eb", "dirty", &marker, "model_tex = 64\n");
        assert_eq!(
            build.lines(),
            format!(
                "# build: commit 7085c3eb, tree dirty\n# 3dsx sha256: {app}\n\
                 # pack sha256: {pack}\n# model_tex: 64\n# dino_tex: 64\n"
            )
        );
        assert_eq!(Source::read(&marker, "").label(), "jphl");
    }

    #[test]
    fn a_header_records_the_dinosaur_skin_size_when_it_differs() {
        let info = "model_tex = 64\ndino_tex = 128\n";
        let build = Build::read("432de42a", "clean", "", info);
        assert_eq!(
            (build.model_tex.as_str(), build.dino_tex.as_str()),
            ("64", "128")
        );
        assert!(build
            .lines()
            .ends_with("# model_tex: 64\n# dino_tex: 128\n"));
    }

    #[test]
    fn an_old_marker_and_pack_still_make_a_header() {
        let build = Build::read("", "", "c2rs benchmark install\nsource = vanilla\n", "");
        assert_eq!(
            build.lines(),
            "# build: commit -, tree -\n# 3dsx sha256: -\n# pack sha256: -\n\
             # model_tex: -\n# dino_tex: -\n"
        );
        let bad = Build::read(
            "a",
            "clean",
            "app_sha256 = /a/path\npack_sha256 = 12\n",
            "model_tex = x",
        );
        assert_eq!(
            (bad.app_sha256, bad.pack_sha256, bad.model_tex, bad.dino_tex),
            ("-".into(), "-".into(), "-".into(), "-".into())
        );
    }

    #[test]
    fn a_memory_line_is_in_kib() {
        let memory = Memory {
            heap_used: 2048,
            heap_free: 4096,
            heap_largest: Some(1024),
            linear_free: 8192,
        };
        assert_eq!(
            memory.line("hunt-32", "loaded"),
            "# mem hunt-32 loaded: heap_used_kib=2 heap_free_kib=4 heap_largest_kib=1 \
             linear_free_kib=8\n"
        );
    }

    #[test]
    fn a_memory_line_without_the_search_shows_a_dash() {
        let memory = Memory {
            heap_used: 2048,
            heap_free: 4096,
            heap_largest: None,
            linear_free: 8192,
        };
        assert_eq!(
            memory.line("hunt-32", "start"),
            "# mem hunt-32 start: heap_used_kib=2 heap_free_kib=4 heap_largest_kib=- \
             linear_free_kib=8\n"
        );
    }

    #[test]
    fn the_largest_block_is_found_from_below() {
        for most in [0, 1, 999, 70_000, 100_000] {
            let found = largest(100_000, 64, |n| n <= most);
            assert!(found <= most && most - found <= 64, "{most}: {found}");
        }
    }

    #[test]
    fn rows_keep_their_columns_and_gain_the_new_ones() {
        let figures = Figures {
            requested: Some(64),
            placed: 14,
            planned: Some(14),
            skins: 3,
            ..Figures::default()
        };
        let vanilla = Source::read("", "");
        let columns = figures.columns(Mode::Hunt, &vanilla);
        assert_eq!(columns, ",hunt,1,vanilla,64,14,14,3,-,-,-,-,-");
        assert_eq!(columns.split(',').count(), COLUMNS.split(',').count());
        assert_eq!(with_columns("a,b\nc,d\n", ",e"), "a,b,e\nc,d,e\n");
        assert!(!Mode::Observer.invincible() && Mode::Survival.invincible());
    }

    #[test]
    fn aiming_looks_at_the_target() {
        let (a, b) = aim([0.0, 0.0, 0.0], [100.0, 0.0, 0.0]);
        assert!((a - std::f32::consts::FRAC_PI_2).abs() < 1e-4 && b.abs() < 1e-4);
        let (a, b) = aim([0.0, 100.0, 0.0], [0.0, 0.0, -100.0]);
        assert!(a.abs() < 1e-4 && (b - std::f32::consts::FRAC_PI_4).abs() < 1e-4);
    }

    #[test]
    fn the_player_draws_once_and_shoots() {
        assert_eq!((0..600).filter(|&f| act(f).draw).count(), 1);
        assert!((0..600).any(|f| act(f).fire) && (0..600).any(|f| !act(f).walk));
    }
}
