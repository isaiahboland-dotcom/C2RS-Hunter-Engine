//! Finding, choosing and opening a pack.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use c2_core::from_pc::{Other, Outcome};
use c2_vfs::{PackBackend, Vfs};
use ctru::prelude::*;

use crate::app_dir::DIR_NOTE;
use crate::hunt::{PackInfo, PACK_OLDEST, PACK_VERSION};
use crate::{dir, get};

/// The packs in [`dir`], or why the folder can't be read.
fn find_packs() -> Result<Vec<PathBuf>, std::io::Error> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("c2pk"))
        })
        .collect();
    v.sort();
    Ok(v)
}

fn pack_name(pack: &Path) -> String {
    pack.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

enum Chosen {
    Pack(PathBuf),
    /// The last row: get one from the PC.
    FromPc,
    Quit,
}

/// With several packs (say `c2rs.c2pk` and `modded.c2pk`), asks which one
/// to play: D-Pad and A on the bottom screen's text console.
fn choose_pack(packs: &[PathBuf], apt: &Apt, hid: &mut Hid, gfx: &Gfx) -> Chosen {
    if let [only] = packs {
        return Chosen::Pack(only.clone());
    }
    let rows = packs.len() + 1;
    let mut at = 0usize;
    let mut drawn = None;
    while apt.main_loop() {
        if drawn != Some(at) {
            // Clear and home (the console understands ANSI codes).
            print!("\x1b[2J\x1b[1;1H");
            println!(
                "{}",
                c2_core::text::trf(c2_core::text::Key::OtherPackPickTitle, &[&dir()])
            );
            for (i, p) in packs.iter().enumerate() {
                let mark = if i == at { '>' } else { ' ' };
                println!(" {mark} {}", pack_name(p));
            }
            let mark = if at == packs.len() { '>' } else { ' ' };
            println!(
                "{}",
                c2_core::text::trf(c2_core::text::Key::OtherPackPickPc, &[&mark])
            );
            println!(
                "{}",
                c2_core::text::tr(c2_core::text::Key::OtherPackPickHelp)
            );
            let start = std::env::args().next().unwrap_or_else(|| "none".into());
            println!("\n(started as {start})");
            drawn = Some(at);
        }
        hid.scan_input();
        let down = hid.keys_down();
        if down.contains(KeyPad::DPAD_UP) {
            at = (at + rows - 1) % rows;
        } else if down.contains(KeyPad::DPAD_DOWN) {
            at = (at + 1) % rows;
        } else if down.contains(KeyPad::A) {
            return packs.get(at).cloned().map_or(Chosen::FromPc, Chosen::Pack);
        } else if down.contains(KeyPad::START) {
            return Chosen::Quit;
        }
        gfx.wait_for_vblank();
    }
    Chosen::Quit
}

pub(crate) fn wait_for_start(apt: &Apt, hid: &mut Hid, gfx: &Gfx) {
    println!(
        "{}",
        c2_core::text::tr(c2_core::text::Key::OtherPressStartQuit)
    );
    while apt.main_loop() {
        hid.scan_input();
        if hid.keys_down().contains(KeyPad::START) {
            break;
        }
        gfx.wait_for_vblank();
    }
}

/// A pack this build can play, opened.
fn open_pack(pack: &Path) -> Result<(Vfs, PackInfo)> {
    let mut vfs = Vfs::new();
    vfs.push(
        "pack",
        Box::new(PackBackend::open(pack).with_context(|| format!("opening {}", pack.display()))?),
    );
    let info = PackInfo::parse(&String::from_utf8_lossy(
        &vfs.read("C2RS/INFO.TXT")
            .context(c2_core::text::tr(c2_core::text::Key::OtherErrNotPack))?,
    ));
    if !(PACK_OLDEST..=PACK_VERSION).contains(&info.pack) {
        anyhow::bail!(
            "{}",
            c2_core::text::trf(
                c2_core::text::Key::OtherErrPackVersion,
                &[&info.pack, &PACK_OLDEST, &PACK_VERSION],
            )
        );
    }
    Ok((vfs, info))
}

/// The pack to play, opened. With none that can be played, offers to get one
/// from the PC. `None`: quit.
pub(crate) fn pick_game(apt: &Apt, hid: &mut Hid, gfx: &Gfx) -> Option<(PathBuf, Vfs, PackInfo)> {
    // A pack picked on the PC screens, to open without asking again.
    let mut picked = None;
    while apt.main_loop() {
        let found = find_packs();
        let packs = found.as_ref().cloned().unwrap_or_default();
        let chosen = match picked.take() {
            Some(p) => Chosen::Pack(p),
            None if packs.is_empty() => Chosen::FromPc,
            None => choose_pack(&packs, apt, hid, gfx),
        };
        let (heading, detail, others) = match chosen {
            Chosen::Quit => return None,
            Chosen::Pack(pack) => match open_pack(&pack) {
                Ok((vfs, info)) => return Some((pack, vfs, info)),
                Err(e) => (
                    c2_core::text::tr(c2_core::text::Key::OtherNoPackTitle),
                    vec![format!("{}: {e:#}", pack_name(&pack))],
                    others(&packs, Some(&pack)),
                ),
            },
            Chosen::FromPc if packs.is_empty() => {
                // Why, for bug reports.
                let mut detail = vec![c2_core::text::trf(
                    c2_core::text::Key::OtherNoPackNone,
                    &[&dir()],
                )];
                if let Err(e) = &found {
                    detail.push(format!(
                        "({e}; {})",
                        DIR_NOTE.get().map_or("", String::as_str)
                    ));
                }
                detail.push(c2_core::text::tr(c2_core::text::Key::OtherNoPackGetPc).into());
                (
                    c2_core::text::tr(c2_core::text::Key::OtherNoPackTitle),
                    detail,
                    Vec::new(),
                )
            }
            Chosen::FromPc => (
                c2_core::text::tr(c2_core::text::Key::OtherGetFromPc2),
                vec![c2_core::text::tr(c2_core::text::Key::OtherGetFromPcDetail).into()],
                others(&packs, None),
            ),
        };
        let only_screen = packs.len() < 2;
        match get::offer(heading, detail, others, false, apt, hid, gfx) {
            Ok(Outcome::Installed(done)) => picked = done.pack.as_deref().map(get::on_card),
            Ok(Outcome::Updated) => return None,
            Ok(Outcome::Other(path)) => picked = Some(PathBuf::from(path)),
            // Back to the list of packs, if there is one.
            Ok(Outcome::Back) if !only_screen => {}
            Ok(Outcome::Back | Outcome::Closed) => return None,
            Err(e) => {
                println!(
                    "{}",
                    c2_core::text::trf(c2_core::text::Key::OtherCopyPackHint, &[&e, &dir()])
                );
                wait_for_start(apt, hid, gfx);
                return None;
            }
        }
    }
    None
}

/// The packs besides `not`, to play instead.
fn others(packs: &[PathBuf], not: Option<&PathBuf>) -> Vec<Other> {
    packs
        .iter()
        .filter(|p| Some(*p) != not)
        .map(|p| Other {
            label: pack_name(p),
            id: p.to_string_lossy().into_owned(),
        })
        .collect()
}
