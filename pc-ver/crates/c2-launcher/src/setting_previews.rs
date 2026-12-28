//! Data-driven setting preview metadata registry and lazy background media
//! preloader.
//!
//! Metadata lives in `assets/setting_previews.toml` (`schema_version = 1`).
//! No preview media is read or decoded at launcher startup or when constructing
//! [`SettingPreviewRegistry`]; media is decoded lazily on a background worker
//! thread via [`PreviewPreloader::start`] only when a preview modal opens.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

use c2_core::text::{tr, Key};
use png::{BlendOp, ColorType, Decoder, DisposeOp, Transformations};
use serde::Deserialize;

/// Supported schema version for `assets/setting_previews.toml`.
pub const SCHEMA_VERSION: u32 = 1;

/// Repository-relative (and bundle-relative) path to the preview manifest.
pub const MANIFEST_REL_PATH: &str = "assets/setting_previews.toml";

/// PNG file signature (shared by PNG and APNG).
const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// Fallback frame delay when a frame omits or zeroes `delay_num`.
const DEFAULT_FRAME_DELAY: Duration = Duration::from_millis(100);

/// Defensive upper bound on decoded preview dimensions (pixels per axis).
const MAX_DIMENSION: u32 = 4096;

/// How a setting preview presents its variants in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewMode {
    /// Two-state switch preview (e.g. OFF / ON or Disabled / Enabled).
    Toggle,
    /// Multi-option preview (e.g. High / Standard / Low).
    Multi,
    /// Single showcase clip with no toggle switch (e.g. Missions).
    Showcase,
}

/// One media variant inside a [`SettingPreviewEntry`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PreviewVariant {
    /// Stable identifier within the entry (e.g. `"off"`, `"on"`, `"high"`).
    pub id: String,
    /// Fallback corner badge label if localization lookup fails.
    pub badge: String,
    /// Localization key (`section.name`) for the corner badge label.
    pub badge_key: String,
    /// Relative asset path to the preview media (e.g. `.webp`; falls back to `.png`).
    pub media: String,
    /// Optional `rt_tier` value mapped to this variant (`overhauled_graphics`).
    #[serde(default)]
    pub rt_tier: Option<i32>,
}

impl PreviewVariant {
    /// Localized corner badge label, falling back to [`Self::badge`].
    pub fn badge_text(&self) -> &str {
        localized(&self.badge_key, &self.badge)
    }
}

/// Metadata for a single previewable setting.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SettingPreviewEntry {
    /// Manifest identifier (e.g. `"mobile_card_layout"`).
    pub id: String,
    /// Canonical setting key (e.g. `"settings.mobile_card_layout"`, `"blood"`).
    pub setting_key: String,
    /// Storage layer tag from the manifest.
    pub storage: String,
    /// Platforms where the setting applies.
    pub platforms: Vec<String>,
    /// Localization key (`section.name`) for the modal title.
    pub title_key: String,
    /// Localization key (`section.name`) for the modal description.
    pub description_key: String,
    /// Preview presentation mode.
    pub mode: PreviewMode,
    /// Optional fallback requirement badge (e.g. `"DHC OS Only"`).
    #[serde(default)]
    pub requirement_badge: Option<String>,
    /// Optional localization key (`section.name`) for the requirement badge.
    #[serde(default)]
    pub requirement_badge_key: Option<String>,
    /// Variants available for this preview.
    pub variants: Vec<PreviewVariant>,
}

impl SettingPreviewEntry {
    /// Localized modal title, falling back to [`Self::id`].
    pub fn title(&self) -> &str {
        localized(&self.title_key, &self.id)
    }

    /// Localized modal description, falling back to `""`.
    pub fn description(&self) -> &str {
        localized(&self.description_key, "")
    }

