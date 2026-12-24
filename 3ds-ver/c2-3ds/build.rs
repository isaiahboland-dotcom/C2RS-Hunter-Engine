//! Assembles the PICA200 vertex shaders with devkitPro's `picasso`, into one
//! file: `world` is program 0, `flat` program 1.

use std::path::PathBuf;
use std::process::Command;

/// The output of a `git` command in this source tree; `None` outside one.
fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The commit and tree state for the benchmark's results header
/// (`src/benchmark.rs`), `-` where unknown.
fn build_identity() {
    // A path that never exists: the script runs on every build, so an edit
    // or commit anywhere in the repository is seen.
    println!("cargo:rerun-if-changed=.always-rerun");
    let commit = git(&["rev-parse", "--short=8", "HEAD"]);
    let tree =
        git(&["status", "--porcelain"]).map(|s| if s.is_empty() { "clean" } else { "dirty" });
    println!(
        "cargo:rustc-env=C2_BUILD_COMMIT={}",
        commit.as_deref().unwrap_or("-")
    );
    println!("cargo:rustc-env=C2_BUILD_TREE={}", tree.unwrap_or("-"));
}

fn main() {
    build_identity();
    let devkitpro = std::env::var("DEVKITPRO").unwrap_or_else(|_| "/opt/devkitpro".into());
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_else(|_| ".".into()));
    let srcs = ["shaders/world.v.pica", "shaders/flat.v.pica"];
    for src in srcs {
        println!("cargo:rerun-if-changed={src}");
    }
    println!("cargo:rerun-if-env-changed=DEVKITPRO");
    let status = Command::new(format!("{devkitpro}/tools/bin/picasso"))
        .arg("-o")
        .arg(out.join("shaders.shbin"))
        .args(srcs)
        .status();
    match status {
        Ok(s) if s.success() => {}
        other => panic!("picasso failed on {srcs:?}: {other:?} (is devkitPro installed?)"),
    }
}
