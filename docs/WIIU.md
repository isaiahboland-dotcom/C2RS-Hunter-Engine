# Wii U port

The native Wii U frontend runs on physical hardware under Aroma and in Cemu. See the
[sanitized hardware findings](WIIU-HARDWARE-FINDINGS.md) for measured behavior
and limitations, and the [port overview](../wiiu-ver/README.md) for current
build entry points. Users supply their own game and mod files.

Wii U playtests run on 2026-12-30 found performance not regressed. Benchmark figures for that day are in [Benchmark results (2026-12-30)](#benchmark-results-2026-12-30).

The launcher download has the app in it (from version 1.0.0): **Build > Wii U** writes the SD card folder. It makes a
`.wuhb` (a Wii U Menu entry) when `wuhbtool` is found, else an `.rpx` for the Homebrew Launcher. See
[the bundle guide](BUNDLE.md#3ds-and-wii-u).

## Controls and debug overlay

A hunt starts with the debug overlay hidden and with v-sync on. On the GamePad or a
Pro Controller:

- **Show or hide the debug overlay** (frame times, top-left of the TV): hold **R** and
  tap **D-pad Left**. Pressing R also switches the TV to the map, so tap R once more to
  get the view back.
- **Turn v-sync off or on:** tap **D-pad Left**. With v-sync off the picture may tear,
  but frame times are no longer held to the display's refresh.
- **Switch TV world resolution (720p / 1080p) and mipmaps:** when dynamic time of day is
  off (or in the Trophy Room), clicking **L3** toggles TV world rendering between 720p
  and 1080p (`tv_scaled`), and clicking **R3** toggles world atlas mipmaps (`mipmaps`).
  When dynamic time is on during a hunt, L3 and R3 toggle the flashlight and night vision
  instead.

These go back to their defaults at the next hunt started from the menu. What the overlay
shows, and the hunts where D-pad Left does something else:
[Debug overlay and v-sync](../wiiu-ver/perf-probe/README.md#debug-overlay-and-v-sync).

## Benchmark results (2026-12-30)

These are figures measured on a Wii U console (real hardware, not Cemu) running a release candidate build of 1.0.0 with vanilla content (the original game, with nothing
added). The table gives the frame part in milliseconds, from 600 frames per scene, averaged over two regular runs.
At 60 fps a frame takes 16.7 ms; 33 ms is 30 fps and 50 ms is 20 fps.

| Scene | Mean | p50 | p95 | p99 |
|---|---|---|---|---|
| area1-spin | 16.69 | 16.68 | 16.88 | 16.90 |
| area1-travel | 16.68 | 16.68 | 16.89 | 16.91 |
| area3-spin | 16.68 | 16.68 | 16.88 | 16.90 |
| area3-travel | 16.68 | 16.68 | 16.87 | 16.90 |
| area1-crowd20 (stress) | 17.35 | 16.69 | 19.84 | 23.82 |
| area1-crowd40 (stress) | 22.51 | 22.70 | 25.54 | 26.62 |

The four observer scenes (area1-spin, area1-travel, area3-spin, area3-travel) are camera views of the map rather than
crowd tests. Their frame times sit on the 16.7 ms v-sync interval. The other parts in the result files (`sim`,
`world`, `2d`, `wait`) follow the benchmark's names; see the [Wii U build notes](../wiiu-ver/perf-probe/README.md)
for what they measure.

The two regular runs agreed closely. The largest difference between them in the frame part was 0.39 ms in the mean
and 0.35 ms in p95, both in area1-crowd40. In the observer scenes the means differed by at most 0.01 ms and the p95
values by at most 0.03 ms.

The logging build (the same app with the `logging=1` runtime setting, which writes progress and lifecycle logs) was
checked once. Its frame figures match the regular runs within 0.03 ms in the observer scenes. In both crowd scenes
its p95 and p99 were lower than both regular runs, by 0.03 to 0.66 ms, so logging did not raise frame times in this
run. One run cannot show whether the difference comes from logging or from run-to-run variation.

**Stress test:** the area1-crowd20 and area1-crowd40 scenes place 20 and 40 dinosaurs about the camera. They are
purely for stress-testing the engine's architecture and do not reflect normal gameplay, where there are normally
fewer than 10 dinosaurs on screen at once.

The Wii U benchmark has no survival or hunt scenes, so it gives no benchmark figures for those modes. Hunt and
survival performance on Wii U comes from playtests only, if at all.

## Missions

A game whose map rules (`HUNTDAT/_WORLD.TXT`) have missions shows **Missions** on the title page. It has an Easy
and a Hard tab (D-pad Left and Right, L and R, or tap), rows with the mission's animals, guns and gear, and a bar
that stays empty until the mission is completed, then fills green (red after a failed try). A hard mission is
unlocked once for points (A, then A again at the warning; X ticks "Hide next time", kept for the hunter); playing and
failing it afterwards is free. The Wii U plays every mission its game lists. Missions were playtested on PC,
Android and 3DS on 2026-12-30; a Wii U mission playtest is not recorded yet. See
[Missions](MODDING.md#missions).

In a mission hunt the GamePad's map has a **MISSION** button (touch) that swaps the GamePad for the mission's status
(kills, time left, entries and exits, locked gear, whether the exit is open); **BACK** returns. The TV is unchanged.

## Plan (original research)

The architectural assessment below records the original research, rather than
current completion status.

## Starting point

- `pc-ver/crates/c2-core`, `c2-formats`, and `c2-vfs` contain the reusable
  game logic, parsers, and data access. `c2-platform` currently contains no
  usable backend interface; do not assume a new renderer can simply implement
  existing traits. The PC and 3DS frontends each own substantial game glue.
- The 3DS cooker already handles MEE overlays, Ice Age menu art and snow, and
  other data options. Its `C2PK` container holds game files and `C2TX` textures;
  those textures are specifically tiled for the 3DS PICA200. A Wii U must not
  interpret them as GX2 textures. Reuse the container and common cooking
  logic only after verifying compatibility; add a distinct texture encoding
  or use decoded source textures initially.
- Shared code uses Rust `std`, including file I/O and mutexes in the cooked
  VFS. A bare-metal `core`/`alloc` build alone cannot run it. Proving a suitable
  Rust standard library and filesystem implementation is the first technical
  gate; otherwise evaluate a narrowly scoped `no_std`/platform abstraction or
  an alternative runtime before committing to the port architecture.
- The Wii U CPU is big-endian and 32-bit. Audit all binary parsing, save data,
  packed colors, PCM, GPU uploads, casts and shader inputs; explicit file
  byte order does not by itself guarantee correct GPU byte order. The `C2PK`
  index uses 32-bit offsets, so pack-size limits also need verification.
- The Rust/WUT boot probe has been built with the devkitPro Docker image and
  its message was confirmed in Cemu. A playable hunt has since been confirmed on
  real hardware under Aroma. See [the Wii U gameplan](../wiiu-ver/gameplan.md) and
  [local investigation archive information](../wiiu-ver/README.md#local-archives-and-captures).

## Toolchain and platform research

- [devkitPro WUT](https://github.com/devkitPro/wut) provides the Wii U
  homebrew SDK, system headers, libraries and RPX tooling. Its recommended
  installation uses devkitPro pacman and the `wiiu-dev` package. Use the
  official setup instructions for the host OS; record installed versions.
- [rust-wiiu/wut](https://github.com/rust-wiiu/wut) is an archived Rust bindings
  project with a custom PowerPC target; [rust-wiiu](https://github.com/rust-wiiu)
  describes its current work as experimental. Neither establishes that this game's
  `std` and dependencies work: check the project's documented toolchain,
  runtime, maintenance and license, pin a tested revision, and prove it in a
  small executable. Avoid assuming the 3DS nightly configuration transfers.
- [WUT's GX2 samples and libraries](https://github.com/devkitPro/wut) are the
  starting point for native graphics and application lifecycle. The
  [devkitPro SDL fork](https://github.com/devkitPro/SDL) is worth evaluating
  for input, audio and window setup, but its Wii U rendering capabilities and
  Rust integration need a prototype; SDL's 2D renderer is not a substitute for
  the game's 3D pipeline. Prefer GX2 for the initial 3D investigation.
- Test in an emulator where practical and on actual hardware; emulator success
  alone does not establish graphics, audio, lifecycle or performance parity.
  [Decaf](https://github.com/decaf-emu/decaf-emu) is one research emulator.

## Milestones and gates

1. **Toolchain spike.** Install or locate `wiiu-dev`, establish a reproducible
   pinned Rust/WUT build, and produce an RPX displaying a message and exiting
   cleanly. Verify startup, allocator, panic behavior, controller input and
   SD access on hardware. Document exact commands and versions. Gate: a
   repeatable build and boot, not just a host compilation.
2. **Shared-code feasibility.** Compile `c2-formats`, `c2-vfs`, and `c2-core`
   for the target. Exercise allocation, file reads/seeks and synchronization.
   Run synthetic little-endian format and pack fixtures on PowerPC, including
   representative signed values and floating-point fields. Resolve runtime and
   endian issues before importing the frontend. Gate: same parsed values and
   simulation checkpoints as host tests, within documented float tolerance.
3. **Data pipeline.** Open a user-supplied pack from SD, with useful errors and
   separate writable saves. Extract platform-neutral cooker work where it makes
   sense; define a Wii U profile and identify its texture format explicitly.
   Preserve MEE overlays, Ice Age data, recipes and pack selection. Validate
   pack bounds and use synthetic fixtures for automated checks. Gate: inspect
   equivalent asset inventories on host and Wii U for all three game types.
4. **Vertical rendering slice.** Bring up GX2 and present on TV and GamePad;
   implement a minimal terrain, texture, camera and depth path, then models,
   fog, sky, sprites and UI. Start with a synthetic scene and then a user's
   area. Investigate shader build tooling, alignment, cache coherency and
   resource lifetime using WUT examples. Gate: navigate an area with stable
   visuals and measured frame times on hardware.
5. **Playable hunt.** Connect the shared simulation and the needed frontend
   behavior: menu, selection, AI, weapons, HUD, sound, saves, pause and exit.
   Map movement and aim to the GamePad sticks and expose configurable controls;
   choose useful GamePad screen behavior after the basic mirrored display
   works. Handle foreground/background transitions and clean shutdown. Gate:
   complete a hunt and reload a save on hardware.
6. **Compatibility and release.** Exercise C2, Ice Age and MEE data and
   representative add-ons, including variants, spawn tables, audio and saves.
   Compare with PC behavior, profile memory and frame times on real hardware,
   and tune based on measurements. Add reproducible packaging, installation
   instructions and regression coverage; do not redistribute game assets.

Keep each milestone independently reviewable. If the Rust runtime gate fails,
record the failure and evaluate the cost of making shared crates portable
before investing in graphics or a full frontend. The exact SD layout, memory
budgets, frame-rate target, Pro Controller support and secondary-screen design
remain decisions to make after the first hardware measurements.