    /// Localized requirement badge, if this entry has one.
    pub fn requirement_badge_text(&self) -> Option<&str> {
        match (&self.requirement_badge_key, &self.requirement_badge) {
            (Some(key), Some(fallback)) => Some(localized(key, fallback)),
            (Some(key), None) => Key::from_name(key).map(tr).filter(|s| !s.is_empty()),
            (None, Some(fallback)) => Some(fallback.as_str()),
            (None, None) => None,
        }
    }
}

#[derive(Deserialize)]
struct ManifestFile {
    schema_version: u32,
    #[serde(default)]
    previews: Vec<SettingPreviewEntry>,
}

/// Registry of setting preview metadata parsed from `assets/setting_previews.toml`.
///
/// Constructing this registry never touches or decodes preview media files.
#[derive(Debug, Clone, Default)]
pub struct SettingPreviewRegistry {
    entries: Vec<SettingPreviewEntry>,
    by_setting_key: HashMap<String, usize>,
    by_id: HashMap<String, usize>,
}

impl SettingPreviewRegistry {
    /// Creates an empty registry with no entries.
    pub fn empty() -> Self {
        Self::default()
    }

    /// Parses a manifest TOML string, rejecting unsupported schema versions or
    /// duplicate identifiers.
    pub fn from_toml_str(text: &str) -> Result<Self, String> {
        let parsed: ManifestFile =
            toml::from_str(text).map_err(|e| format!("invalid setting_previews.toml: {e}"))?;
        if parsed.schema_version != SCHEMA_VERSION {
            return Err(format!(
                "unsupported setting_previews schema_version {} (expected {SCHEMA_VERSION})",
                parsed.schema_version
            ));
        }

        let mut by_setting_key = HashMap::with_capacity(parsed.previews.len());
        let mut by_id = HashMap::with_capacity(parsed.previews.len());
        for (idx, entry) in parsed.previews.iter().enumerate() {
            if by_id.insert(entry.id.clone(), idx).is_some() {
                return Err(format!("duplicate preview id `{}`", entry.id));
            }
            if by_setting_key
                .insert(entry.setting_key.clone(), idx)
                .is_some()
            {
                return Err(format!(
                    "duplicate preview setting_key `{}`",
                    entry.setting_key
                ));
            }
        }

        Ok(Self {
            entries: parsed.previews,
            by_setting_key,
            by_id,
        })
    }

    /// Loads `assets/setting_previews.toml` relative to `root` without reading
    /// any preview media files.
    pub fn load_from_root(root: &Path) -> Result<Self, String> {
        let bytes = read_asset_bytes(root, MANIFEST_REL_PATH).ok_or_else(|| {
            format!(
                "missing setting preview manifest at {}",
                root.join(MANIFEST_REL_PATH).display()
            )
        })?;
        let text = String::from_utf8(bytes)
            .map_err(|e| format!("setting_previews.toml is not valid UTF-8: {e}"))?;
        Self::from_toml_str(&text)
    }

    /// Looks up a preview entry by canonical `setting_key`.
    pub fn get(&self, setting_key: &str) -> Option<&SettingPreviewEntry> {
        self.by_setting_key
            .get(setting_key)
            .and_then(|&i| self.entries.get(i))
    }

    /// Looks up a preview entry by manifest `id`.
    pub fn get_by_id(&self, id: &str) -> Option<&SettingPreviewEntry> {
        self.by_id.get(id).and_then(|&i| self.entries.get(i))
    }

    /// Returns all entries in manifest order.
    pub fn entries(&self) -> &[SettingPreviewEntry] {
        &self.entries
    }
}

/// Resolves a localization key (`section.name`) via `c2_core::text`, falling
/// back to `fallback` if the key is missing or empty.
pub fn localized<'a>(key: &str, fallback: &'a str) -> &'a str {
    Key::from_name(key)
        .map(tr)
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback)
}

