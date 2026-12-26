# Setting Previews Implementation Plan

Architecture audit and implementation plan for adding localized, media-backed setting previews across the PC and Android launchers (and optionally in-game option rows).

Schema manifest: [`assets/setting_previews.toml`](../assets/setting_previews.toml).

---

## 1. Architecture Summary (PC & Android)

### Shared Launcher Codebase
Both PC and Android launchers are compiled from the same Rust crate (`pc-ver/crates/c2-launcher`), built on `eframe` / `egui` `0.38.0`:
- **PC launcher**: `Mode::Full` (`pc-ver/crates/c2-launcher/src/lib.rs:47-60`).
- **Android launcher**: `android-ver/c2-android` depends on `c2-launcher` with `features = ["hands-editor"]` (`android-ver/c2-android/Cargo.toml:30-35`) and runs `Mode::Phone` inside `eframe`'s `android-native-activity` + `wgpu` backend.
- **In-game menus (PC & Android)**: Both run `c2-pc`. Option lists live in `pc-ver/crates/c2-pc/src/menu/options.rs` (`GAME_OPTS`, `VIDEO_OPTS`, `MOUSE_OPTS`) and the DHC OS terminal options tab in `pc-ver/crates/c2-pc/src/menu/terminal/option_rows.rs`.
- **Workspace lints**: `pc-ver/Cargo.toml:55-61` sets `unsafe_code = "deny"`, `clippy::unwrap_used = "deny"`, and `clippy::expect_used = "deny"`.

### Settings Storage Layers
1. **Per-instance recipe TOML (`recipes/*.toml`)**: Defined in `c2-mods/src/recipe.rs` (`Settings`), `c2-mods/src/rules.rs` (`Rules`, `Locks`, `Survival`), `c2-mods/src/hunt.rs` (`Hunt`), `c2-mods/src/dhc.rs` (`Dhc`), and `c2-mods/src/world.rs` (`World`, `Mission`). Built into `HUNTDAT/_RULES.TXT`, `_DHC.TXT`, `_WORLD.TXT` (per-map rules), `_HANDS.TXT`, and `_MOBILE_CARDS.TXT`.
2. **Global player settings (`c2rs.cfg`)**: Plain `key = value` file parsed/written by `c2-pc/src/settings.rs` (`PcSettings`) and mirrored by `c2-launcher/src/game_cfg.rs`.
3. **Per-instance player settings (`instance.cfg`)**: Stored beside each instance's saves (`c2-pc/src/settings_instance.rs`, `c2-launcher/src/game_cfg.rs:34-36`); currently overrides `dhc_terminal`, `dhc_theme`, `touch_colour`, and `multi_trophy_room`.
4. **Launcher UI config (`launcher.toml`)**: `c2-launcher/src/config.rs` (`Config`), mirroring active recipe toggles (`survival`, `survival_setup`, `survival_budget`, `advanced_dhc_ui`) while editing.

### PC vs Android UI Parity
- **Instance Editor → Base game tab** (`c2-launcher/src/app/edit.rs:130-169`): Menu style (DHC OS Terminal, Advanced DHC OS UI Always On), Game modes (Survival Mode), Multi-Trophy Room, Multiplayer.
- **Instance Editor → Advanced tab** (`c2-launcher/src/recipe_edit.rs:596-672`, `advanced_panels` at `759-793`):
  - **PC (`Mode::Full`)**: Gated behind Settings → Advanced → `"Show the Advanced tab in the instance editor"` (`cfg.show_advanced`). Shows 16 panels including `Hunt` and `Dhc`.
  - **Android (`Mode::Phone`)**: Always visible. Shows 8 panels only (`BaseParts`, `MobileLayout`, `Times`, `Locks`, `Gear`, `Weapons`, `Hands`, `Missions`). Omits `Spawn`, `Predation`, `Behavior`, `Flee`, `Hunt`, `World`, `Ecosystem`, and `Dhc`.
- **Launcher Settings → Advanced** (`c2-launcher/src/app/settings.rs:207-295`): Hosts `show_advanced` (PC only) and **Overhauled graphics** (both PC and Phone).
- **Existing tooltip helper**: `c2-launcher/src/app.rs:319-332` provides `help(ui, text)` and `hover_or_note(ui, control, text)` (`.on_hover_text` on PC, inline `ui.small(...)` on Phone).

### TOML Convention
Workspace crates already depend on `toml = "1.1.8"`, `serde = "1.0.219"`, `serde_ignored = "0.1.14"`, and `toml_edit = "0.25.17"` (`pc-ver/Cargo.toml:30-32`). `c2-launcher/Cargo.toml:26-29` already depends on `serde`, `serde_json`, and `toml`.

---

