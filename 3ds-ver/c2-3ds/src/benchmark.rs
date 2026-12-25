//! The benchmark install: the builder puts a `benchmark.txt` beside the
//! packs, and the app then offers to play by itself the fixed observer
//! scenes of `bench_plan.rs` and the survival and hunt runs of
//! `bench_modes.rs` (`bench_run.rs` plays one), writing frame times to
//! `benchmark/runNNN.csv`. The runs take nothing from the player's settings
//! or saves and write neither.

use std::io::Write;
use std::path::PathBuf;

use anyhow::{Context, Result};
use c2_vfs::Vfs;
use ctru::prelude::KeyPad;

use crate::bench_modes::{self, Build, Memory, Modes, Source};
use crate::bench_plan as plan;
use crate::bench_run::{self, Run};
use crate::budget::HUNTABLE_LIMIT;
use crate::draw2d::{Canvas, WHITE};
use crate::gpu::Gpu;
use crate::hunt::{PackInfo, SURVIVAL_MAX};
use crate::menu::MAX_PICKS;
use crate::settings::AMBIENT_CAP;
use crate::{dir, ui, Io};

const GOLD: [u8; 4] = [240, 200, 70, 255];

/// The `perf_ab.rs` settings each scene is played with, in order: the
/// suffix its rows' scene names get, `fast_frame_flush`,
/// `split_animal_buffers`.
const VARIANTS: [(&str, bool, bool); 2] = [("", false, false), ("+both", true, true)];

/// Whether this install was built as a benchmark.
pub fn requested() -> bool {
    std::path::Path::new(&format!("{}/benchmark.txt", dir())).is_file()
}

pub enum Choice {
    Run(Modes),
    Play,
    Quit,
}

/// A page of centred lines on the top screen until one of `keys`.
fn page(vfs: &Vfs, gpu: &mut Gpu, io: &mut Io, lines: &[String], keys: KeyPad) -> Option<KeyPad> {
    let mut c = Canvas::new(ui::load(vfs, "C2RS/FONT.TX"));
    while io.apt.main_loop() && !io.quit() {
        let (held, down) = io.keys();
        if down.intersects(keys) {
            return Some(down);
        }
        c.new_frame();
        gpu.begin([0, 0, 0]);
        gpu.begin_2d(None);
        c.text_c(
            gpu,
            200.0,
            16.0,
            2.0,
            GOLD,
            c2_core::text::tr(c2_core::text::Key::OtherBenchmark),
        );
        // A long summary's lines sit closer.
        let step = (190.0 / lines.len().max(1) as f32).min(14.0);
        for (k, line) in lines.iter().enumerate() {
            c.text_c(gpu, 200.0, 44.0 + step * k as f32, 1.0, WHITE, line);
        }
        gpu.begin_2d(Some([0, 0, 0]));
        gpu.end();
        io.screenshot(held, down);
        io.frame += 1;
    }
    None
}

pub fn offer(vfs: &Vfs, gpu: &mut Gpu, io: &mut Io) -> Choice {
    let lines = [
        c2_core::text::tr(c2_core::text::Key::OtherBenchIntro1).into(),
        c2_core::text::tr(c2_core::text::Key::OtherBenchIntro2).into(),
        c2_core::text::tr(c2_core::text::Key::OtherBenchIntro3).into(),
        c2_core::text::tr(c2_core::text::Key::OtherBenchIntro4).into(),
        c2_core::text::tr(c2_core::text::Key::OtherBenchIntro5).into(),
        String::new(),
        c2_core::text::tr(c2_core::text::Key::OtherBenchRunAll).into(),
        c2_core::text::tr(c2_core::text::Key::OtherBenchKeys1).into(),
        c2_core::text::tr(c2_core::text::Key::OtherBenchKeys2).into(),
    ];
    let keys = KeyPad::A | KeyPad::B | KeyPad::X | KeyPad::Y | KeyPad::START;
    let run = |observer, play| Choice::Run(Modes { observer, play });
    match page(vfs, gpu, io, &lines, keys) {
        Some(k) if k.contains(KeyPad::A) => run(true, true),
        Some(k) if k.contains(KeyPad::X) => run(true, false),
        Some(k) if k.contains(KeyPad::Y) => run(false, true),
        Some(k) if k.contains(KeyPad::B) => Choice::Play,
        _ => Choice::Quit,
    }
}

