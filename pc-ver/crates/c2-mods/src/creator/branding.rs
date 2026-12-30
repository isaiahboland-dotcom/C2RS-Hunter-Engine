//! Branding assets (menu pictures, texts, sounds, themes), asset importers
//! (PNG/TGA -> 16-bit RGB555 TGA, WAV -> vanilla 22050 Hz mono 16-bit PCM),
//! and C2RS sidecar file helpers.

use std::io::Cursor;
use std::path::Path;

use c2_formats::{tga, wav};
use serde::{Deserialize, Serialize};

use crate::{io, ModError};

/// A menu image slot mapped to a project-relative path.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MenuPicSlot {
    pub slot_name: String,
    pub rel_path: String,
}

/// A menu text file entry persisted at `<root>/<rel_path>`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MenuTextEntry {
    pub rel_path: String,
    pub content: String,
}

/// A menu audio slot mapped to a project-relative path.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MenuSoundSlot {
    pub slot_name: String,
    pub rel_path: String,
}

/// Menu branding and optional C2RS theme configuration.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BrandingConfig {
    pub menu_pics: Vec<MenuPicSlot>,
    pub menu_texts: Vec<MenuTextEntry>,
    pub menu_sounds: Vec<MenuSoundSlot>,
    pub theme_toml: Option<String>,
}

/// C2RS sidecar script texts stored under `HUNTDAT/`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct C2rsSidecars {
    pub rules_txt: String,
    pub behavior_txt: String,
    pub predation_txt: String,
    pub flee_txt: String,
    pub map_rules_txt: String,
}

impl C2rsSidecars {
    /// Returns `true` when all sidecar texts are empty.
    pub fn is_empty(&self) -> bool {
        self.rules_txt.is_empty()
            && self.behavior_txt.is_empty()
            && self.predation_txt.is_empty()
            && self.flee_txt.is_empty()
            && self.map_rules_txt.is_empty()
    }
}

pub const TEMPLATE_RULES_TXT: &str = "\
# C2RS Hunt Rules (_RULES.TXT)
# Add custom gameplay rule overrides here.
";

pub const TEMPLATE_BEHAVIOR_TXT: &str = "\
# C2RS AI Behavior Overrides (_BEHAVIOR.TXT)
# Configure animal patrol, alert, and attack parameters.
";

pub const TEMPLATE_PREDATION_TXT: &str = "\
# C2RS Predation Table (_PREDATION.TXT)
# Define predator-prey relationships between species.
";

pub const TEMPLATE_FLEE_TXT: &str = "\
# C2RS Flee Rules (_FLEE.TXT)
# Configure which species flee from threats or shots.
";

pub const TEMPLATE_MAP_RULES_TXT: &str = "\
# C2RS Map Rules (_WORLD.TXT)
# Configure map-wide environmental and hunt rules.
";

pub const TEMPLATE_THEME_TOML: &str = "\
# C2RS Menu Theme (theme.toml)
[theme]
name = \"Custom Theme\"
accent = \"#d89a3c\"
background = \"#121614\"
";

/// Pack 8-bit RGB into RGB555, clamping opaque near-black pixels away from
/// the `0x0000` colorkey to `0x0001`.
fn pack_rgb555_safe(r: u8, g: u8, b: u8, a: u8) -> u16 {
    if a == 0 {
        return 0x0000;
    }
    let packed = (u16::from(r >> 3) << 10) | (u16::from(g >> 3) << 5) | u16::from(b >> 3);
    let col = if packed == 0 { 0x0001 } else { packed };
    if a >= 128 {
        col | 0x8000
    } else {
        col
    }
}