## 2. Exact Setting Key Matrix (15 Settings)

| # | Manifest `id` | Exact Key(s) & Storage | Struct Field & Type | Default | UI Location(s) | Audit Notes |
|---|---|---|---|---|---|---|
| 1 | `mobile_card_layout` | `[settings] mobile_card_layout` → `HUNTDAT/_MOBILE_CARDS.TXT` | `Settings::mobile_card_layout: bool` (`c2-mods/src/recipe.rs:110`) | `false` | Launcher Advanced (`MobileLayout`, `recipe_edit.rs:619-625`) | Preview mode `toggle`, badge `"Android APK Base Only"`. Not gated in launcher UI; gated at runtime in `c2-pc/src/menu/mobile/comb.rs:90-92` on `self.kit.is_some()`. |
| 2 | `advanced_observer` | `c2rs.cfg`: `advanced_observer`; lock `[settings.rules.locks] advanced_observer` | `PcSettings::advanced_observer: i32` (`settings.rs:185`); `Locks::advanced_observer: Option<bool>` | `0` / `None` | In-game `options.rs:45`; Launcher `Locks` (`recipe_edit/rules.rs:32-37`) | PC & Android. Disabled in Play Vanilla. |
| 3 | `all_huntable` | `c2rs.cfg`: `all_huntable`; lock `[settings.rules.locks] all_huntable` | `PcSettings::all_huntable: i32` (`settings.rs:169`); `Locks::all_huntable: Option<bool>` | `0` / `None` | In-game `options.rs:36`; Launcher `Locks` (`recipe_edit/rules.rs:56-61`) | PC & Android. Disabled in Play Vanilla. |
| 4 | `secret_radar` | `c2rs.cfg`: `secret_radar`; lock `[settings.rules.locks] secret_radar` | `PcSettings::secret_radar: i32` (`settings.rs:193`); `Locks::secret_radar: Option<bool>` | `0` / `None` | In-game `options.rs:47`; Launcher `Locks` (`recipe_edit/rules.rs:68-71`) | **Doc discrepancy**: `settings.rs:191` comment says `1 = on, the default`, but `Default::default()` at line `351` sets `secret_radar: 0` (verified by `instance_rules.rs:289`). |
| 5 | `blood` | `c2rs.cfg`: `blood`; lock `[settings.rules.locks] blood` | `PcSettings::blood: i32` (`settings.rs:79`); `Locks::blood: Option<bool>` | `1` / `None` | In-game `options.rs:34`; Launcher `Locks` (`recipe_edit/rules.rs:73-77`) | PC, Android, 3DS, Wii U, VR. Kept in Play Vanilla. |
| 6 | `death_animation` | `c2rs.cfg`: `death_animation`; lock `[settings.rules.locks] death_animation` | `PcSettings::death_anim: i32` (`settings.rs:81`); `Locks::death_animation: Option<bool>` | `1` / `None` | In-game `options.rs:35`; Launcher `Locks` (`recipe_edit/rules.rs:79-83`) | PC, Android, 3DS, Wii U, VR. Kept in Play Vanilla. |
| 7 | `scuba_gear` | `[settings.rules] scuba_gear` → `_RULES.TXT` `scuba` | `Rules::scuba_gear: bool` (`c2-mods/src/rules.rs:68`) | `false` | Launcher Advanced (`Gear`, `recipe_edit/rules.rs:208-225`) | PC & Android. Stripped in Play Vanilla. |
| 8 | `weapon_hands` | `[[settings.hands]]` → `HUNTDAT/_HANDS.TXT`; global `hands.txt` | `Settings::hands: Vec<ModelHands>` (`c2-mods/src/recipe.rs:116`) | `Vec::new()` | Launcher Advanced (`Hands`, `recipe_edit/hands.rs:193-250`) | Preview mode `toggle`, badge `"DHC OS Only"`. **In code**: list of per-model rules + 3D editor, not a bool; also consumed in `c2-pc/src/net/held_weapons.rs` (multiplayer) and `c2-vr`. |
| 9 | `hardcore_hunts` | `[settings.hunt]` (`enabled` + 12 fields) → `_RULES.TXT` `hunt` | `Settings::hunt: Option<Hunt>`, `Hunt::enabled: bool` (`c2-mods/src/hunt.rs:66`) | `None` (`false`) | Launcher Advanced (`Hunt`, `recipe_edit/hunt.rs:84-118`) | Preview mode `toggle` (`Disabled`/`Enabled`). **PC launcher only** today (`Mode::Phone` omits `Hunt`). |
| 10 | `dhc_os_terminal_rules` | `[settings.dhc]` → `HUNTDAT/_DHC.TXT` | `Settings::dhc: Option<Dhc>`, `Dhc::enabled: bool` (`c2-mods/src/dhc.rs:47`) | `None` (`false`) | Launcher Advanced (`Dhc`, `recipe_edit/dhc.rs:230-299`) | **Verified**: backed by `bool` (`Dhc::enabled`) + rich sub-editor (`discovery`, `licence_cost`, `animals`, `islands`, `map_groups`, `other_maps_color`, `theme`). **PC launcher only** today. |
| 11 | `missions` | `[[settings.world.missions]]` + `[settings.world.mission_rules]` → `HUNTDAT/_WORLD.TXT` | `World::missions: Vec<Mission>`, `World::enabled: bool` (`c2-mods/src/world.rs:58-77`) | `None` (empty) | Launcher Advanced (`Missions`, `recipe_edit/missions.rs:386-465`, `missions_touch.rs`) | **Verified**: non-toggle list/editor with no master bool on Missions itself → preview mode `showcase`. Requires `world.enabled == true` to build into map rules. Shown on PC & Android. |
| 12 | `survival_mode` | `[settings] offer_survival` + `[settings.rules.survival]`; `c2rs.cfg` `hardcore_survival_enabled` | `Settings::offer_survival: bool` (`recipe.rs:103`); `PcSettings::hardcore_survival: i32` (`settings.rs:201`) | `false` (in-game `1`) | Launcher Base game (`app/survival.rs:12-120`); in-game `options.rs:48` | **Verified**: backed by `bool` (`offer_survival`) + nested setup (`waves`, `animals`, `hardcore`, `survival_budget`). Forced on for Android APK bases. |
| 13 | `dhc_terminal` | `c2rs.cfg` & `instance.cfg`: `dhc_terminal` | `PcSettings::dhc_terminal: i32` (`settings.rs:226`); `game_cfg::DHC_TERMINAL` | `0` | Launcher Base game → Menu (`app/menu.rs:235-256`); in-game `options.rs:63` | PC & Android. Off in Play Vanilla. |
| 14 | `advanced_dhc_ui` | `[settings.rules] advanced_dhc_ui` → `_RULES.TXT`; `c2rs.cfg` `dhc_advanced` | `Rules::advanced_dhc_ui: bool` (`rules.rs:73`); `PcSettings::dhc_advanced: i32` (`settings.rs:243`) | `false` / `0` | Launcher Base game → Menu (`app/menu.rs:214-228`); in-game `options.rs:68,125` | PC & Android. Shown in launcher only when `dhc_terminal` is on. |
| 15 | `overhauled_graphics` | `c2rs.cfg`: `overhauled_graphics` (alias `rt_mode`) + `rt_tier` | `PcSettings::rt_mode: i32` (`settings.rs:268`); `PcSettings::rt_tier: i32` (`settings.rs:270`) | `0` / `1` | Launcher Settings → Advanced (`app/settings.rs:235-285`) | Preview mode `multi`. **Label note**: `c2-pc/src/rt.rs:23` and `app/settings.rs` label `rt_tier` values **`Low (0)` / `Standard (1)` / `High (2)`** (`"Standard"`, not `"Normal"`). Vulkan backend only. |