/// Returns the default asset root directory without loading or decoding any
/// media files.
pub fn default_asset_root() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().skip(1).take(5) {
            if ancestor.join(MANIFEST_REL_PATH).is_file() {
                return ancestor.to_path_buf();
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        for ancestor in cwd.ancestors().take(4) {
            if ancestor.join(MANIFEST_REL_PATH).is_file() {
                return ancestor.to_path_buf();
            }
        }
        return cwd;
    }
    PathBuf::from(".")
}

/// A single composited RGBA8 animation frame.
#[derive(Debug, Clone)]
pub struct DecodedFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub delay: Duration,
}

/// A decoded still image or animated clip.
#[derive(Debug, Clone)]
pub struct DecodedClip {
    pub frames: Vec<DecodedFrame>,
    /// Number of times to loop (`0` means loop forever per APNG spec).
    pub num_plays: u32,
}

/// Result of attempting to load and decode one preview variant's media.
#[derive(Debug, Clone)]
pub enum VariantMedia {
    Ready(DecodedClip),
    Unavailable,
}

/// Loads and decodes a single variant's media relative to `asset_root`.
///
/// Tries the exact `rel_path` first; if missing or unreadable, tries a `.png`
/// sibling (`with_extension("png")`). Any missing, unreadable, corrupt, or
/// unsupported file returns [`VariantMedia::Unavailable`] without panicking or
/// logging spam.
pub fn load_variant_media(asset_root: &Path, rel_path: &str) -> VariantMedia {
    let exact = read_asset_bytes(asset_root, rel_path);
    if let Some(bytes) = exact {
        if let Some(clip) = decode_media_bytes(&bytes) {
            return VariantMedia::Ready(clip);
        }
    }

    let png_sibling = Path::new(rel_path).with_extension("png");
    if let Some(png_rel) = png_sibling.to_str() {
        if png_rel != rel_path {
            if let Some(bytes) = read_asset_bytes(asset_root, png_rel) {
                if let Some(clip) = decode_media_bytes(&bytes) {
                    return VariantMedia::Ready(clip);
                }
            }
        }
    }

    VariantMedia::Unavailable
}

fn read_asset_bytes(asset_root: &Path, rel_path: &str) -> Option<Vec<u8>> {
    #[cfg(target_os = "android")]
    {
        if let Some(bytes) = read_android_asset(rel_path) {
            return Some(bytes);
        }
    }
    std::fs::read(asset_root.join(rel_path)).ok()
}

/// Maps a repository-relative asset path (e.g. `"assets/setting_previews.toml"`)
/// to the path relative to the APK's `assets/` root expected by Android's
/// `AssetManager::open`.
pub fn android_asset_path(rel_path: &str) -> &str {
    rel_path.strip_prefix("assets/").unwrap_or(rel_path)
}

#[cfg(target_os = "android")]
fn read_android_asset(rel_path: &str) -> Option<Vec<u8>> {
    use std::ffi::CString;
    use std::io::Read;

    let app = crate::phone::app()?;
    let asset_rel = android_asset_path(rel_path);
    let c_path = CString::new(asset_rel).ok()?;
    let mut asset = app.asset_manager().open(&c_path)?;
    let mut buf = Vec::new();
    asset.read_to_end(&mut buf).ok()?;
    Some(buf)
}

mod webp;

/// Decodes PNG, APNG or WebP bytes (detected by magic header) into a [`DecodedClip`].
pub fn decode_media_bytes(bytes: &[u8]) -> Option<DecodedClip> {
    if bytes.starts_with(PNG_MAGIC) {
        return decode_png_or_apng(bytes);
    }
    if webp::is_webp(bytes) {
        return webp::decode(bytes);
    }
    None
}

