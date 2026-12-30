//! Import an existing Carnivores mod (folder or `.zip` archive) into a new
//! C2RS Creator Suite project workspace without modifying the source.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use c2_formats::menu_txt::{parse_c2map, MenuData};
use c2_formats::res_txt::{c_atof, c_atoi, Block, ResTxt};
use c2_vfs::{is_safe_relative_path, Backend, DirBackend, ZipBackend};
use serde::{Deserialize, Serialize};

use super::branding::{self, MenuPicSlot, MenuSoundSlot, MenuTextEntry};
use super::export::{self, ExportTarget};
use super::tables::{
    AreaEntry, PackGroupEntry, RegionEntry, SnowEntry, SpawnGroupEntry, SpawnLinkEntry,
    SurvivalSpotEntry, TrophySpotEntry,
};
use super::{parse_bool, unquote, AnimalEntry, CreatorProject, ProjectKind, WeaponEntry};
use crate::manifest::{slug, Manifest};
use crate::pack::{find_path, DEFAULT_PACK_BUDGET};
use crate::walk::files as walk_files;
use crate::{io, ModError};

/// Options controlling how [`import_mod`] populates the new project workspace.
#[derive(Debug, Clone, Default)]
pub struct ImportOptions {
    /// Override the auto-detected [`ProjectKind`].
    pub kind_override: Option<ProjectKind>,
    /// Override the project display name.
    pub name_override: Option<String>,
    /// Override the project slug ID.
    pub id_override: Option<String>,
    /// Optional base game directory for diff mode: when set, unchanged files
    /// and `_RES.TXT` entries matching the base game are skipped.
    pub base_game: Option<PathBuf>,
}

/// Lightweight read-only preview of a mod source for confirmation dialogs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportPreview {
    pub suggested_name: String,
    pub suggested_id: String,
    pub detected_kind: ProjectKind,
    pub has_mod_toml: bool,
    pub has_res_txt: bool,
    pub has_menu_txt: bool,
    pub c2map_count: usize,
    pub car_count: usize,
}

/// Summary and diagnostics produced by [`import_mod`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ImportReport {
    pub kind: ProjectKindSerde,
    pub animals: usize,
    pub weapons: usize,
    pub areas: usize,
    pub spawn_groups: usize,
    pub pack_groups: usize,
    pub trophy_spots: usize,
    pub branding_assets: usize,
    pub sidecars: usize,
    pub loose_cars: Vec<String>,
    pub skipped_files: Vec<String>,
    pub passthrough_files: Vec<String>,
    pub warnings: Vec<String>,
}

// Local wrapper alias so ImportReport can derive Default cleanly.
pub type ProjectKindSerde = Option<ProjectKind>;

enum SourceKind {
    Dir,
    Zip,
}

struct OpenedSource {
    backend: Box<dyn Backend>,
    files: Vec<String>,
    kind: SourceKind,
    source_stem: String,
    warnings: Vec<String>,
    root_dir: Option<PathBuf>,
}

const SKIP_EXTENSIONS: &[&str] = &[
    "exe", "dll", "bat", "cmd", "com", "msi", "scr", "ocx", "so", "dylib", "3dsx", "cia", "log",
    "dmp", "pdb", "bak", "tmp", "mef", "ced",
];

const SKIP_FILENAMES: &[&str] = &[
    ".ds_store",
    "thumbs.db",
    "desktop.ini",
    ".c2rs-pack",
    ".c2rs-pack-key",
    "merge_report.md",
    "creator.toml",
];

const KNOWN_RES_SECTIONS: &[&str] = &[
    "weapons",
    "characters",
    "prices",
    "accessories",
    "areatable",
    "spawntable",
    "packtable",
    "trophytable",
];

