//! Build script: on Windows targets, embeds the launcher's icon in the
//! executables (Explorer, pinned shortcuts and the taskbar's fallback).
//! Other targets need nothing; the window icon is set at run time (`src/logo.rs`).

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/logo-icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let gnu = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu");
    let mut res = winres::WindowsResource::new();
    // A GNU target built from another host (a MinGW cross build) needs the
    // prefixed `windres`; MSVC uses `rc.exe` (Windows hosts).
    if gnu && !cfg!(windows) {
        let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
        res.set_windres_path(&format!("{arch}-w64-mingw32-windres"));
    }
    res.set_icon("assets/logo-icon.ico");
    res.set("ProductName", "C2RS");
    if let Err(e) = res.compile() {
        panic!("embedding the launcher icon in the executable failed: {e}");
    }
    if gnu {
        // winres links its archive by name, and the GNU linker drops archive
        // members nothing refers to; pass the object to the executables instead.
        if let Some(out) = std::env::var_os("OUT_DIR") {
            let object = PathBuf::from(out).join("resource.o");
            println!("cargo:rustc-link-arg-bins={}", object.display());
        }
    }
}
