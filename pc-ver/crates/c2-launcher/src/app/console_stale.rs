//! The question before building a 3DS or Wii U pack with an app older than
//! its source (the Android engine question's counterpart).
use super::*;
use crate::console_stale::{is_stale, source_root, Console};

impl Launcher {
    /// Whether the console app a pack would carry predates its source; if so
    /// the question is shown and the build waits for the answer. Skipped
    /// without a source tree (an installed launcher).
    pub(super) fn ask_if_console_stale(&mut self, console: Console) -> bool {
        let Some(root) = self.stale_console(console) else {
            return false;
        };
        self.ui.console_stale = Some((console, root));
        true
    }

    /// The source tree a console app older than it was built from.
    pub(super) fn stale_console(&self, console: Console) -> Option<PathBuf> {
        let name = match console {
            Console::ThreeDs => "c2-3ds.3dsx",
            Console::WiiU => crate::wiiu::APP,
        };
        let app = find_tool(name, self.cfg.tools.as_deref())?;
        let root = source_root(console, &app)?;
        is_stale(console, &root, &app).then_some(root)
    }

    /// The 3DS rebuild: `cargo 3ds build` in `3ds-ver` with devkitARM on
    /// the path. Unix shells only. `RUSTUP_TOOLCHAIN` is cleared because a
    /// launcher started through `cargo run` inherits it, and it overrides the
    /// nightly pin in `3ds-ver/rust-toolchain.toml` that cargo-3ds requires.
    pub(super) fn three_ds_rebuild_step(root: &Path) -> Option<Step> {
        cfg!(unix).then(|| Step::Run {
            program: "sh".into(),
            args: vec![
                "-c".into(),
                "cd \"$1/3ds-ver\" && unset RUSTUP_TOOLCHAIN && PATH=\"${DEVKITPRO:-/opt/devkitpro}/devkitARM/bin:$PATH\" \
                 cargo 3ds build --release -p c2-3ds"
                    .into(),
                "sh".into(),
                root.display().to_string(),
            ],
        })
    }

    /// The Wii U rebuild: the steps of "Build and install" in
    /// `wiiu-ver/perf-probe/README.md` (nightly Rust, then the devkitPPC
    /// Docker image). Unix shells only.
    pub(super) fn wiiu_rebuild_step(root: &Path) -> Option<Step> {
        cfg!(unix).then(|| Step::Run {
            program: "sh".into(),
            args: vec![
                "-c".into(),
                "cd \"$1\" && unset RUSTUP_TOOLCHAIN && cargo +nightly build --release \
                 --manifest-path wiiu-ver/perf-probe/Cargo.toml \
                 --target wiiu-ver/perf-probe/powerpc-wiiu.json \
                 -Z json-target-spec -Z build-std=core,alloc,compiler_builtins && \
                 docker run --rm --user \"$(id -u):$(id -g)\" \
                 -v \"$1/wiiu-ver/perf-probe:/src\" -w /src devkitpro/devkitppc sh -c \
                 '/opt/devkitpro/devkitPPC/bin/powerpc-eabi-objcopy --remove-section .note.GNU-stack \
                 target/powerpc-wiiu/release/libc2_wiiu_terrain_probe.a target/wiiu-terrain.a && \
                 /opt/devkitpro/portlibs/wiiu/bin/powerpc-eabi-cmake -S . -B build && cmake --build build'"
                    .into(),
                "sh".into(),
                root.display().to_string(),
            ],
        })
    }

    /// The rebuild of `console`'s app from the tree at `root`, where one can
    /// be run.
    pub(super) fn console_rebuild_step(console: Console, root: &Path) -> Option<Step> {
        match console {
            Console::ThreeDs => Self::three_ds_rebuild_step(root),
            Console::WiiU => Self::wiiu_rebuild_step(root),
        }
    }

    pub(super) fn console_stale_confirm(&mut self, ctx: &egui::Context) {
        let Some((console, root)) = self.ui.console_stale.clone() else {
            return;
        };
        let rebuild = Self::console_rebuild_step(console, &root);
        let mut answer = None;
        egui::Modal::new(egui::Id::unique("console-stale-modal")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(
                RichText::new(format!(
                    "The {} app is older than its source",
                    console.name()
                ))
                .color(theme::sand())
                .strong(),
            );
            help(
                ui,
                "Engine code changed after the app was built, so a pack made now would not have \
                 those changes.",
            );
            help(
                ui,
                match (console, rebuild.is_some()) {
                    (Console::ThreeDs, true) => {
                        "Rebuilding runs cargo 3ds build (devkitARM from DEVKITPRO) and takes a \
                         few minutes."
                    }
                    (Console::ThreeDs, false) => {
                        "Rebuild it in 3ds-ver (cargo 3ds build --release -p c2-3ds), then build \
                         the pack again."
                    }
                    (Console::WiiU, true) => {
                        "Rebuilding needs nightly Rust and Docker (the devkitPPC image) and takes \
                         a few minutes."
                    }
                    (Console::WiiU, false) => {
                        "Rebuild it as wiiu-ver/perf-probe/README.md describes (Build and \
                         install), then build the pack again."
                    }
                },
            );
            ui.horizontal(|ui| {
                if rebuild.is_some()
                    && ui
                        .button(RichText::new("Rebuild app, then build").color(theme::gold()))
                        .clicked()
                {
                    answer = Some(Some(true));
                }
                if ui.button("Build anyway").clicked() {
                    answer = Some(Some(false));
                }
                if ui.button("Cancel").clicked() {
                    answer = Some(None);
                }
            });
        });
        let Some(choice) = answer else {
            return;
        };
        self.ui.console_stale = None;
        match (console, choice) {
            (_, None) => {}
            (Console::ThreeDs, Some(rebuild_first)) => {
                self.build_3ds_now(rebuild.filter(|_| rebuild_first));
            }
            (Console::WiiU, Some(rebuild_first)) => {
                self.build_wiiu_now(rebuild.filter(|_| rebuild_first));
            }
        }
    }
}
