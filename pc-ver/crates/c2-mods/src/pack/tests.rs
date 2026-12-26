use std::path::Path;

use c2_formats::res_txt::ResTxt;
use c2_vfs::{Vfs, ZipBackend};

use super::*;
use crate::res_merge::merge;

/// A pack of one zip layer holding `n` entries of `size` dummy bytes.
fn zip_pack(dir: &Path, n: usize, size: usize) -> Pack {
    use std::io::Write;
    let zp = dir.join("m.zip");
    let mut w = zip::ZipWriter::new(std::fs::File::create(&zp).unwrap());
    for i in 0..n {
        w.start_file(
            format!("HUNTDAT/f{i}.bin"),
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        w.write_all(&vec![7u8; size]).unwrap();
    }
    w.finish().unwrap();
    let mut vfs = Vfs::new();
    vfs.push("zip", Box::new(ZipBackend::new(&zp, "").unwrap()));
    Pack {
        vfs,
        vanilla_res: ResTxt::default(),
        merged: merge(&ResTxt::default(), &[]),
        bases: 1,
        mods: Vec::new(),
        notes: Vec::new(),
        tables: Default::default(),
    }
}

#[test]
fn a_zip_over_the_budget_fails_and_leaves_the_old_pack() {
    let dir = std::env::temp_dir().join(format!("c2rs-budget-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("out");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join(PACK_MARKER), "old\n").unwrap();
    std::fs::write(out.join("keep.txt"), "old").unwrap();
    let pack = zip_pack(&dir, 4, 1000);
    let r = materialize_with_budget(&pack, &out, 3000);
    assert!(
        matches!(r, Err(ModError::PackTooLarge { limit: 3000 })),
        "{r:?}"
    );
    assert_eq!(
        std::fs::read_to_string(out.join("keep.txt")).unwrap(),
        "old"
    );
    assert!(!staging_dir(&out).exists());
    // No output folder when there was none.
    let fresh = dir.join("fresh");
    assert!(materialize_with_budget(&pack, &fresh, 3000).is_err());
    assert!(!fresh.exists() && !staging_dir(&fresh).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_zip_within_the_budget_still_builds() {
    let dir = std::env::temp_dir().join(format!("c2rs-budget-ok-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let pack = zip_pack(&dir, 4, 1000);
    let out = dir.join("out");
    materialize_with_budget(&pack, &out, 4000).unwrap();
    assert!(out.join("HUNTDAT/f0.bin").is_file());
    materialize(&pack, &dir.join("out2")).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_of_add_ons_is_its_add_ons_but_versions_are_one() {
    let root = std::env::temp_dir().join(format!("c2rs-expand-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let addon = |p: &Path| {
        std::fs::create_dir_all(p).unwrap();
        std::fs::write(p.join("x.car"), b"").unwrap();
    };
    // A collection: three add-ons, no files of its own.
    let all = root.join("all");
    for n in ["A", "B", "C"] {
        addon(&all.join(n).join("inner"));
    }
    let got = expand_addons(&all);
    assert_eq!(got.len(), 3);
    // A list of links beside them is a note, not an add-on's own file;
    // a text with an entry is.
    std::fs::write(
        all.join("links.txt"),
        b"link: https://example.com\nname: A\n",
    )
    .unwrap();
    // An APK import's settings file beside its add-ons, too.
    std::fs::write(all.join("mobile-values.toml"), b"[[animals]]\n").unwrap();
    assert_eq!(expand_addons(&all).len(), 3);
    std::fs::write(all.join("entry.txt"), b"{\n name = 'X'\n ai = 12\n}\n").unwrap();
    assert_eq!(expand_addons(&all), std::slice::from_ref(&all));
    // One add-on with two versions: itself.
    let one = root.join("one");
    addon(&one.join("Thing MEE"));
    addon(&one.join("Thing Legacy"));
    assert_eq!(expand_addons(&one), std::slice::from_ref(&one));
    // A plain add-on: itself.
    let plain = root.join("plain");
    addon(&plain);
    assert_eq!(expand_addons(&plain), std::slice::from_ref(&plain));
    let _ = std::fs::remove_dir_all(&root);
}