fn ext_lower(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn normalize_rel_path(rel: &str) -> String {
    let s = rel.replace('\\', "/");
    let s = s.trim_start_matches('/').trim_start_matches("./");
    let mut parts = s.split('/');
    let Some(first) = parts.next() else {
        return String::new();
    };
    let rest: Vec<&str> = parts.collect();
    if first.eq_ignore_ascii_case("huntdat") {
        if rest.is_empty() {
            "HUNTDAT".to_string()
        } else {
            format!("HUNTDAT/{}", rest.join("/"))
        }
    } else if rest.is_empty() {
        first.to_string()
    } else {
        format!("{first}/{}", rest.join("/"))
    }
}

fn is_skipped_file(norm_rel: &str) -> bool {
    let lower = norm_rel.to_ascii_lowercase();
    for comp in lower.split('/') {
        if comp == "__macosx" {
            return true;
        }
    }
    let file_name = lower.rsplit('/').next().unwrap_or(&lower);
    if SKIP_FILENAMES.contains(&file_name) {
        return true;
    }
    if let Some((_, ext)) = file_name.rsplit_once('.') {
        if SKIP_EXTENSIONS.contains(&ext) {
            return true;
        }
    }
    false
}

fn open_source(source: &Path) -> Result<OpenedSource, ModError> {
    if source.is_file() {
        let ext = ext_lower(source);
        if ext == "rar" || ext == "7z" {
            return Err(ModError::Manifest {
                path: source.to_path_buf(),
                message: format!(
                    ".{ext} archives are not supported directly; please extract it to a folder first and import the folder."
                ),
            });
        }
        if ext != "zip" {
            return Err(ModError::Manifest {
                path: source.to_path_buf(),
                message: "unsupported mod source file (expected a folder or .zip archive)"
                    .to_string(),
            });
        }
        let Some(zip) = ZipBackend::find(source, "huntdat")? else {
            // Still validate every entry in the archive so path-traversal
            // attempts are rejected instead of hidden behind NoHuntdat.
            let _ = ZipBackend::new(source, "")?;
            return Err(ModError::NoHuntdat(source.to_path_buf()));
        };
        let files = zip.files();
        let source_stem = source
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "imported-mod".to_string());
        return Ok(OpenedSource {
            backend: Box::new(zip),
            files,
            kind: SourceKind::Zip,
            source_stem,
            warnings: Vec::new(),
            root_dir: None,
        });
    }

    if !source.is_dir() {
        return Err(ModError::NoHuntdat(source.to_path_buf()));
    }

    let Some(root) = crate::pack::find_root(source) else {
        return Err(ModError::NoHuntdat(source.to_path_buf()));
    };
    let dir = DirBackend::new_confined(&root)?;
    let warnings = dir
        .skipped()
        .iter()
        .map(|f| format!("skipped `{f}`: symlink points outside the mod folder"))
        .collect();
    let files = dir.files();
    let source_stem = root
        .file_name()
        .or_else(|| source.file_name())
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "imported-mod".to_string());
    Ok(OpenedSource {
        backend: Box::new(dir),
        files,
        kind: SourceKind::Dir,
        source_stem,
        warnings,
        root_dir: Some(root),
    })
}

fn find_file_ci<'a>(files: &'a [String], target: &str) -> Option<&'a str> {
    files
        .iter()
        .find(|f| normalize_rel_path(f).eq_ignore_ascii_case(target))
        .map(String::as_str)
}

fn detect_kind(
    files: &[String],
    res_txt: Option<&ResTxt>,
) -> (ProjectKind, bool, bool, bool, usize) {
    let has_mod_toml = find_file_ci(files, "mod.toml").is_some();
    let has_res_txt = find_file_ci(files, "HUNTDAT/_RES.TXT").is_some();
    let has_menu_txt = find_file_ci(files, "HUNTDAT/_MENU.TXT").is_some();

    let mut c2map_count = 0usize;
    let mut menu_pic_tgas = 0usize;
    let mut has_main_menu_pic = false;

    for f in files {
        let norm = normalize_rel_path(f);
        let lower = norm.to_ascii_lowercase();
        if lower.starts_with("huntdat/areas/") && lower.ends_with(".c2map") {
            c2map_count += 1;
        }
        if lower.starts_with("huntdat/menu/pics/") && lower.ends_with(".tga") {
            menu_pic_tgas += 1;
            let name = lower.rsplit('/').next().unwrap_or(&lower);
            if name == "main.tga" || name == "hunt.tga" {
                has_main_menu_pic = true;
            }
        }
    }

    let has_fc_tables = res_txt.is_some_and(|r| {
        r.section("areatable").is_some()
            || r.section("spawntable").is_some()
            || r.section("packtable").is_some()
            || r.section("trophytable").is_some()
    });

    let kind = if has_mod_toml {
        ProjectKind::Addon
    } else if has_menu_txt
        || c2map_count > 0
        || has_main_menu_pic
        || menu_pic_tgas >= 3
        || has_fc_tables
    {
        ProjectKind::FullConversion
    } else {
        ProjectKind::Addon
    };

    (kind, has_mod_toml, has_res_txt, has_menu_txt, c2map_count)
}

/// Inspect a mod folder or `.zip` archive without copying or modifying files.
pub fn inspect_mod_source(source: &Path) -> Result<ImportPreview, ModError> {
    let opened = open_source(source)?;
    let res_txt = find_file_ci(&opened.files, "HUNTDAT/_RES.TXT")
        .and_then(|p| opened.backend.read(p).ok())
        .and_then(|bytes| ResTxt::parse(&String::from_utf8_lossy(&bytes)).ok());
    let (detected_kind, has_mod_toml, has_res_txt, has_menu_txt, c2map_count) =
        detect_kind(&opened.files, res_txt.as_ref());

    let mut suggested_name = opened.source_stem.clone();
    let mut suggested_id = slug(&opened.source_stem);
    if let Some(mp) = find_file_ci(&opened.files, "mod.toml") {
        if let Ok(bytes) = opened.backend.read(mp) {
            if let Ok(m) = Manifest::parse(&String::from_utf8_lossy(&bytes)) {
                if !m.info.name.trim().is_empty() {
                    suggested_name = m.info.name;
                }
                if !m.info.id.trim().is_empty() {
                    suggested_id = m.info.id;
                }
            }
        }
    }
    if suggested_id.is_empty() {
        suggested_id = "imported-mod".to_string();
    }

    let car_count = opened
        .files
        .iter()
        .filter(|f| f.to_ascii_lowercase().ends_with(".car"))
        .count();

    Ok(ImportPreview {
        suggested_name,
        suggested_id,
        detected_kind,
        has_mod_toml,
        has_res_txt,
        has_menu_txt,
        c2map_count,
        car_count,
    })
}