---

## 3. Media Bundling & Lightweight Playback Strategy

### Current Bundling State
- **PC (`tools/release_bundle.py:12-45`)**: Ships executables, docs, and tracked `recipes/*.toml`. Does not copy `assets/`.
- **Android (`android-ver/build-apk.sh:34-60`)**: Custom bash build (no Gradle) using `cargo`, `javac`, `d8`, `aapt2 link` (no `-A assets/`), `zipalign`, and `apksigner`. Does not bundle `assets/`.

### Recommended Bundling Approach
Package `assets/setting_previews.toml` and `assets/setting_previews/*` as **sidecar/APK assets** rather than `include_bytes!`:
- **PC**: Copy `assets/setting_previews.toml` and `assets/setting_previews/` alongside `c2-launcher` in `tools/release_bundle.py`.
- **Android**: Add the files to the APK via `aapt2 -A` or the zip step in `android-ver/build-apk.sh`, and read them via `android_activity::AndroidApp::asset_manager()`.
- This avoids inflating `libc2_android.so` (which is memory-mapped directly from the APK with `extractNativeLibs="false"`) and keeps executable/RAM footprint small.

### Recommended Playback Format
- **Primary recommendation: Animated WebP** (lossy, ~320×180, 10–15 fps, 2–3 s loops) decoded lazily on a background worker thread using a minimal pure-Rust decoder (e.g., `image-webp` / `webp-animation`).
  - Existing `c2-launcher/src/instances/art.rs:243-354` already uploads decoded RGBA8 frames via `egui::ColorImage::from_rgba_unmultiplied` + `TextureOptions::LINEAR`.
  - Reuse a **single `egui::TextureHandle`** per open preview (`TextureHandle::set(...)`) and drive animation with `ctx.request_repaint_after(frame_delay)` only while the preview is visible.