/// Decode a PNG or TGA image at `src_path` and write it as a vanilla 16-bit
/// RGB555 bottom-up TGA at `dst_tga`, protecting opaque near-black pixels
/// from the `0x0000` colorkey. Returns `(width, height)`.
pub fn import_image_as_tga(src_path: &Path, dst_tga: &Path) -> Result<(u32, u32), ModError> {
    let raw = std::fs::read(src_path).map_err(io(src_path))?;
    let ext = src_path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    let pic = if ext == "png" || raw.starts_with(b"\x89PNG\r\n\x1a\n") {
        let mut decoder = png::Decoder::new(Cursor::new(&raw));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().map_err(|e| ModError::Manifest {
            path: src_path.to_path_buf(),
            message: format!("invalid PNG header: {e}"),
        })?;
        let buf_len = reader.output_buffer_size().unwrap_or(0);
        let mut buf = vec![0u8; buf_len];
        let info = reader
            .next_frame(&mut buf)
            .map_err(|e| ModError::Manifest {
                path: src_path.to_path_buf(),
                message: format!("failed to decode PNG frame: {e}"),
            })?;
        let bytes = &buf[..info.buffer_size()];
        let width = info.width as usize;
        let height = info.height as usize;

        let pixels: Vec<u16> = match info.color_type {
            png::ColorType::Rgba => {
                let (chunks, _) = bytes.as_chunks::<4>();
                chunks
                    .iter()
                    .map(|p| pack_rgb555_safe(p[0], p[1], p[2], p[3]))
                    .collect()
            }
            png::ColorType::Rgb => {
                let (chunks, _) = bytes.as_chunks::<3>();
                chunks
                    .iter()
                    .map(|p| pack_rgb555_safe(p[0], p[1], p[2], 255))
                    .collect()
            }
            png::ColorType::GrayscaleAlpha => {
                let (chunks, _) = bytes.as_chunks::<2>();
                chunks
                    .iter()
                    .map(|p| pack_rgb555_safe(p[0], p[0], p[0], p[1]))
                    .collect()
            }
            png::ColorType::Grayscale => bytes
                .iter()
                .map(|&g| pack_rgb555_safe(g, g, g, 255))
                .collect(),
            png::ColorType::Indexed => {
                return Err(ModError::Manifest {
                    path: src_path.to_path_buf(),
                    message: "indexed PNG was not expanded".to_string(),
                });
            }
        };

        tga::Picture {
            width,
            height,
            pixels,
        }
    } else {
        let mut parsed = tga::parse(&raw)?;
        for px in &mut parsed.pixels {
            if (*px & 0x7FFF) == 0 && (*px & 0x8000) != 0 {
                *px = 0x8001;
            }
        }
        parsed
    };

    if let Some(parent) = dst_tga.parent() {
        std::fs::create_dir_all(parent).map_err(io(parent))?;
    }
    std::fs::write(dst_tga, tga::write(&pic)).map_err(io(dst_tga))?;
    Ok((pic.width as u32, pic.height as u32))
}

/// Parse a WAV file at `src_path`, resample to vanilla 22050 Hz mono 16-bit PCM,
/// and write the result to `dst_wav`. Returns the PCM byte length written.
pub fn import_audio_as_vanilla_wav(src_path: &Path, dst_wav: &Path) -> Result<usize, ModError> {
    let raw = std::fs::read(src_path).map_err(io(src_path))?;
    let parsed = wav::parse(&raw)?;
    let pcm = wav::to_vanilla_pcm(&parsed)?;
    let pcm_len = pcm.len();
    if let Some(parent) = dst_wav.parent() {
        std::fs::create_dir_all(parent).map_err(io(parent))?;
    }
    std::fs::write(dst_wav, wav::write_vanilla(&pcm)).map_err(io(dst_wav))?;
    Ok(pcm_len)
}

type SidecarGetter = fn(&C2rsSidecars) -> &str;
type SidecarGetterMut = fn(&mut C2rsSidecars) -> &mut String;
type SidecarEntry = (&'static str, SidecarGetter, SidecarGetterMut);

const SIDECAR_MAP: &[SidecarEntry] = &[
    ("_RULES.TXT", |s| &s.rules_txt, |s| &mut s.rules_txt),
    (
        "_BEHAVIOR.TXT",
        |s| &s.behavior_txt,
        |s| &mut s.behavior_txt,
    ),
    (
        "_PREDATION.TXT",
        |s| &s.predation_txt,
        |s| &mut s.predation_txt,
    ),
    ("_FLEE.TXT", |s| &s.flee_txt, |s| &mut s.flee_txt),
    ("_WORLD.TXT", |s| &s.map_rules_txt, |s| &mut s.map_rules_txt),
];

/// Write non-empty C2RS sidecar files under `<root>/HUNTDAT/`.
pub fn write_sidecars(root: &Path, sidecars: &C2rsSidecars) -> Result<(), ModError> {
    if sidecars.is_empty() {
        return Ok(());
    }
    let huntdat = root.join("HUNTDAT");
    std::fs::create_dir_all(&huntdat).map_err(io(&huntdat))?;
    for &(name, get, _) in SIDECAR_MAP {
        let text = get(sidecars);
        if !text.is_empty() {
            let path = huntdat.join(name);
            std::fs::write(&path, text).map_err(io(&path))?;
        }
    }
    Ok(())
}

/// Read any existing C2RS sidecar files from `<root>/HUNTDAT/`.
pub fn read_sidecars(root: &Path) -> C2rsSidecars {
    let huntdat = root.join("HUNTDAT");
    let mut out = C2rsSidecars::default();
    for &(name, _, get_mut) in SIDECAR_MAP {
        if let Some(path) = crate::pack::find_path(&huntdat, name) {
            if let Ok(text) = std::fs::read_to_string(&path) {
                *get_mut(&mut out) = text;
            }
        }
    }
    out
}