fn has_line_comment(raw: &str) -> bool {
    for line in raw.lines() {
        let mut in_quote = false;
        let b = line.as_bytes();
        for i in 0..b.len() {
            match b[i] {
                b'\'' => in_quote = !in_quote,
                b'/' if !in_quote && b.get(i + 1) == Some(&b'/') => return true,
                _ => {}
            }
        }
    }
    false
}

fn collect_conditional_subs(block: &Block, ctx: &str, out: &mut BTreeSet<String>) {
    for sub in &block.subs {
        let lower = sub.name.to_ascii_lowercase();
        if lower.contains("overwrite") || lower.contains("addition") {
            out.insert(format!("{ctx}: `{}`", sub.name));
        }
        collect_conditional_subs(&sub.block, ctx, out);
    }
}

fn parse_region(b: &Block) -> RegionEntry {
    RegionEntry {
        xmin: b.get(&["xmin"]).map_or(0, c_atoi),
        xmax: b.get(&["xmax"]).map_or(0, c_atoi),
        ymin: b.get(&["ymin"]).map_or(0, c_atoi),
        ymax: b.get(&["ymax"]).map_or(0, c_atoi),
    }
}

fn parse_snow(b: &Block) -> SnowEntry {
    let byte = |k: &str| b.get(&[k]).map_or(255, c_atoi).clamp(0, 255) as u8;
    SnowEntry {
        v_spd: b.get(&["vSpd"]).map_or(192, c_atoi),
        h_spd: b.get(&["hSpd"]).map_or(4, c_atoi),
        dens: b.get(&["dens"]).map_or(0, c_atoi).max(0),
        rgba: [byte("red"), byte("gre"), byte("blu"), byte("alp")],
        rad: b.get(&["rad"]).map_or(1.0, c_atof),
    }
}

fn parse_survival_spot(b: &Block) -> Option<SurvivalSpotEntry> {
    let px = b.get(&["survivalPlayerX"])?;
    let py = b.get(&["survivalPlayerY"])?;
    Some(SurvivalSpotEntry {
        player_x: c_atoi(px),
        player_y: c_atoi(py),
        player_a: b.get(&["survivalPlayerA"]).map_or(0.0, c_atof),
        dino_x_min: b.get(&["survivalDinoXMin"]).map_or(192, c_atoi),
        dino_x_max: b.get(&["survivalDinoXMax"]).map_or(320, c_atoi),
        dino_y_min: b.get(&["survivalDinoYMin"]).map_or(192, c_atoi),
        dino_y_max: b.get(&["survivalDinoYMax"]).map_or(320, c_atoi),
    })
}

fn parse_area_block(b: &Block) -> AreaEntry {
    let snow_fx = b.subs_named("snow").next().map(parse_snow);
    let snow = b.get(&["snow"]).is_some_and(parse_bool) || snow_fx.is_some();
    AreaEntry {
        name: b.get(&["name"]).map(unquote).unwrap_or_default(),
        mapfile: b.get(&["mapfile"]).map(unquote).unwrap_or_default(),
        rscfile: b.get(&["rscfile"]).map(unquote).unwrap_or_default(),
        pic: b.get(&["pic"]).map(unquote).unwrap_or_default(),
        text: b.get(&["text"]).map(unquote).unwrap_or_default(),
        price: b.get(&["price"]).map_or(0, c_atoi),
        rank: b.get(&["rank"]).map_or(0, c_atoi),
        snow,
        snow_fx,
        survival: parse_survival_spot(b),
    }
}

fn parse_spawn_group(b: &Block) -> SpawnGroupEntry {
    SpawnGroupEntry {
        name: b.get(&["name"]).map(unquote).unwrap_or_default(),
        min: b.get(&["min"]).map_or(0, c_atoi),
        max: b.get(&["max"]).map_or(1, c_atoi),
        rate: b.get(&["rate"]).map_or(1.0, c_atof),
        density_multi: b.get(&["densityMulti"]).map_or(0, c_atoi),
        move_forward: b.get(&["moveForward"]).is_some_and(parse_bool),
        randomise: b.get(&["randomise"]).is_some_and(parse_bool),
        only_active_nearby: b.get(&["onlyActiveNearby"]).is_some_and(parse_bool),
        stay_in_region: b.get(&["stayInRegion"]).is_some_and(parse_bool),
        regions: b.subs_named("region").map(parse_region).collect(),
        avoid: b.subs_named("avoid").map(parse_region).collect(),
    }
}