- **Zero-dependency fallback**: `png = "0.18.1"` is already a direct dependency of `c2-launcher` and supports APNG frames or PNG sprite sheets with `egui::Image::uv(...)`. Suitable if the clip set stays very small/short, though 5–10× larger than lossy animated WebP for typical gameplay captures.
- **Avoid MP4/WebM**: `egui` has no native video surface; embedding Android `MediaCodec`/`SurfaceView` over a NativeActivity `wgpu` surface or bundling FFmpeg/`dav1d` on PC adds heavy native build, ABI, license, and APK-size overhead.

---

## 4. Localization Integration

- **Storage & codegen**: 9 TOML files in `locales/{en,es,fr,de,pt_br,id,it,tl,nl}.toml` compiled by `pc-ver/crates/c2-core/build.rs` into `pub enum Key`, `TABLE`, and sorted `KEY_NAMES`.
- **Strict validation**: Build fails if non-English files contain unknown keys, if any key violates lowercase two-level `section.name`, or if `{n}` placeholders diverge from `en.toml`. Missing non-English keys automatically fall back to English.
- **Existing API**: `c2_core::text::{tr, trf, key_name}` (`pc-ver/crates/c2-core/src/text.rs`).

### Required Changes in Phase 2
1. Add a `[setting_previews]` section to `locales/en.toml` containing every `title_key`, `description_key`, `requirement_badge_key`, and `badge_key` referenced in `assets/setting_previews.toml`.
2. Add `Key::from_name(name: &str) -> Option<Key>` in `pc-ver/crates/c2-core/src/text.rs` using `generated::KEY_NAMES.binary_search(&name)` (zero-allocation, O(log N)).
3. Call `c2_core::text::set_lang(...)` at `c2-launcher` startup by reading `language` from `c2rs.cfg` (currently only `c2-pc/src/cli.rs:529` calls `set_lang`, so `c2-launcher` always renders English).
4. Add a unit test that loads `assets/setting_previews.toml` and asserts every localization key resolves via `Key::from_name`.

---

## 5. Platform-Specific Risks & Mitigations

| Risk | Platform | Mitigation |
|---|---|---|
| No hover interaction on touchscreens | Android (`Mode::Phone`) | Use an explicit info `(?)` button opening a modal/popup sheet rather than `.on_hover_ui(...)`, extending `hover_or_note` (`c2-launcher/src/app.rs:325-332`). |
| APK size & memory-mapped `.so` bloat | Android | Use lossy animated WebP (~320×180, 10–15 fps, 2–3 s) packaged in APK `assets/` rather than `include_bytes!` or lossless APNG. |
| UI-thread decode jank & GPU texture churn | PC & Android | Decode lazily on a background worker thread only when a preview opens, reuse one `TextureHandle` per preview, and drop/evict decoded frames when closed. |
| Battery drain from continuous repaint | Android (and laptops) | Call `ctx.request_repaint_after(frame_delay)` strictly while a preview card/sheet is open. |
| Advanced panel parity gap | Android (`Mode::Phone`) | `Hardcore Hunts` and `DHC OS Terminal Rules` are currently omitted from `advanced_panels(Mode::Phone)`; either keep them PC-only in preview wiring or decide separately whether to expose them on Phone. |
| Vulkan-only runtime behavior | PC & Android | `Overhauled Graphics` is a no-op on the GL backend (`c2-pc/src/settings.rs:261-262`, `app/settings.rs:436`); surface a backend note in its tooltip copy. |

---

## 6. Phased Implementation Roadmap

1. **Phase 1 (this commit)**: Architecture audit (`docs/setting-previews-plan.md`) and 15-item schema manifest (`assets/setting_previews.toml`).
2. **Phase 2 (localization & schema loader)**: Add `Key::from_name` in `c2-core`, add `[setting_previews]` entries to `locales/en.toml`, sync launcher startup language via `c2_core::text::set_lang`, and add a TOML manifest loader with unit tests.
3. **Phase 3 (preview widget & packaging)**: Implement the background-decoded animated WebP (or APNG fallback) `egui` preview player with hover card on PC and tap-to-open sheet on Android; update `tools/release_bundle.py` and `android-ver/build-apk.sh` to package `assets/setting_previews.toml` and `assets/setting_previews/`.
4. **Phase 4 (media & UI wiring)**: Capture/encode the 15 preview clip sets under `assets/setting_previews/`, wire triggers into launcher panels (and optionally in-game `options.rs` / DHC OS `option_rows.rs`), and verify on both PC and Android hardware.