fn decode_png_or_apng(bytes: &[u8]) -> Option<DecodedClip> {
    let mut decoder = Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;

    let info = reader.info();
    let canvas_w = info.width;
    let canvas_h = info.height;
    if canvas_w == 0 || canvas_h == 0 || canvas_w > MAX_DIMENSION || canvas_h > MAX_DIMENSION {
        return None;
    }

    let canvas_len = (canvas_w as usize)
        .checked_mul(canvas_h as usize)?
        .checked_mul(4)?;
    let mut canvas = vec![0u8; canvas_len];

    let anim = info.animation_control();
    let num_plays = anim.map_or(0, |a| a.num_plays);
    let expected_frames = anim.map_or(1, |a| a.num_frames.max(1));

    let buf_size = reader.output_buffer_size()?;
    let mut raw_buf = vec![0u8; buf_size];
    let mut frames = Vec::with_capacity(expected_frames.min(64) as usize);

    for _ in 0..expected_frames {
        let out_info = match reader.next_frame(&mut raw_buf) {
            Ok(i) => i,
            Err(_) => {
                if frames.is_empty() {
                    return None;
                }
                break;
            }
        };

        let fctl = reader.info().frame_control().copied();
        let (x_off, y_off, frame_w, frame_h, dispose, blend, delay) = match fctl {
            Some(fc) => {
                let d = frame_delay(fc.delay_num, fc.delay_den);
                (
                    fc.x_offset,
                    fc.y_offset,
                    fc.width,
                    fc.height,
                    fc.dispose_op,
                    fc.blend_op,
                    d,
                )
            }
            None => (
                0,
                0,
                out_info.width,
                out_info.height,
                DisposeOp::None,
                BlendOp::Source,
                DEFAULT_FRAME_DELAY,
            ),
        };

        if frame_w == 0 || frame_h == 0 {
            continue;
        }
        let x_end = x_off.checked_add(frame_w)?;
        let y_end = y_off.checked_add(frame_h)?;
        if x_end > canvas_w || y_end > canvas_h {
            return None;
        }

        let prev_canvas = if matches!(dispose, DisposeOp::Previous) {
            Some(snapshot_rect(
                &canvas, canvas_w, x_off, y_off, frame_w, frame_h,
            ))
        } else {
            None
        };

        let src = raw_buf.get(..out_info.buffer_size())?;
        composite_frame(
            &mut canvas,
            canvas_w,
            src,
            out_info.color_type,
            x_off,
            y_off,
            frame_w,
            frame_h,
            blend,
        )?;

        frames.push(DecodedFrame {
            width: canvas_w,
            height: canvas_h,
            rgba: canvas.clone(),
            delay,
        });

        match dispose {
            DisposeOp::None => {}
            DisposeOp::Background => {
                clear_rect(&mut canvas, canvas_w, x_off, y_off, frame_w, frame_h)
            }
            DisposeOp::Previous => {
                if let Some(saved) = prev_canvas {
                    restore_rect(
                        &mut canvas,
                        canvas_w,
                        x_off,
                        y_off,
                        frame_w,
                        frame_h,
                        &saved,
                    );
                }
            }
        }
    }

    if frames.is_empty() {
        return None;
    }

    Some(DecodedClip { frames, num_plays })
}

fn frame_delay(delay_num: u16, delay_den: u16) -> Duration {
    if delay_num == 0 {
        return DEFAULT_FRAME_DELAY;
    }
    let den = if delay_den == 0 { 100 } else { delay_den };
    let nanos = (u64::from(delay_num) * 1_000_000_000) / u64::from(den);
    Duration::from_nanos(nanos)
}

fn snapshot_rect(canvas: &[u8], canvas_w: u32, x0: u32, y0: u32, w: u32, h: u32) -> Vec<u8> {
    let row_bytes = w as usize * 4;
    let mut out = vec![0u8; row_bytes * h as usize];
    for row in 0..h as usize {
        let src_start = ((y0 as usize + row) * canvas_w as usize + x0 as usize) * 4;
        let dst_start = row * row_bytes;
        if let (Some(src), Some(dst)) = (
            canvas.get(src_start..src_start + row_bytes),
            out.get_mut(dst_start..dst_start + row_bytes),
        ) {
            dst.copy_from_slice(src);
        }
    }
    out
}