fn parse_pack_group(b: &Block) -> PackGroupEntry {
    let spawn = b
        .subs_named("spawninfo")
        .map(|sb| SpawnLinkEntry {
            group: sb.get(&["spawngroup"]).map_or(0, c_atoi).max(0) as usize,
            ratio: sb.get(&["ratio"]).map_or(1.0, c_atof),
        })
        .collect();
    PackGroupEntry {
        name: b.get(&["name"]).map(unquote).unwrap_or_default(),
        min: b.get(&["min"]).map_or(1, c_atoi),
        max: b.get(&["max"]).map_or(1, c_atoi),
        density: b.get(&["density"]).map_or(1.0, c_atof),
        spawn,
    }
}

fn parse_trophy_spot(b: &Block, group: Option<i32>) -> TrophySpotEntry {
    let i = |k: &str| b.get(&[k]).map_or(0, c_atoi);
    TrophySpotEntry {
        group,
        pos: i("tropPos").max(0) as usize,
        alpha: b.get(&["alpha"]).map_or(0.0, c_atof),
        beta: b.get(&["beta"]).map_or(0.0, c_atof),
        gamma: b.get(&["gamma"]).map_or(0.0, c_atof),
        offset: [i("xoffset"), i("yoffset"), i("zoffset")],
        scale: [i("xscale"), i("yscale"), i("zscale")],
        plaque: [i("xdata"), i("ydata"), i("zdata")],
        anim: b.get(&["tropAnim"]).map(c_atoi).unwrap_or(-1),
        play: b.get(&["playAnim"]).is_some_and(parse_bool),
    }
}

fn parse_c2map_extra(src: &str) -> (String, i32) {
    let mut rscfile = String::new();
    let mut rank = 0i32;
    for line in src.lines() {
        let l = line.trim();
        if let Some((k, v)) = l.split_once('=') {
            let val = v.split('#').next().unwrap_or("");
            match k.trim().to_ascii_lowercase().as_str() {
                "rscfile" => rscfile = unquote(val),
                "rank" => rank = c_atoi(val),
                _ => {}
            }
        }
    }
    (rscfile, rank)
}

fn apply_res_prices(proj: &mut CreatorProject, res: &ResTxt) {
    let Some(p) = res.section("prices") else {
        return;
    };
    let mut area_idx = 0usize;
    let mut dino_idx = 0usize;
    let mut weap_idx = 0usize;
    let mut acc_idx = 0usize;
    for e in &p.entries {
        let v = c_atoi(&e.value);
        match e.key.to_ascii_lowercase().as_str() {
            "start" => proj.prices.start = v,
            "survival_start" => proj.prices.survival_start = v.max(0) as u32,
            "area" => {
                if let Some(a) = proj.areas.get_mut(area_idx) {
                    a.price = v;
                }
                area_idx += 1;
            }
            "dino" => {
                let mut seen = 0usize;
                for a in &mut proj.animals {
                    if a.ai >= 10 {
                        if seen == dino_idx {
                            a.price = v;
                            break;
                        }
                        seen += 1;
                    }
                }
                dino_idx += 1;
            }
            "weapon" => {
                if let Some(w) = proj.weapons.get_mut(weap_idx) {
                    w.price = v;
                }
                weap_idx += 1;
            }
            "acces" => {
                if acc_idx < proj.prices.accessory_prices.len() {
                    proj.prices.accessory_prices[acc_idx] = v;
                }
                acc_idx += 1;
            }
            _ => {}
        }
    }
}

fn apply_res_accessories(proj: &mut CreatorProject, res: &ResTxt) {
    let Some(sec) = res.section("accessories") else {
        return;
    };
    for e in &sec.entries {
        let v = c_atof(&e.value);
        match e.key.to_ascii_lowercase().as_str() {
            "camo" => proj.accessories.camo = v,
            "radar" => proj.accessories.radar = v,
            "scent" => proj.accessories.scent = v,
            "double" => proj.accessories.double = v,
            "tranq" => proj.accessories.tranq = v,
            "observe" => proj.accessories.observe = v,
            _ => {}
        }
    }
}

fn is_recognized_project_file(norm_rel: &str) -> bool {
    let lower = norm_rel.to_ascii_lowercase();
    if lower == "mod.toml"
        || lower == "huntdat/_res.txt"
        || lower == "huntdat/_menu.txt"
        || lower == "huntdat/_rules.txt"
        || lower == "huntdat/_behavior.txt"
        || lower == "huntdat/_predation.txt"
        || lower == "huntdat/_flee.txt"
        || lower == "huntdat/_world.txt"
    {
        return true;
    }
    if lower.starts_with("huntdat/areas/") && lower.ends_with(".c2map") {
        return true;
    }
    if lower.starts_with("huntdat/menu/pics/")
        || lower.starts_with("huntdat/menu/txt/")
        || lower.starts_with("huntdat/soundfx/")
    {
        return true;
    }
    if lower.starts_with("themes/") && lower.ends_with("/theme.toml") {
        return true;
    }
    false
}

