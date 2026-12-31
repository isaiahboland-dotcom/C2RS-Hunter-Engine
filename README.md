<p align="center">
  <img src="assets/banner1.webp"
       alt="C2RS gameplay"
       width="100%">
</p>

*Actual gameplay captured from the Rust reimplementation of Carnivores 2 (1999). Not footage from the original PC release.*

# C2RS Hunter Engine

[![Latest release](https://img.shields.io/github/v/release/isaiahboland-dotcom/C2RS-Hunter-Engine?label=release&color=2ea043)](https://github.com/isaiahboland-dotcom/C2RS-Hunter-Engine/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/isaiahboland-dotcom/C2RS-Hunter-Engine/total?label=downloads&color=0969da)](https://github.com/isaiahboland-dotcom/C2RS-Hunter-Engine/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/isaiahboland-dotcom/C2RS-Hunter-Engine/ci.yml?branch=main&label=CI)](https://github.com/isaiahboland-dotcom/C2RS-Hunter-Engine/actions/workflows/ci.yml)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20%C2%B7%20Linux%20%C2%B7%20Android%20%C2%B7%203DS%20%C2%B7%20Wii%20U-8250df)](#status)
[![Rust](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fisaiahboland-dotcom%2FC2RS-Hunter-Engine%2Fmain%2Fpc-ver%2FCargo.toml&query=%24.workspace.package%5B%27rust-version%27%5D&prefix=%3E%3D%20&label=rust&color=b7410e&logo=rust)](pc-ver/Cargo.toml)
[![License: MIT](https://img.shields.io/github/license/isaiahboland-dotcom/C2RS-Hunter-Engine?color=lightgrey)](LICENSE)

**C2RS-Hunter-Engine** (short name **C2RS**) is an unofficial, fan-made, ground-up Rust rewrite of **Carnivores 2** (Action Forms, 1999), with a mod system that combines community add-ons automatically, and ports to **Android**, the **Nintendo 3DS**, **Wii U** and **PC VR** (early).

Point the launcher at your own Carnivores 2 or Ice Age folder, or use a standalone full-conversion mod made for Carnivores 2, Ice Age, or MEE—such as the tested bases like *Carnivores: Fallen Kings* or *Anachronous*. If you merge multiple mods into a single instance, the launcher detects conflicts between them, applies automated fixes where possible, and flags anything that needs human review. The launcher download itself contains no game or mod files.

**v1.0.0:** [Download Windows ZIP or Linux TAR](https://github.com/isaiahboland-dotcom/C2RS-Hunter-Engine/releases/latest) · [Release notes](docs/releases/v1.0.0.md) · [Changelog](CHANGELOG.md) · [Roadmap](docs/ROADMAP.md)

**Homebrew:** [3DS quick start](#3ds-quick-start) · [Wii U quick start](#wii-u-quick-start)

**Also:** [Project site and recipe directory](https://isaiahboland-dotcom.github.io/C2RS-Hunter-Engine/) · [Previous release notes (v0.11.0)](docs/releases/v0.11.0.md)

---

## Get started on PC

1. Download the bundle for your system from the
   [latest release](https://github.com/isaiahboland-dotcom/C2RS-Hunter-Engine/releases/latest):
   [Windows (64-bit)](https://github.com/isaiahboland-dotcom/C2RS-Hunter-Engine/releases/latest/download/windows.zip)
   or [Linux (x86-64)](https://github.com/isaiahboland-dotcom/C2RS-Hunter-Engine/releases/latest/download/linux.tar).
2. Extract the **whole archive** into a writable folder and keep its files together.
3. Open `c2-launcher.exe` (Windows) or run `./c2-launcher` (Linux).
4. Press **+ New**, name the instance, choose a game folder on the **Base game** page (the folder that contains `HUNTDAT/`: your own Carnivores 2 or Ice Age, or a standalone full-conversion mod; or a game built from your own Android APK with **Build from my APK...**), press **Save and exit**, then press **Play**.

If a hunt cannot start, the game reports why instead of closing.

The download contains no game or mod files. Installation details, the launcher, the command line, controls and PC options are in [Playing on PC](docs/PLAYING.md). Windows specifics are in [Windows builds](docs/WINDOWS.md).

To build from source, install stable Rust and run `cargo run --release -p c2-launcher --bin c2-launcher` from `pc-ver/`. Linux needs the ALSA and udev development packages; see [Playing on PC](docs/PLAYING.md#build-from-source).

---

## Get started on 3DS or Wii U

You need a console that runs homebrew, a Windows or Linux PC, and a game folder that contains `HUNTDAT/` (your own Carnivores 2, or a standalone full-conversion mod). From version 1.0.0 the launcher download has the 3DS and Wii U apps in it, so there is nothing to compile. The PC launcher builds the SD card folder from your game; you do not have to play on the PC. With an older release, [build the apps from source](#build-the-console-apps-from-source).

First, for either console:

1. Download the launcher ([Windows](https://github.com/isaiahboland-dotcom/C2RS-Hunter-Engine/releases/latest/download/windows.zip) or [Linux](https://github.com/isaiahboland-dotcom/C2RS-Hunter-Engine/releases/latest/download/linux.tar)), extract the **whole archive** and open `c2-launcher`.
2. Press **+ New**, name the instance, choose your game folder on the **Base game** page and press **Save and exit**.

### 3DS quick start

1. Press **Build** on the instance and pick **3DS**. Choose **Old 3DS / 2DS** or **New 3DS** (an Old 3DS build runs on every model) and the SD card, or a folder to copy from.
2. Build. The launcher checks that the game fits the console's memory and writes `3ds/<name>/` with the app and your game.
3. If you chose a folder, copy its `3ds` folder to the root of the SD card.
4. Start it from the Homebrew Launcher.

Sound needs `/3ds/dspfirm.cdc` on the card. If it is missing, dump it with Rosalina's *Dump DSP firmware* option, as described in [Finalizing Setup](https://3ds.hacks.guide/finalizing-setup), or run the **DSP1** homebrew app once. For a HOME Menu entry (`.cia`), also download `makerom` and `bannertool`; the 3DS page of the launcher links to both. Add-ons, controls and the `.cia` installer are in [3DS](docs/3DS.md).

### Wii U quick start

For a Wii U running Aroma, or Cemu.

1. Press **Build** on the instance and pick **Wii U**. Choose the SD card, or a folder to copy from.
2. Build. The launcher writes `wiiu/apps/<name>/` with the app and your game.
3. If you chose a folder, copy its `wiiu` folder to the root of the SD card.
4. Start it from the Homebrew Launcher.

For a Wii U Menu entry (`.wuhb`), install `wuhbtool` (devkitPro `wut-tools`) before you build. Without it the launcher makes an `.rpx`, which starts from the Homebrew Launcher.

Controls are in [Wii U](docs/WIIU.md#controls-and-debug-overlay); add-ons and the other build options in the [Wii U build notes](wiiu-ver/perf-probe/README.md#build-and-install).

### Build the console apps from source

Only needed to change the apps, or with a release older than 1.0.0. You need a clone of this repository and [Rust](https://rustup.rs/). The commands are for Linux.

**3DS**

1. Install [devkitPro](https://devkitpro.org/wiki/Getting_Started) with devkitARM, libctru and citro3d, plus `libclang` and `cargo-3ds` (`cargo install cargo-3ds`). The nightly Rust version is selected by `3ds-ver/rust-toolchain.toml`; it needs the `rust-src` component.
2. From `3ds-ver/`, turn your game into a pack, then build the app:

   ```sh
   cargo run --release -p c2-cook -- --game "PATH/TO/Carnivores 2" --target o3ds --out c2rs.c2pk

   export DEVKITPRO=/opt/devkitpro DEVKITARM=/opt/devkitpro/devkitARM
   cargo 3ds build --release -p c2-3ds
   ```

3. Copy to the SD card:
   - `3ds-ver/target/armv6k-nintendo-3ds/release/c2-3ds.3dsx` to `/3ds/`
   - `3ds-ver/c2rs.c2pk` to `/3ds/c2rs/`

**Wii U** (the packaging step also needs the ALSA and udev development packages)

1. Install Docker, the nightly toolchain (`rustup toolchain install nightly --component rust-src`) and the third-party tools listed in [wiiu-ver/tools](wiiu-ver/tools/README.md). For a Wii U Menu entry you also need `wuhbtool` (devkitPro `wut-tools`).
2. From the repository root, build the app and the cooker:

   ```sh
   cargo +nightly build --release \
     --manifest-path wiiu-ver/perf-probe/Cargo.toml \
     --target wiiu-ver/perf-probe/powerpc-wiiu.json \
     -Z json-target-spec -Z build-std=core,alloc,compiler_builtins
   docker run --rm --user "$(id -u):$(id -g)" \
     -v "$(pwd)/wiiu-ver/perf-probe:/src" -w /src devkitpro/devkitppc \
     sh -c '/opt/devkitpro/devkitPPC/bin/powerpc-eabi-objcopy --remove-section .note.GNU-stack target/powerpc-wiiu/release/libc2_wiiu_terrain_probe.a target/wiiu-terrain.a && /opt/devkitpro/portlibs/wiiu/bin/powerpc-eabi-cmake -S . -B build && cmake --build build'
   cargo build --release --manifest-path 3ds-ver/Cargo.toml -p c2-cook
   ```

3. Package your game. `--sd` is the SD card, or a folder to copy onto it:

   ```sh
   cargo run --release --manifest-path pc-ver/Cargo.toml -p c2-launcher --bin c2-wiiu-builder -- \
     --install carnivores2 --title "Carnivores 2" --sd SD -- --game "PATH/TO/Carnivores 2"
   ```

4. Copy the whole `SD/wiiu/apps/carnivores2/` folder to `wiiu/apps/` on the card and start it from the Wii U Menu. Without `wuhbtool` the result is an `.rpx`: start it from the Homebrew Launcher.

---

## What it does

### Mods, combined automatically

Add-ons, Modder's Edition games, standalone games and mobile-game animals can be combined in one instance. The launcher sorts out the load order and shows you conflicts instead of overwriting files. You can keep as many instances as you like side by side, each with its own base game and mods, such as an untouched game, a large modpack and a standalone game.

<p align="center">
  <img src="assets/features/launcher-mods.png" alt="The C2RS launcher's Instances page, with many instances, each with its own base game and mods" width="100%">
</p>

*The launcher's Instances page. Each box is a separate setup with its own base game, mods and play time.*

### Higher limits than MEE

MEE caps `_RES` at 125 characters. C2RS handles 256 by default and up to 1014 on PC and Android. Each platform's limits are listed in [Status](#status).

### Runs on PC, Android, 3DS and Wii U

One codebase, with homebrew ports for both Nintendo consoles and an early PC VR mode. See [Status](#status) for what works where.

### Faithful by default

The original behaviour is the target. Any difference is either a bug or a documented choice in [`docs/DECISIONS.md`](docs/DECISIONS.md). Scripted hunts are replayed in both the original game (under Wine) and C2RS and compared.

---

## Features

The core game is the original Carnivores 2. These features go beyond it, and most are optional.

This page describes the current `main` branch; see the [changelog](CHANGELOG.md).

- **Modern graphics:** optional looks from the modernized Modder's Edition Engine (MEE) on PC and Android, each with its own switch: animated waves, depth-tinted water, sun and moon glow, pretty water (reflections), sun through fog and desaturated night. See [PC options](docs/PLAYING.md#pc-options).
- **Overhauled graphics (PC and Android, experimental):** a moving sun and moon, animated fog, rain and dust, cascaded and contact shadows, and light shafts. Off by default, turned on in the launcher under Settings > Advanced. Needs Vulkan; performance on lower-end hardware is not tested.
- **HD skins (PC and Android):** `.glb` character models can carry 512 or 1024 pixel textures. See [PC options](docs/PLAYING.md#pc-options).
- **DHC OS terminal:** the hunter list, main menu and hunt setup as a DinoHunt Corp terminal, with the game's pictures and prices, a field manual, optional CRT effects and UI beeps. Also on the 3DS and Wii U. See [Playing on PC](docs/PLAYING.md#with-the-dhc-os-terminal).
- **Advanced DHC OS UI:** an optional preparation screen for hunt setup on PC and Android, with a carousel of areas drawn in 3D relief, then dinosaur, gun and equipment stages. **Worlds** (map groups) are named sets of maps with their own exclusive animals and weapons, and the screen opens on a World stage. See [PC options](docs/PLAYING.md#pc-options) and [Worlds](docs/MODDING.md#worlds-map-groups).
- **Spawn ecosystem (experimental):** recipe-driven rules for which animals appear in which zone, how many, and how readily, with spawn-safety distances and per-species caps. Opt-in and off by default, on PC and Android. See [Modding](docs/MODDING.md#spawn-ecosystem).
- **Missions:** fixed challenges on one area, with Easy and Hard types, in games whose recipe defines them, and a mission editor in the launcher. See [Missions](docs/PLAYING.md#missions).
- **Dynamic time:** an optional 60-minute day/night cycle, with night vision and a flashlight as equipment. See [Dynamic time](docs/DYNAMIC_TIME.md).
- **Advanced Dinosaur Behavior and AI:** an advanced setting, every part opt-in: predation (carnivores hunt herbivores), awareness, creature archetypes, senses, friend and foe lists, herds, and an optional hunter-trust slice. See [Predation](docs/MODDING.md#predation-carnivores-hunt-herbivores), [Modding](docs/MODDING.md#advanced-dinosaur-behavior-and-ai) and the [design](docs/BEHAVIOR.md).
- **Survival:** Classic and Modded wave modes, and an optional hardcore night. See [Playing on PC](docs/PLAYING.md#survival).
- **Mods, combined automatically:** add-ons, Modder's Edition games, standalone games and mobile-game animals in one install. Build a combined game and its add-ons together through the recipe workflow: an add-on is refused over a game that is already combined. See [Modding](docs/MODDING.md) and [recipes](#mods-and-recipes).
- **Multi ammo, advanced observer and map zoom:** PC options for tranquilizer splits, free-flying observer hunts and a zoomable map. See [PC options](docs/PLAYING.md#pc-options).
- **3DS handheld settings:** "3DS friendly" animal detection range and a dinosaur run-speed slider. See [3DS](#nintendo-3ds).
- **Script mods (Lua):** optional Lua 5.4 mods using The Herbivores Project's script API 1, run by the PC launcher and on Android from a `scripts/` folder. See [Script mods](docs/MODDING.md#script-mods-lua).
- **Multiplayer:** gameplay sessions of up to 8 players on PC and Android, over your local network, with a PIN or password. Turn on **Enable multiplayer** for an instance. Read [Gameplay sessions](docs/LAN.md#gameplay-sessions) for the defaults and the security model before you play over a VPN. Official releases include the full multiplayer library; public source builds use stubs (see [CONTRIBUTING](CONTRIBUTING.md#build-and-check)).
- **Android launcher:** the app opens a touch launcher for instances and add-ons, and can get a built game from the PC. See [the launcher and the game](android-ver/README.md#the-launcher-and-the-game).
- **Benchmark (PC and Android):** a 1 minute or 5 minute scripted run that reports frame rates for your video settings. See [Benchmark](docs/BENCHMARK.md).
- **Languages:** the game's own text is available in nine languages on PC, Android, 3DS and Wii U. The launcher and some Wii U screens are English only, and the translations have not had a native review. See [Localization](docs/LOCALIZATION.md).
- **Sending games over the local network:** games and app updates can be sent from the PC launcher to the 3DS, Wii U and Android. See [Sending games to consoles](docs/LAN.md).
- **Multi-Trophy Room & Archive (opt-in):** keep several trophy rooms with an Archive (up to 200 trophies) on PC and Android, or a single Trophy Room with an Archive on 3DS (50 trophies) and Wii U (100 trophies). Off by default. Turning it off hides the other rooms and the Archive until you turn it on again.

---

## Status

<table>
  <tr>
    <td width="40%"><img src="assets/platform-comparison/pc.png" alt="Carnivores 2 Rust rewrite gameplay on PC, max settings" width="100%"></td>
    <td><b>PC (Linux and Windows)</b><br><i>Playable, feature-rich, with MEE mod support</i><br><br>The full original game, plus add-ons, Modder's Edition and standalone games, Carnivores: Ice Age, mobile-game animals, survival and a balance editor. Bugs mostly appear when many mods are combined.<br><b>Limits:</b><ul><li>Dinosaurs: 256 by default, up to 1014 (warning above 256)</li><li>Guns: up to 1024 per instance</li><li>Maps: no area cap</li></ul></td>
  </tr>
  <tr>
    <td width="40%"><img src="assets/platform-comparison/android.png" alt="Carnivores 2 Rust rewrite gameplay on Android, medium settings" width="100%"></td>
    <td><b>Android</b><br><i>Playable, feature-rich, with MEE mod support</i><br><br>The PC game in an APK with a touch launcher, playing your PC Carnivores 2 install or a game built from your own mobile APK (Dinosaur Hunter or Ice Age). Controller and touch controls work. Some v0.9.0 touch options are host-tested only. Not yet 1:1 with the mobile game: the differences are mostly visual. See <a href="android-ver/README.md"><code>android-ver/README.md</code></a>.<br><b>Limits:</b><ul><li>Dinosaurs: 256 by default, up to 1014</li><li>Guns: 8 per hunt, up to 1024 per instance</li><li>Maps: 1024 tiles and 256 items per kind</li><li>Menus: the phone layout shows 12 rows</li></ul></td>
  </tr>
  <tr>
    <td width="40%"><img src="assets/platform-comparison/3ds.png" alt="Carnivores 2 Rust rewrite gameplay on Nintendo 3DS" width="100%"></td>
    <td><b>Nintendo 3DS (homebrew)</b><br><i>Complete, with MEE mod support</i><br><br>Full hunts, touch menus, bottom-screen map, sound, saves, trophy room, add-on and standalone packs, <code>.cia</code> installs. Tested on real 3DS and 2DS hardware. Expect 30 fps or more depending on mods, with vanilla closer to 50 fps on the Old 3DS.<br><b>Limits:</b><ul><li>Dinosaurs: 3 per hunt</li><li>Guns: 3 per hunt</li><li>Maps: limited by memory per area</li><li>Menus: paged grids</li></ul></td>
  </tr>
  <tr>
    <td width="40%"><img src="assets/platform-comparison/wiiu.png" alt="Carnivores 2 Rust rewrite gameplay on Wii U" width="100%"></td>
    <td><b>Wii U (homebrew)</b><br><i>Playable, with MEE mod support</i><br><br>HD menus on the TV and GamePad, all five maps, nine animals, six weapons, calls, radar and GamePad map. Runs on real hardware under Aroma (<code>.wuhb</code>) and exits to the HOME menu. Any game can be installed as its own Wii U Menu entry.<br><b>Limits:</b><ul><li>Dinosaurs: 24 listed, 63 model slots</li><li>Guns: 8</li><li>Maps: 12 areas</li></ul></td>
  </tr>
  <tr>
    <td><b>PC VR (OpenXR)</b><br><i>Early first draft</i><br><br>Menus, hunt setup and walking the areas, with animals that hunt you. Guns with 3D models can be held and fired; no reloading yet. The menus and movement were tried with a PS VR2 on Linux through Monado; the guns have not been tried in a headset.</td>
  </tr>
</table>

*The PC, Android, 3DS and Wii U shots are the same Carnivores 2 location from roughly the same spot. These are screenshots of the Rust rewrite, not renders.*

**PS5 / PS VR2:** not started. Research notes only: [`psvr2-ver/gameplan.md`](psvr2-ver/gameplan.md).

### Features by platform

| Feature | PC | Android | 3DS | Wii U |
|---|:-:|:-:|:-:|:-:|
| Launcher | ✅ | ✅ | — | — |
| Lua script mods | ✅ | ✅ | — | — |
| Modern graphics (MEE looks) | ✅ | ✅ | — | — |
| HD skins | ✅ | ✅ | — | — |
| Overhauled graphics (experimental) | ✅ | ✅ | — | — |
| Benchmark | ✅ | ✅ | — | — |
| Multiplayer (local network) | ✅ | ✅ | — | — |
| Multi-Trophy Room & Archive | ✅ | ✅ | Archive only | Archive only |
| Spawn ecosystem | ✅ | ✅ | — | — |
| Advanced observer | ✅ | ✅ | ✅ | ✅ |
| DHC OS terminal | ✅ | ✅ | ✅ default | ✅ default |
| Advanced DHC OS UI | ✅ | ✅ | — | — |
| Missions | ✅ | ✅ | ✅ | ✅ |
| MEE mod support | ✅ | ✅ | ✅ | ✅ |

Controller supported on PC and Android; the 3DS and Wii U are played with the console's own controls. The DHC OS menu also works with touch, a controller or a keyboard.

---

## Mods and recipes

Put a mod in its own folder (or a `.zip`) and add it to an instance. A **recipe** (`recipes/*.toml`) describes a modded game without containing any of it: each mod is listed with its author's credit, its download page and the SHA-256 of every file it uses, plus the load order and any conflict choices. Anyone can rebuild the same game from their own downloads.

| Recipe | What |
|---|---|
| `c2-mee-addons.toml` | ten add-on animals on the Modder's Edition Engine 1.1.1 |
| `c2-everything.toml` | the tested add-ons modpack: the add-ons tested with this project, plus the mobile Dinosaur Hunter's and Ice Age's animals (APKs needed) |
| `c2-android.toml` | Carnivores 2 with the mobile Dinosaur Hunter's animals (APK needed) |

Every committed recipe is listed, with its credits and commands, in the [recipe directory on the project site](https://isaiahboland-dotcom.github.io/C2RS-Hunter-Engine/recipes/).

Recipe steps, verification (`c2-pc recipe verify`) and how to make your own are in [Modding](docs/MODDING.md#recipes); the file format is in [Recipes](docs/RECIPES.md).

---

## Handheld and console ports

### Nintendo 3DS

Homebrew for the Old and New 3DS, built from your own files. See the [3DS quick start](#3ds-quick-start); the menu, controls and the `.cia` installer are in [3DS](docs/3DS.md). Two optional entries under **Settings** help with handheld play:

- **3DS friendly:** animals notice and chase you from 60% of the original distance (within 42 cells), so a far-off animal is not a few pixels to snipe. Off by default.
- **Dinosaur run speed:** a slider from 50% to 100% that slows every species equally. 100% is the original speed.

With both at their defaults, the hunt plays as the original does at the mobile view range (76 cells). A pack cooked for `n3ds` draws all of it on a New 3DS; an `o3ds` pack draws 56 cells.

### Wii U

Runs in Cemu and on real hardware under Aroma. See the [Wii U quick start](#wii-u-quick-start).
Controls, the debug overlay and v-sync: [Wii U](docs/WIIU.md#controls-and-debug-overlay).

### Android and PC VR

- **Android:** see [`android-ver/README.md`](android-ver/README.md). Controller bindings are in [`pc-ver/CONTROLLER.md`](pc-ver/CONTROLLER.md).
- **PC VR:** an early OpenXR build with its own plan in [`pc-ver/crates/c2-vr/GAMEPLAN.md`](pc-ver/crates/c2-vr/GAMEPLAN.md).

---

## Testing

- **Unit tests** (`cargo test --workspace` in `pc-ver/`, run by CI) use synthetic data only.
- **Gameplay regression scenarios** (`c2-regress`) play a scripted, deterministic hunt on your own game files and compare screenshots, state hashes and timings with a baseline and the published vanilla baselines. An optimization must leave the hashes unchanged; a fix that changes them has to say why.
- **Original-engine runs** play the same script in the original Carnivores 2 and Ice Age under Wine for a side-by-side comparison.

Details and what these do and do not prove: [Regression](docs/REGRESSION.md#validating-a-change). Contribution rules: [CONTRIBUTING.md](CONTRIBUTING.md).

---

## Repository layout

| Path | Contents |
|---|---|
| `pc-ver/` | Cargo workspace (stable Rust): shared crates, the PC game, the launchers, PC VR and the regression runner |
| `3ds-ver/` | the 3DS app and pack cooker (nightly Rust), reusing `pc-ver/crates` |
| `wiiu-ver/` | the Wii U probes |
| `android-ver/` | the Android APK build of the PC game |
| `psvr2-ver/`, `steamdeck/` | PS VR2 research notes and the Steam Deck install script |
| `recipes/` | mod recipes: credits, links and hashes only |
| `docs/` | [guides](docs/README.md), decisions and the [spec](docs/DEVELOPMENT.md) |
| `site/` | the project site on GitHub Pages ([`site/README.md`](site/README.md)) |
| `scripts/` | `validate_recipe.py` and CI helper scripts |
| `tools/` | tooling: third-party notices, release bundles, regression audit, parity map |
| `.github/` | CI workflows and issue templates |
| `source/` | **gitignored**: your own game, mods and reference material |

Mobile conversion and mixed-mod compatibility still need gameplay testing. See the [roadmap](docs/ROADMAP.md) for current priorities.

---

## Contributing and security

- [Contributing](CONTRIBUTING.md): build and check steps, console builds, and the files you must not share.
- [Security policy](SECURITY.md): how to report vulnerabilities privately, and the in-scope and out-of-scope areas.
- [Code of Conduct](CODE_OF_CONDUCT.md): applies to all participation in this project.

---

## Legal

- This is an unofficial fan project, not affiliated with or endorsed by Action Forms, Tatem Games, or any mod author.
- The repository contains no game data, mod files or original source code, and never will. You supply your own copy of the game and download mods from their authors.
- The original Carnivores 2 C++ source ([mirror](https://github.com/videogamepreservation/carnivores2)) was consulted **as a reference only** to match behaviour and file formats. The mirror carries no license, and this project does not claim a public release or a license for that source. This is a rewrite, not a translation. The same goes for the Modder's Edition Engine's public source and manual.
- The code is under the [MIT License](LICENSE), which covers only the code in this repository. Carnivores 2 and all mods belong to their respective owners and are not included.
- Third-party crates and libraries keep their own licences; each release bundle includes `THIRD-PARTY-NOTICES.txt`.

## Thanks

- **Action Forms**, for Carnivores 2 and for releasing its source.
- **The Carnivores modding community**: every add-on, map, skin and standalone game author, and the creators of the **Modder's Edition Engine** and its modernized fork. The recipes credit each mod's authors and link to their pages; please download from them and support their work.
- The homebrew toolchains this builds on: **devkitPro** (devkitARM, devkitPPC, libctru, citro3d, WUT), the **rust3ds** project, **rust-wiiu**, and **Monado** for open-source VR on Linux.
- [Carnis](https://cce.carnivoressaga.com) for the inspiration and being a huge contributor to the modding community