fn console_name() -> &'static str {
    let mut new = false;
    if unsafe { ctru_sys::APT_CheckNew3DS(&mut new) } >= 0 && new {
        c2_core::text::tr(c2_core::text::Key::OtherModelNew3ds)
    } else {
        c2_core::text::tr(c2_core::text::Key::OtherModelOld3ds)
    }
}

/// A new `benchmark/runNNN.csv`, so no run replaces another.
fn results_file() -> Result<PathBuf> {
    let folder = PathBuf::from(format!("{}/benchmark", dir()));
    std::fs::create_dir_all(&folder).context("making the benchmark folder")?;
    (1..1000)
        .map(|n| folder.join(format!("run{n:03}.csv")))
        .find(|p| !p.exists())
        .context("the benchmark folder is full")
}

fn append(path: &std::path::Path, text: &str) -> Result<()> {
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .with_context(|| format!("writing {}", path.display()))
}

/// The runs `modes` asks for, in order. The hunt ladder comes last: its
/// biggest step is the likeliest to run out of memory.
fn runs(modes: Modes) -> Vec<Run> {
    let mut v = Vec::new();
    if modes.observer {
        v.extend(plan::SCENES.iter().map(|&s| Run::Observer(s)));
    }
    if modes.play {
        v.extend([
            Run::Survival { full: false },
            Run::Survival { full: true },
            Run::Hunt(None),
        ]);
        v.extend(
            bench_modes::ladder(HUNTABLE_LIMIT)
                .iter()
                .map(|&n| Run::Hunt(Some(n))),
        );
    }
    v
}

/// How close below the true size the largest heap block is found.
const LARGEST_STEP: usize = 16 * 1024;

/// Memory as it stands, at a scene boundary. Never call it inside a timed
/// frame: with `bench-largest-block`, finding the largest block allocates
/// and frees to search.
fn memory() -> Memory {
    let used = unsafe { crate::mallinfo() }.uordblks;
    let free = (unsafe { crate::__ctru_heap_size } as usize).saturating_sub(used);
    // `cfg!`, not `#[cfg]`: both builds type-check the search.
    let largest = cfg!(feature = "bench-largest-block").then(|| {
        bench_modes::largest(free, LARGEST_STEP, |size| {
            // The C allocator: a refusal is a null pointer, not the
            // out-of-memory screen. `black_box` keeps the unused allocation
            // from being optimised away.
            let block = std::hint::black_box(unsafe { libc::malloc(size) });
            let fits = !block.is_null();
            unsafe { libc::free(block) };
            fits
        })
    });
    Memory {
        heap_used: used,
        heap_free: free,
        heap_largest: largest,
        linear_free: unsafe { ctru_sys::linearSpaceFree() } as usize,
    }
}

/// The results file's lines before its rows: the shared header with the
/// 3DS's columns, then what this run is.
fn preamble(info: &PackInfo, source: &Source, build: &Build) -> String {
    let header = plan::header_numbered(
        bench_modes::NUMBER,
        env!("CARGO_PKG_VERSION"),
        console_name(),
        &info.target,
    );
    let mut lines = header.lines();
    let first = lines.next().unwrap_or_default();
    let columns = lines.next().unwrap_or_default();
    format!(
        "{first}\n\
         {source}\
         {build}\
         # invincible: yes in survival and hunt runs (the player cannot die; animals notice \
         and attack as in play); observers are never harmed\n\
         # limits: {MAX_PICKS} animals, {MAX_PICKS} weapons, ambient {AMBIENT_CAP}, \
         picked animals {HUNTABLE_LIMIT}, survival wave {SURVIVAL_MAX}\n\
         # A/B: each scene twice: as released, then \"+both\" with fast_frame_flush \
         and split_animal_buffers (perf_ab.rs)\n\
         {columns}{extra}\n",
        source = source.line(),
        build = build.lines(),
        extra = bench_modes::COLUMNS,
    )
}