fn restore_rect(canvas: &mut [u8], canvas_w: u32, x0: u32, y0: u32, w: u32, h: u32, saved: &[u8]) {
    let row_bytes = w as usize * 4;
    for row in 0..h as usize {
        let dst_start = ((y0 as usize + row) * canvas_w as usize + x0 as usize) * 4;
        let src_start = row * row_bytes;
        if let (Some(dst), Some(src)) = (
            canvas.get_mut(dst_start..dst_start + row_bytes),
            saved.get(src_start..src_start + row_bytes),
        ) {
            dst.copy_from_slice(src);
        }
    }
}

fn clear_rect(canvas: &mut [u8], canvas_w: u32, x0: u32, y0: u32, w: u32, h: u32) {
    let row_bytes = w as usize * 4;
    for row in 0..h as usize {
        let dst_start = ((y0 as usize + row) * canvas_w as usize + x0 as usize) * 4;
        if let Some(dst) = canvas.get_mut(dst_start..dst_start + row_bytes) {
            dst.fill(0);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn composite_frame(
    canvas: &mut [u8],
    canvas_w: u32,
    src: &[u8],
    color_type: ColorType,
    x0: u32,
    y0: u32,
    w: u32,
    h: u32,
    blend: BlendOp,
) -> Option<()> {
    let bpp = match color_type {
        ColorType::Rgba => 4,
        ColorType::Rgb => 3,
        ColorType::GrayscaleAlpha => 2,
        ColorType::Grayscale => 1,
        ColorType::Indexed => return None, // EXPAND transforms Indexed -> RGB/RGBA
    };
    let needed = (w as usize).checked_mul(h as usize)?.checked_mul(bpp)?;
    if src.len() < needed {
        return None;
    }

    for row in 0..h as usize {
        for col in 0..w as usize {
            let s_idx = (row * w as usize + col) * bpp;
            let [sr, sg, sb, sa] = match color_type {
                ColorType::Rgba => [src[s_idx], src[s_idx + 1], src[s_idx + 2], src[s_idx + 3]],
                ColorType::Rgb => [src[s_idx], src[s_idx + 1], src[s_idx + 2], 255],
                ColorType::GrayscaleAlpha => {
                    let g = src[s_idx];
                    [g, g, g, src[s_idx + 1]]
                }
                ColorType::Grayscale => {
                    let g = src[s_idx];
                    [g, g, g, 255]
                }
                ColorType::Indexed => return None,
            };

            let d_idx = ((y0 as usize + row) * canvas_w as usize + x0 as usize + col) * 4;
            let dst = canvas.get_mut(d_idx..d_idx + 4)?;
            match blend {
                BlendOp::Source => {
                    dst[0] = sr;
                    dst[1] = sg;
                    dst[2] = sb;
                    dst[3] = sa;
                }
                BlendOp::Over => {
                    if sa == 255 {
                        dst[0] = sr;
                        dst[1] = sg;
                        dst[2] = sb;
                        dst[3] = 255;
                    } else if sa > 0 {
                        let inv_a = 255 - u32::from(sa);
                        let sa_u = u32::from(sa);
                        let da_u = u32::from(dst[3]);
                        let out_a = sa_u + (da_u * inv_a) / 255;
                        let blend_ch = |src_c: u8, dst_c: u8| {
                            (u32::from(src_c) * sa_u + u32::from(dst_c) * da_u * inv_a / 255)
                                .checked_div(out_a)
                                .map(|v| v as u8)
                        };
                        if let (Some(r), Some(g), Some(b)) = (
                            blend_ch(sr, dst[0]),
                            blend_ch(sg, dst[1]),
                            blend_ch(sb, dst[2]),
                        ) {
                            dst[0] = r;
                            dst[1] = g;
                            dst[2] = b;
                            dst[3] = out_a.min(255) as u8;
                        }
                    }
                }
            }
        }
    }
    Some(())
}

/// Lazy modal-open background preloader for a single setting's preview variants.
pub struct PreviewPreloader;

impl PreviewPreloader {
    /// Spawns a single background thread (`preview-preload`) to decode every
    /// variant of `entry`. Dropping the returned [`PreloadHandle`] cancels any
    /// remaining work.
    pub fn start(entry: &SettingPreviewEntry, asset_root: PathBuf) -> PreloadHandle {
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let jobs: Vec<(String, String)> = entry
            .variants
            .iter()
            .map(|v| (v.id.clone(), v.media.clone()))
            .collect();
        let (tx, rx) = mpsc::channel();

        let spawned = thread::Builder::new()
            .name("preview-preload".into())
            .spawn(move || {
                for (id, media_rel) in jobs {
                    if worker_cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    let decoded = load_variant_media(&asset_root, &media_rel);
                    if worker_cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    if tx.send((id, decoded)).is_err() {
                        break;
                    }
                }
            });

        match spawned {
            Ok(join) => PreloadHandle {
                cancel,
                rx,
                results: HashMap::new(),
                finished: false,
                join: Some(join),
            },
            Err(_) => {
                let mut results = HashMap::new();
                for variant in &entry.variants {
                    results.insert(variant.id.clone(), VariantMedia::Unavailable);
                }
                PreloadHandle {
                    cancel,
                    rx,
                    results,
                    finished: true,
                    join: None,
                }
            }
        }
    }
}

/// Handle to an in-flight preview preload job. Cancels work when dropped.
pub struct PreloadHandle {
    cancel: Arc<AtomicBool>,
    rx: mpsc::Receiver<(String, VariantMedia)>,
    results: HashMap<String, VariantMedia>,
    finished: bool,
    join: Option<thread::JoinHandle<()>>,
}

impl PreloadHandle {
    /// Non-blocking poll: drains any completed variant results into local state.
    pub fn poll(&mut self) {
        if self.finished {
            return;
        }
        loop {
            match self.rx.try_recv() {
                Ok((id, media)) => {
                    self.results.insert(id, media);
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.finished = true;
                    break;
                }
            }
        }
    }

    /// Returns the decoded media for variant `id`, if it has finished loading.
    pub fn variant(&self, id: &str) -> Option<&VariantMedia> {
        self.results.get(id)
    }

    /// Whether the background thread has finished delivering all variants.
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Waits for the background thread to finish and returns all decoded variants.
    pub fn wait(mut self) -> HashMap<String, VariantMedia> {
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
        self.poll();
        std::mem::take(&mut self.results)
    }
}

impl Drop for PreloadHandle {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."))
    }

    #[test]
    fn manifest_parses_and_resolves_all_13_setting_keys() {
        let reg = SettingPreviewRegistry::load_from_root(&repo_root())
            .unwrap_or_else(|e| panic!("manifest should load: {e}"));
        assert_eq!(reg.entries().len(), 13);

        let expected_keys = [
            "settings.mobile_card_layout",
            "advanced_observer",
            "all_huntable",
            "secret_radar",
            "blood",
            "death_animation",
            "settings.hands",
            "settings.dhc.enabled",
            "settings.world.missions",
            "settings.offer_survival",
            "dhc_terminal",
            "settings.rules.advanced_dhc_ui",
            "overhauled_graphics",
        ];
        for key in expected_keys {
            assert!(
                reg.get(key).is_some(),
                "expected setting_key `{key}` to resolve"
            );
        }
        assert!(reg.get("does.not.exist").is_none());
        assert!(reg.get_by_id("does_not_exist").is_none());
    }

    #[test]
    fn android_asset_path_strips_assets_prefix() {
        assert_eq!(
            android_asset_path(MANIFEST_REL_PATH),
            "setting_previews.toml"
        );
        assert_eq!(
            android_asset_path("assets/setting_previews/mobile_card_layout_off.webp"),
            "setting_previews/mobile_card_layout_off.webp"
        );
        assert_eq!(
            android_asset_path("setting_previews/foo.png"),
            "setting_previews/foo.png"
        );
    }

    #[test]
    fn rejects_unsupported_schema_version() {
        let bad = "schema_version = 99\npreviews = []\n";
        assert!(SettingPreviewRegistry::from_toml_str(bad).is_err());
    }

    #[test]
    fn every_manifest_and_shared_modal_localization_key_resolves() {
        let reg = SettingPreviewRegistry::load_from_root(&repo_root())
            .unwrap_or_else(|e| panic!("manifest should load: {e}"));

        let shared_keys = [
            "setting_previews.hint_toggle",
            "setting_previews.hint_multi",
            "setting_previews.btn_cancel",
            "setting_previews.btn_save",
            "setting_previews.btn_close",
        ];
        for name in shared_keys {
            let key =
                Key::from_name(name).unwrap_or_else(|| panic!("shared modal key `{name}` missing"));
            assert!(!tr(key).is_empty(), "shared modal key `{name}` is empty");
        }

        for entry in reg.entries() {
            for name in [entry.title_key.as_str(), entry.description_key.as_str()] {
                let key = Key::from_name(name)
                    .unwrap_or_else(|| panic!("key `{name}` missing for `{}`", entry.id));
                assert!(!tr(key).is_empty(), "key `{name}` is empty");
            }
            if let Some(req_key) = &entry.requirement_badge_key {
                let key = Key::from_name(req_key)
                    .unwrap_or_else(|| panic!("req key `{req_key}` missing for `{}`", entry.id));
                assert!(!tr(key).is_empty(), "req key `{req_key}` is empty");
            }
            for variant in &entry.variants {
                let key = Key::from_name(&variant.badge_key).unwrap_or_else(|| {
                    panic!(
                        "badge key `{}` missing for `{}.{}`",
                        variant.badge_key, entry.id, variant.id
                    )
                });
                assert!(
                    !tr(key).is_empty(),
                    "badge key `{}` is empty",
                    variant.badge_key
                );
            }
        }
    }

    #[test]
    fn missing_and_corrupt_media_return_unavailable() {
        let root = repo_root();
        assert!(matches!(
            load_variant_media(&root, "assets/setting_previews/no_such_file.webp"),
            VariantMedia::Unavailable
        ));
        assert!(decode_media_bytes(b"not a valid image").is_none());
        assert!(
            decode_media_bytes(&[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', 0, 0])
                .is_none()
        );
    }

    #[test]
    fn preloader_decodes_stub_apng_clips_for_three_settings() {
        let root = repo_root();
        let reg = SettingPreviewRegistry::load_from_root(&root)
            .unwrap_or_else(|e| panic!("manifest should load: {e}"));

        for id in ["mobile_card_layout", "missions", "overhauled_graphics"] {
            let entry = reg
                .get_by_id(id)
                .unwrap_or_else(|| panic!("missing entry `{id}`"));
            let results = PreviewPreloader::start(entry, root.clone()).wait();
            assert_eq!(
                results.len(),
                entry.variants.len(),
                "expected all variants for `{id}`"
            );
            for variant in &entry.variants {
                match results.get(&variant.id) {
                    Some(VariantMedia::Ready(clip)) => {
                        assert!(
                            clip.frames.len() >= 2,
                            "expected multi-frame APNG for `{id}.{}`",
                            variant.id
                        );
                        for frame in &clip.frames {
                            assert!(frame.width > 0 && frame.height > 0);
                            assert_eq!(
                                frame.rgba.len(),
                                frame.width as usize * frame.height as usize * 4
                            );
                            assert!(!frame.delay.is_zero());
                        }
                    }
                    other => panic!(
                        "expected Ready clip for `{id}.{}`, got {:?}",
                        variant.id, other
                    ),
                }
            }
        }
    }
}