fn load_base_res_entries(bg_huntdat: &Path) -> (Vec<AnimalEntry>, Vec<WeaponEntry>) {
    let Some(rp) = find_path(bg_huntdat, "_RES.TXT") else {
        return (Vec::new(), Vec::new());
    };
    let Ok(bytes) = std::fs::read(&rp) else {
        return (Vec::new(), Vec::new());
    };
    let Ok(res) = ResTxt::parse(&String::from_utf8_lossy(&bytes)) else {
        return (Vec::new(), Vec::new());
    };
    let animals = res
        .section("characters")
        .map(|s| s.blocks.iter().map(AnimalEntry::from_res_block).collect())
        .unwrap_or_default();
    let weapons = res
        .section("weapons")
        .map(|s| s.blocks.iter().map(WeaponEntry::from_res_block).collect())
        .unwrap_or_default();
    (animals, weapons)
}

/// Import an existing mod folder or `.zip` archive into a new Creator workspace
/// at `dst_root`. Never modifies `source`.
pub fn import_mod(
    source: &Path,
    dst_root: &Path,
    opts: &ImportOptions,
) -> Result<(CreatorProject, ImportReport), ModError> {
    let opened = open_source(source)?;

    // Refuse to overwrite the source directory in place.
    if let Some(ref src_root) = opened.root_dir {
        if let (Ok(s_canon), Ok(d_canon)) = (
            std::fs::canonicalize(src_root),
            std::fs::canonicalize(dst_root),
        ) {
            if s_canon == d_canon {
                return Err(ModError::Manifest {
                    path: dst_root.to_path_buf(),
                    message: "destination folder must be different from the source mod folder"
                        .to_string(),
                });
            }
        }
    }

    let bg_huntdat = opts
        .base_game
        .as_deref()
        .and_then(|bg| find_path(bg, "HUNTDAT"));

    std::fs::create_dir_all(dst_root).map_err(io(dst_root))?;

    let mut report = ImportReport {
        warnings: opened.warnings,
        ..Default::default()
    };

    let mut total_bytes: u64 = 0;
    let mut copied_files: Vec<String> = Vec::new();
    let mut seen_written: HashSet<String> = HashSet::new();

    for raw_rel in &opened.files {
        let norm_rel = normalize_rel_path(raw_rel);
        if norm_rel.is_empty() || !is_safe_relative_path(&norm_rel) {
            report.skipped_files.push(raw_rel.clone());
            continue;
        }
        if is_skipped_file(&norm_rel) {
            report.skipped_files.push(norm_rel);
            continue;
        }
        let bytes = opened.backend.read(raw_rel)?;
        if matches!(opened.kind, SourceKind::Zip) {
            total_bytes = total_bytes.saturating_add(bytes.len() as u64);
            if total_bytes > DEFAULT_PACK_BUDGET {
                return Err(ModError::PackTooLarge {
                    limit: DEFAULT_PACK_BUDGET,
                });
            }
        }

        // Base-game diff mode: skip unchanged files under HUNTDAT/ (except _RES.TXT).
        if let Some(ref bg_hd) = bg_huntdat {
            if let Some(rest) = norm_rel.strip_prefix("HUNTDAT/") {
                if !rest.eq_ignore_ascii_case("_RES.TXT") {
                    if let Some(base_file) = find_path(bg_hd, rest) {
                        if let Ok(base_bytes) = std::fs::read(&base_file) {
                            if base_bytes == bytes {
                                report.skipped_files.push(norm_rel);
                                continue;
                            }
                        }
                    }
                }
            }
        }

        let dst_path = dst_root.join(&norm_rel);
        if let Some(parent) = dst_path.parent() {
            std::fs::create_dir_all(parent).map_err(io(parent))?;
        }
        std::fs::write(&dst_path, &bytes).map_err(io(&dst_path))?;

        let key = norm_rel.to_ascii_lowercase();
        if seen_written.insert(key) {
            if !is_recognized_project_file(&norm_rel) {
                report.passthrough_files.push(norm_rel.clone());
            }
            copied_files.push(norm_rel);
        }
    }

    // Parse _RES.TXT from the extracted workspace if present.
    let res_path = dst_root.join("HUNTDAT").join("_RES.TXT");
    let res_raw = std::fs::read(&res_path)
        .ok()
        .map(|b| String::from_utf8_lossy(&b).into_owned());
    let parsed_res = res_raw.as_deref().and_then(|t| ResTxt::parse(t).ok());

    let (detected_kind, _, _, _, _) = detect_kind(&copied_files, parsed_res.as_ref());
    let kind = opts.kind_override.unwrap_or(detected_kind);
    report.kind = Some(kind);

    let mut proj = match kind {
        ProjectKind::Addon => CreatorProject::new_addon(
            dst_root.to_path_buf(),
            &slug(&opened.source_stem),
            &opened.source_stem,
        ),
        ProjectKind::FullConversion => CreatorProject::new_full_conversion(
            dst_root.to_path_buf(),
            &slug(&opened.source_stem),
            &opened.source_stem,
        ),
    };

    // Populate metadata from mod.toml if present.
    let mod_toml_path = dst_root.join("mod.toml");
    if mod_toml_path.is_file() {
        if let Ok(text) = std::fs::read_to_string(&mod_toml_path) {
            if let Ok(m) = Manifest::parse(&text) {
                if !m.info.id.trim().is_empty() {
                    proj.id = m.info.id;
                }
                if !m.info.name.trim().is_empty() {
                    proj.name = m.info.name;
                }
                if !m.info.version.trim().is_empty() {
                    proj.version = m.info.version;
                }
                if let Some(a) = m.info.authors.first() {
                    proj.author = a.clone();
                }
            }
        }
    }
    if let Some(name) = opts
        .name_override
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        proj.name = name.trim().to_string();
    }
    if let Some(id) = opts.id_override.as_deref().filter(|s| !s.trim().is_empty()) {
        proj.id = slug(id.trim());
    }
    if proj.id.is_empty() {
        proj.id = "imported-mod".to_string();
    }

    // Parse _RES.TXT entries and record warnings.
    if let Some(ref raw) = res_raw {
        if has_line_comment(raw) {
            report.warnings.push(
                "_RES.TXT contains // comments that will not round-trip on save.".to_string(),
            );
        }
    }
    if let Some(ref res) = parsed_res {
        for w in &res.warnings {
            report.warnings.push(format!("_RES.TXT: {w}"));
        }

        let mut unparsed_sections = BTreeSet::new();
        let mut conditional_subs = BTreeSet::new();
        for sec in &res.sections {
            let sec_lower = sec.name.to_ascii_lowercase();
            if !KNOWN_RES_SECTIONS.contains(&sec_lower.as_str()) {
                unparsed_sections.insert(sec.name.clone());
            }
            for (i, b) in sec.blocks.iter().enumerate() {
                collect_conditional_subs(b, &format!("{}[{i}]", sec.name), &mut conditional_subs);
            }
            for sub in &sec.subs {
                let sub_lower = sub.name.to_ascii_lowercase();
                if sub_lower.contains("overwrite") || sub_lower.contains("addition") {
                    conditional_subs.insert(format!("{}: `{}`", sec.name, sub.name));
                }
                collect_conditional_subs(
                    &sub.block,
                    &format!("{}/{}", sec.name, sub.name),
                    &mut conditional_subs,
                );
            }
        }
        for s in unparsed_sections {
            report.warnings.push(format!(
                "_RES.TXT section `{s}` is not modeled in the Creator editor and will not round-trip."
            ));
        }
        for c in conditional_subs {
            report.warnings.push(format!(
                "_RES.TXT conditional block {c} will not round-trip through the Creator editor."
            ));
        }

        if let Some(sec) = res.section("characters") {
            proj.animals = sec.blocks.iter().map(AnimalEntry::from_res_block).collect();
        }
        if let Some(sec) = res.section("weapons") {
            proj.weapons = sec.blocks.iter().map(WeaponEntry::from_res_block).collect();
        }
        if let Some(sec) = res.section("areatable") {
            proj.areas = sec.blocks.iter().map(parse_area_block).collect();
        }
        if let Some(sec) = res.section("spawntable") {
            proj.spawn_groups = sec
                .subs
                .iter()
                .filter(|s| s.name.eq_ignore_ascii_case("spawngroup"))
                .map(|s| parse_spawn_group(&s.block))
                .collect();
        }
        if let Some(sec) = res.section("packtable") {
            proj.pack_groups = sec
                .subs
                .iter()
                .filter(|s| s.name.eq_ignore_ascii_case("packgroup"))
                .map(|s| parse_pack_group(&s.block))
                .collect();
        }
        if let Some(sec) = res.section("trophytable") {
            let mut spots = Vec::new();
            let mut group_idx = 0i32;
            for sub in &sec.subs {
                if sub.name.eq_ignore_ascii_case("trophygroup") {
                    for tb in sub.block.subs_named("tropinfo") {
                        spots.push(parse_trophy_spot(tb, Some(group_idx)));
                    }
                    group_idx += 1;
                } else if sub.name.eq_ignore_ascii_case("tropinfo") {
                    spots.push(parse_trophy_spot(&sub.block, None));
                }
            }
            for tb in &sec.blocks {
                spots.push(parse_trophy_spot(tb, None));
            }
            proj.trophy_spots = spots;
        }
        apply_res_prices(&mut proj, res);
        apply_res_accessories(&mut proj, res);
    }

    // Parse _MENU.TXT for menu economy/prices/accessories if present.
    let menu_path = dst_root.join("HUNTDAT").join("_MENU.TXT");
    if let Ok(bytes) = std::fs::read(&menu_path) {
        if let Ok(menu_res) = ResTxt::parse(&String::from_utf8_lossy(&bytes)) {
            let menu = MenuData::from_res(&menu_res);
            if proj.prices.start == 100 && menu.start != 100 {
                proj.prices.start = menu.start;
            }
            if proj.prices.survival_start == 0 && menu.survival_budget > 0 {
                proj.prices.survival_start = menu.survival_budget;
            }
            for (i, &p) in menu.accessory_prices.iter().enumerate() {
                if i < proj.prices.accessory_prices.len() && proj.prices.accessory_prices[i] == 0 {
                    proj.prices.accessory_prices[i] = p;
                }
            }
            for (k, v) in menu.accessory_scores {
                match k.as_str() {
                    "camo" => proj.accessories.camo = v,
                    "radar" => proj.accessories.radar = v,
                    "scent" => proj.accessories.scent = v,
                    "double" => proj.accessories.double = v,
                    "tranq" => proj.accessories.tranq = v,
                    "observe" => proj.accessories.observe = v,
                    _ => {}
                }
            }
        }
    }

    // Parse HUNTDAT/AREAS/*.c2map descriptors and merge by stem.
    let huntdat_dir = dst_root.join("HUNTDAT");
    let areas_dir = find_path(&huntdat_dir, "AREAS");
    if let Some(adir) = areas_dir {
        let mut c2maps: Vec<PathBuf> = walk_files(&adir)
            .into_iter()
            .filter(|p| ext_lower(p) == "c2map")
            .collect();
        c2maps.sort();
        for p in c2maps {
            let Ok(bytes) = std::fs::read(&p) else {
                continue;
            };
            let text = String::from_utf8_lossy(&bytes);
            let Some(ma) = parse_c2map(&text) else {
                report.warnings.push(format!(
                    "failed to parse area descriptor {}",
                    p.file_name().unwrap_or_default().to_string_lossy()
                ));
                continue;
            };
            let (rscfile, rank) = parse_c2map_extra(&text);
            if let Some(existing) = proj
                .areas
                .iter_mut()
                .find(|a| a.stem().eq_ignore_ascii_case(&ma.project))
            {
                if existing.name.is_empty() {
                    existing.name = ma.name.unwrap_or_else(|| ma.project.clone());
                }
                if existing.pic.is_empty() {
                    existing.pic = ma.pic.unwrap_or_default();
                }
                if existing.text.is_empty() {
                    existing.text = ma.text.unwrap_or_default();
                }
                if existing.price == 0 {
                    existing.price = ma.price;
                }
                if existing.rank == 0 {
                    existing.rank = rank;
                }
                if existing.rscfile.is_empty() {
                    existing.rscfile = rscfile;
                }
                existing.snow |= ma.snow;
            } else {
                proj.areas.push(AreaEntry {
                    name: ma.name.unwrap_or_else(|| ma.project.clone()),
                    mapfile: format!("AREAS/{}.MAP", ma.project),
                    rscfile,
                    pic: ma.pic.unwrap_or_default(),
                    text: ma.text.unwrap_or_default(),
                    price: ma.price,
                    rank,
                    snow: ma.snow,
                    snow_fx: None,
                    survival: None,
                });
            }
        }
    }

    // In base-game diff mode, drop _RES.TXT animals/weapons that match vanilla verbatim.
    if let Some(ref bg_hd) = bg_huntdat {
        let (base_animals, base_weapons) = load_base_res_entries(bg_hd);
        if !base_animals.is_empty() {
            proj.animals.retain(|a| {
                !base_animals
                    .iter()
                    .any(|b| b.name.eq_ignore_ascii_case(&a.name) && b == a)
            });
        }
        if !base_weapons.is_empty() {
            proj.weapons.retain(|w| {
                !base_weapons
                    .iter()
                    .any(|b| b.name.eq_ignore_ascii_case(&w.name) && b == w)
            });
        }
    }

    // Track referenced vs. missing vs. loose .CAR files.
    let mut referenced_cars: HashSet<String> = HashSet::new();
    let mut first_existing_car: Option<PathBuf> = None;

    for a in &proj.animals {
        let f = a.file.trim();
        if f.is_empty() {
            continue;
        }
        let norm = f.replace('\\', "/").to_ascii_lowercase();
        referenced_cars.insert(norm.clone());
        match find_path(&huntdat_dir, f) {
            Some(p) => {
                if first_existing_car.is_none() {
                    if let Ok(rel) = p.strip_prefix(dst_root) {
                        first_existing_car = Some(rel.to_path_buf());
                    }
                }
            }
            None => report.warnings.push(format!(
                "animal '{}' references missing .CAR file: {f}",
                a.name
            )),
        }
    }
    for w in &proj.weapons {
        let f = w.file.trim();
        if f.is_empty() {
            continue;
        }
        let norm = f.replace('\\', "/").to_ascii_lowercase();
        referenced_cars.insert(norm.clone());
        match find_path(&huntdat_dir, f) {
            Some(p) => {
                if first_existing_car.is_none() {
                    if let Ok(rel) = p.strip_prefix(dst_root) {
                        first_existing_car = Some(rel.to_path_buf());
                    }
                }
            }
            None => report.warnings.push(format!(
                "weapon '{}' references missing .CAR file: {f}",
                w.name
            )),
        }
    }

    // Scan HUNTDAT/ and HUNTDAT/WEAPONS/ for loose .CAR files without a _RES.TXT entry.
    let mut first_loose_car: Option<PathBuf> = None;
    let scan_dirs = [
        Some(huntdat_dir.clone()),
        find_path(&huntdat_dir, "WEAPONS"),
    ];
    for dir in scan_dirs.into_iter().flatten() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            if !p.is_file() || ext_lower(&p) != "car" {
                continue;
            }
            let Ok(rel_hd) = p.strip_prefix(&huntdat_dir) else {
                continue;
            };
            let rel_hd_str = rel_hd.to_string_lossy().replace('\\', "/");
            if !referenced_cars.contains(&rel_hd_str.to_ascii_lowercase()) {
                report.loose_cars.push(rel_hd_str.clone());
                report.warnings.push(format!(
                    "loose .CAR file without _RES.TXT entry: HUNTDAT/{rel_hd_str}"
                ));
                if first_loose_car.is_none() {
                    if let Ok(rel) = p.strip_prefix(dst_root) {
                        first_loose_car = Some(rel.to_path_buf());
                    }
                }
            }
        }
    }
    proj.active_car = first_existing_car.or(first_loose_car);

    // Populate BrandingConfig from MENU/PICS, MENU/TXT, SOUNDFX, and themes/*/theme.toml.
    if let Some(pics_dir) = find_path(&huntdat_dir, "MENU/PICS") {
        let mut pics = walk_files(&pics_dir);
        pics.sort();
        for p in pics {
            if let Ok(rel) = p.strip_prefix(dst_root) {
                let slot_name = p
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                proj.branding.menu_pics.push(MenuPicSlot {
                    slot_name,
                    rel_path: rel.to_string_lossy().replace('\\', "/"),
                });
            }
        }
    }
    if let Some(txt_dir) = find_path(&huntdat_dir, "MENU/TXT") {
        let mut txts = walk_files(&txt_dir);
        txts.sort();
        for p in txts {
            if let (Ok(rel), Ok(bytes)) = (p.strip_prefix(dst_root), std::fs::read(&p)) {
                proj.branding.menu_texts.push(MenuTextEntry {
                    rel_path: rel.to_string_lossy().replace('\\', "/"),
                    content: String::from_utf8_lossy(&bytes).into_owned(),
                });
            }
        }
    }
    if let Some(sfx_dir) = find_path(&huntdat_dir, "SOUNDFX") {
        let mut sfxs = walk_files(&sfx_dir);
        sfxs.sort();
        for p in sfxs {
            if let Ok(rel) = p.strip_prefix(dst_root) {
                let slot_name = p
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                proj.branding.menu_sounds.push(MenuSoundSlot {
                    slot_name,
                    rel_path: rel.to_string_lossy().replace('\\', "/"),
                });
            }
        }
    }
    let themes_dir = dst_root.join("themes");
    if themes_dir.is_dir() {
        let mut theme_files: Vec<PathBuf> = walk_files(&themes_dir)
            .into_iter()
            .filter(|p| {
                p.file_name()
                    .is_some_and(|n| n.eq_ignore_ascii_case("theme.toml"))
            })
            .collect();
        theme_files.sort();
        if let Some(tf) = theme_files.first() {
            if let Ok(text) = std::fs::read_to_string(tf) {
                proj.branding.theme_toml = Some(text);
            }
        }
    }

    // Load C2RS sidecars from HUNTDAT/.
    proj.sidecars = branding::read_sidecars(dst_root);
    let sidecar_count = [
        &proj.sidecars.rules_txt,
        &proj.sidecars.behavior_txt,
        &proj.sidecars.predation_txt,
        &proj.sidecars.flee_txt,
        &proj.sidecars.map_rules_txt,
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .count();

    // Target engine limit checks.
    for target in [ExportTarget::HuntdatVanillaC2, ExportTarget::HuntdatMee] {
        let vrep = export::validate_project(&proj, target);
        for issue in vrep.issues {
            let label = match target {
                ExportTarget::HuntdatVanillaC2 => "Vanilla C2",
                ExportTarget::HuntdatMee => "MEE",
                _ => "Engine",
            };
            if matches!(
                issue.code.as_str(),
                "vanilla_animals"
                    | "vanilla_weapons"
                    | "mee_animals"
                    | "mee_weapons"
                    | "vanilla_verts"
                    | "vanilla_faces"
                    | "max_anims"
                    | "max_sounds"
                    | "console_vert_budget"
            ) {
                report
                    .warnings
                    .push(format!("{label} limit: {}", issue.message));
            }
        }
    }

    report.animals = proj.animals.len();
    report.weapons = proj.weapons.len();
    report.areas = proj.areas.len();
    report.spawn_groups = proj.spawn_groups.len();
    report.pack_groups = proj.pack_groups.len();
    report.trophy_spots = proj.trophy_spots.len();
    report.branding_assets = proj.branding.menu_pics.len()
        + proj.branding.menu_texts.len()
        + proj.branding.menu_sounds.len()
        + usize::from(proj.branding.theme_toml.is_some());
    report.sidecars = sidecar_count;

    // Persist cleanly so CreatorProject::open(dst_root) reopens it identically.
    proj.save()?;

    Ok((proj, report))
}