/// Runs what `modes` asks for, saving each run as it ends, then shows the
/// frame rates. START stops it.
pub fn run(vfs: &Vfs, info: &PackInfo, modes: Modes, gpu: &mut Gpu, io: &mut Io) -> Result<()> {
    let path = results_file()?;
    // The pack's locks and survival budget, as in play.
    crate::instance_rules::load(vfs);
    let marker = std::fs::read_to_string(format!("{}/benchmark.txt", dir())).unwrap_or_default();
    let pack_info = vfs.read("C2RS/INFO.TXT").unwrap_or_default();
    let pack_info = String::from_utf8_lossy(&pack_info);
    let source = Source::read(&marker, &pack_info);
    let build = Build::read(
        env!("C2_BUILD_COMMIT"),
        env!("C2_BUILD_TREE"),
        &marker,
        &pack_info,
    );
    append(&path, &preamble(info, &source, &build))?;
    let mut summary = vec![format!("{:<14} {:>6} {:>6}", "fps", "off", "both")];
    let list = runs(modes);
    let total = list.len() * VARIANTS.len();
    let mut ladder_ended = false;
    'scenes: for (n, &what) in list.iter().enumerate() {
        if ladder_ended && matches!(what, Run::Hunt(Some(_))) {
            append(
                &path,
                &format!("# {} not run: the ladder had stopped\n", what.name()),
            )?;
            continue;
        }
        let mut line = format!("{:<14}", what.name());
        for (k, &(suffix, flush, split)) in VARIANTS.iter().enumerate() {
            crate::perf_ab::set(flush, split);
            let name = format!("{}{suffix}", what.name());
            let title = format!("{name} ({}/{total})", n * VARIANTS.len() + k + 1);
            // Written before the load, so a run that dies in it leaves what
            // was free.
            append(&path, &memory().line(&name, "start"))?;
            let mut loaded = || append(&path, &memory().line(&name, "loaded"));
            match bench_run::measure(vfs, info, what, &title, &mut loaded, gpu, io) {
                Ok(Some(m)) => {
                    let f = m.figures;
                    if let (0, Some((animals, weapons))) = (k, m.picks) {
                        append(
                            &path,
                            &format!("# {name}: picked {animals} animals, {weapons} weapons\n"),
                        )?;
                    }
                    if let (0, Run::Hunt(Some(asked))) = (k, what) {
                        if f.placed < asked {
                            ladder_ended = true;
                            append(
                                &path,
                                &format!(
                                    "# ladder stops at {name}: asked {asked}, {} placed \
                                     (the plan allows {} picked)\n",
                                    f.placed,
                                    f.planned.unwrap_or_default()
                                ),
                            )?;
                        }
                    }
                    let rows = plan::rows(&name, &m.samples, m.animals, m.state);
                    let columns = f.columns(what.mode(), &source);
                    append(&path, &bench_modes::with_columns(&rows, &columns))?;
                    let t = plan::stats(&m.samples[0]);
                    line.push_str(&format!(" {:6.1}", 1000.0 / t.mean.max(1e-3)));
                }
                Ok(None) => {
                    append(&path, "# stopped before the end\n")?;
                    summary.push(line);
                    summary.push(c2_core::text::tr(c2_core::text::Key::OtherStopped).into());
                    break 'scenes;
                }
                // A pack without the area, say: the others still count.
                Err(e) => {
                    append(&path, &format!("# {name} skipped: {e:#}\n"))?;
                    line.push_str(&format!(" {:>6}", "-"));
                }
            }
        }
        summary.push(line);
    }
    crate::perf_ab::set(false, false);
    summary.push(c2_core::text::trf(
        c2_core::text::Key::OtherBenchSaved,
        &[&path.display()],
    ));
    summary.push(c2_core::text::tr(c2_core::text::Key::OtherBenchStartQuit).into());
    page(vfs, gpu, io, &summary, KeyPad::START);
    Ok(())
}
