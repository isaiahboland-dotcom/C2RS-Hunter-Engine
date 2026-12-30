//! Two-way exporter and compatibility validator for Creator Suite projects.

use std::io::Write;
use std::path::{Path, PathBuf};

use c2_formats::model::face_flags;
use c2_formats::res_txt::ResTxt;
use c2_formats::{car, car_edit, gltf, tga, three_df, wav};
use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::{render_res_txt, AnimalEntry, CreatorProject, ProjectKind, WeaponEntry};
use crate::pack::find_path;
use crate::walk::files as walk_files;
use crate::{io, ModError};

/// Export format / engine compatibility target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportTarget {
    StandaloneCar,
    C2rsAddonFolder,
    C2rsAddonZip,
    HuntdatC2rs,
    HuntdatMee,
    HuntdatVanillaC2,
}

/// Severity of a validation finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Severity {
    Warning,
    Error,
}

/// One compatibility check issue discovered by [`validate_project`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckIssue {
    pub severity: Severity,
    pub code: String,
    pub message: String,
}

/// Result of running [`validate_project`] for a given [`ExportTarget`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationReport {
    pub target: ExportTarget,
    pub issues: Vec<CheckIssue>,
}

impl ValidationReport {
    pub fn is_ok(&self) -> bool {
        self.errors() == 0
    }

    pub fn errors(&self) -> usize {
        self.issues
            .iter()
            .filter(|i| i.severity == Severity::Error)
            .count()
    }

    pub fn warnings(&self) -> usize {
        self.issues
            .iter()
            .filter(|i| i.severity == Severity::Warning)
            .count()
    }

    fn push(&mut self, severity: Severity, code: &str, message: impl Into<String>) {
        self.issues.push(CheckIssue {
            severity,
            code: code.to_string(),
            message: message.into(),
        });
    }
}

const C2RS_SIDECAR_FILES: &[&str] = &[
    "_rules.txt",
    "_behavior.txt",
    "_predation.txt",
    "_flee.txt",
    "_world.txt",
    "species.toml",
    "_hands.txt",
    "merge_report.md",
];

fn is_c2rs_sidecar(rel_path: &Path) -> bool {
    for comp in rel_path.components() {
        let name = comp.as_os_str().to_string_lossy().to_ascii_lowercase();
        if name == "c2rs" || name == "themes" || name.starts_with(".c2rs-pack") {
            return true;
        }
    }
    let file_name = rel_path
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if C2RS_SIDECAR_FILES.contains(&file_name.as_str()) {
        return true;
    }
    file_name.ends_with(".obx") || file_name.ends_with(".rsx")
}

fn is_c2map_file(rel_path: &Path) -> bool {
    rel_path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("c2map"))
}

fn has_mee_tables(project: &CreatorProject) -> bool {
    !project.areas.is_empty()
        || !project.spawn_groups.is_empty()
        || !project.pack_groups.is_empty()
        || !project.trophy_spots.is_empty()
}

fn has_mee_only_keys(project: &CreatorProject) -> bool {
    let default_a = AnimalEntry::default();
    let default_w = WeaponEntry::default();
    let animal_has_mee = project.animals.iter().any(|a| {
        a.hp_a != default_a.hp_a
            || a.morph_time != default_a.morph_time
            || a.dash != default_a.dash
            || a.defensive != default_a.defensive
            || a.danger_fish != default_a.danger_fish
            || a.trex_obj_collide != default_a.trex_obj_collide
            || a.dont_weave != default_a.dont_weave
            || a.weave_range != default_a.weave_range
            || a.call_no != default_a.call_no
            || a.rank != default_a.rank
            || a.swmspd != default_a.swmspd
            || a.jmpspd != default_a.jmpspd
            || a.flyspd != default_a.flyspd
            || a.gldspd != default_a.gldspd
            || a.tkfspd != default_a.tkfspd
            || a.lndspd != default_a.lndspd
            || a.divspd != default_a.divspd
            || a.canswim != default_a.canswim
            || a.mystery != default_a.mystery
            || a.hide_binoc != default_a.hide_binoc
            || a.run_anim >= 0
            || a.walk_anim >= 0
            || a.swim_anim >= 0
            || a.jump_anim >= 0
            || a.fly_anim >= 0
            || a.look_anim >= 0
            || a.roar_anim >= 0
            || a.die_anim >= 0
            || a.sleep_anim >= 0
    });
    let weapon_has_mee = project.weapons.iter().any(|w| {
        w.aqua_power != default_w.aqua_power
            || w.aqua_prec != default_w.aqua_prec
            || w.aqua_veloc != default_w.aqua_veloc
            || w.aqua_fall != default_w.aqua_fall
            || w.land_veloc != default_w.land_veloc
            || w.cannot_mortal != default_w.cannot_mortal
            || w.harpoon != default_w.harpoon
            || w.retrieve != default_w.retrieve
            || w.unzoom != default_w.unzoom
            || w.shake != default_w.shake
            || w.recoil != default_w.recoil
            || w.full_auto != default_w.full_auto
            || w.must_rack != default_w.must_rack
            || w.auto_rack != default_w.auto_rack
            || w.auto_reload != default_w.auto_reload
            || w.chamflash != default_w.chamflash
            || w.radar != default_w.radar
            || !w.picc.is_empty()
            || !w.b_model.is_empty()
            || !w.gunshot.is_empty()
            || w.get_anim >= 0
            || w.sht_anim >= 0
            || w.put_anim >= 0
            || w.rld_anim_full >= 0
            || w.rld_anim_part >= 0
            || w.rck_anim >= 0
    });
    animal_has_mee || weapon_has_mee
}

fn check_car_bytes(report: &mut ValidationReport, label: &str, data: &[u8], huntable_animal: bool) {
    let parsed = match car::parse(data) {
        Ok(c) => c,
        Err(e) => {
            report.push(Severity::Error, "car_parse", format!("{label}: {e}"));
            return;
        }
    };
    let verts = parsed.mesh.vertices.len();
    let faces = parsed.mesh.faces.len();
    let anims = parsed.animations.len();
    let sounds = parsed.sounds.len();

    if report.target == ExportTarget::HuntdatVanillaC2 {
        if verts > 1024 {
            report.push(
                Severity::Error,
                "vanilla_verts",
                format!("{label}: {verts} vertices exceeds vanilla C2 limit (1024)"),
            );
        }
        if faces > 1024 {
            report.push(
                Severity::Error,
                "vanilla_faces",
                format!("{label}: {faces} faces exceeds vanilla C2 limit (1024)"),
            );
        }
    }
    if matches!(
        report.target,
        ExportTarget::HuntdatVanillaC2 | ExportTarget::HuntdatMee
    ) {
        if anims > 64 {
            report.push(
                Severity::Error,
                "max_anims",
                format!("{label}: {anims} animations exceeds engine limit (64)"),
            );
        }
        if sounds > 64 {
            report.push(
                Severity::Error,
                "max_sounds",
                format!("{label}: {sounds} sounds exceeds engine limit (64)"),
            );
        }
    }

    for (i, a) in parsed.animations.iter().enumerate() {
        if a.kps <= 0 {
            report.push(
                Severity::Error,
                "anim_kps",
                format!(
                    "{label}: animation {i} ('{}') has kps <= 0 ({})",
                    a.name(),
                    a.kps
                ),
            );
        }
    }

    if huntable_animal
        && !parsed
            .mesh
            .faces
            .iter()
            .any(|f| (f.flags & face_flags::MORTAL) != 0)
    {
        report.push(
            Severity::Warning,
            "missing_mortal_flag",
            format!("{label}: huntable animal has no face with sfMortal flag"),
        );
    }

    if verts > 1024 && report.target != ExportTarget::HuntdatVanillaC2 {
        report.push(
            Severity::Warning,
            "console_vert_budget",
            format!("{label}: {verts} vertices exceeds 3DS/Wii U budget advisory (1024)"),
        );
    }
}

/// Validate `project` for compatibility with `target`.
pub fn validate_project(project: &CreatorProject, target: ExportTarget) -> ValidationReport {
    let mut report = ValidationReport {
        target,
        issues: Vec::new(),
    };

    // Entry count limits.
    match target {
        ExportTarget::HuntdatVanillaC2 => {
            if project.animals.len() > 32 {
                report.push(
                    Severity::Error,
                    "vanilla_animals",
                    format!(
                        "{} animals exceeds vanilla C2 limit (32)",
                        project.animals.len()
                    ),
                );
            }
            if project.weapons.len() > 8 {
                report.push(
                    Severity::Error,
                    "vanilla_weapons",
                    format!(
                        "{} weapons exceeds vanilla C2 limit (8)",
                        project.weapons.len()
                    ),
                );
            }
            if has_mee_only_keys(project) {
                report.push(
                    Severity::Warning,
                    "mee_keys_stripped",
                    "MEE-only _RES.TXT keys will be stripped on vanilla C2 export",
                );
            }
            if has_mee_tables(project) {
                report.push(
                    Severity::Warning,
                    "mee_tables_stripped",
                    "MEE tables (areatable/spawntable/packtable/trophytable) and .c2map areas will be stripped on vanilla C2 export",
                );
            }
        }
        ExportTarget::HuntdatMee => {
            if project.animals.len() > 128 {
                report.push(
                    Severity::Error,
                    "mee_animals",
                    format!("{} animals exceeds MEE limit (128)", project.animals.len()),
                );
            }
            if project.weapons.len() > 10 {
                report.push(
                    Severity::Error,
                    "mee_weapons",
                    format!("{} weapons exceeds MEE limit (10)", project.weapons.len()),
                );
            }
        }
        _ => {}
    }

    if matches!(
        target,
        ExportTarget::HuntdatVanillaC2 | ExportTarget::HuntdatMee
    ) {
        if project
            .branding
            .theme_toml
            .as_deref()
            .is_some_and(|t| !t.trim().is_empty())
        {
            report.push(
                Severity::Warning,
                "theme_stripped",
                "themes/<id>/theme.toml will be stripped on non-C2RS export",
            );
        }
        if !project.sidecars.is_empty() {
            report.push(
                Severity::Warning,
                "c2rs_sidecar_stripped",
                "C2RS sidecar scripts will be stripped on non-C2RS export",
            );
        }
    }

    for (i, area) in project.areas.iter().enumerate() {
        if area.mapfile.trim().is_empty() {
            report.push(
                Severity::Warning,
                "empty_area_mapfile",
                format!("area {i} ('{}') has an empty mapfile", area.name),
            );
        }
    }

    for (pi, pack) in project.pack_groups.iter().enumerate() {
        for link in &pack.spawn {
            if link.group >= project.spawn_groups.len() {
                report.push(
                    Severity::Warning,
                    "invalid_spawn_group_ref",
                    format!(
                        "pack group {pi} ('{}') references spawn group {} (only {} defined)",
                        pack.name,
                        link.group,
                        project.spawn_groups.len()
                    ),
                );
            }
        }
    }

    // Track which .CAR paths belong to huntable animals (ai >= 10).
    let huntdat = project.root.join("HUNTDAT");
    let huntable_cars: Vec<PathBuf> = project
        .animals
        .iter()
        .filter(|a| a.ai >= 10 && !a.file.trim().is_empty())
        .filter_map(|a| find_path(&huntdat, &a.file))
        .collect();

    let mut checked_cars: Vec<PathBuf> = Vec::new();
    if let Some(active) = project.active_car_path() {
        if active.is_file()
            && active
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("car"))
        {
            if let Ok(bytes) = std::fs::read(&active) {
                let is_huntable = huntable_cars.iter().any(|p| p == &active);
                check_car_bytes(
                    &mut report,
                    &active.display().to_string(),
                    &bytes,
                    is_huntable,
                );
                checked_cars.push(active);
            }
        }
    }

    if huntdat.is_dir() {
        for path in walk_files(&huntdat) {
            let rel = path.strip_prefix(&huntdat).unwrap_or(&path);
            let ext = path
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();

            if matches!(
                target,
                ExportTarget::HuntdatVanillaC2 | ExportTarget::HuntdatMee
            ) && is_c2rs_sidecar(rel)
            {
                report.push(
                    Severity::Warning,
                    "c2rs_sidecar_stripped",
                    format!(
                        "{}: C2RS sidecar file will be stripped on export",
                        rel.display()
                    ),
                );
                continue;
            }
            if target == ExportTarget::HuntdatVanillaC2 && is_c2map_file(rel) {
                report.push(
                    Severity::Warning,
                    "c2map_stripped",
                    format!(
                        "{}: .c2map area descriptor will be stripped on vanilla C2 export",
                        rel.display()
                    ),
                );
                continue;
            }

            match ext.as_str() {
                "car" => {
                    if !checked_cars.iter().any(|c| c == &path) {
                        if let Ok(bytes) = std::fs::read(&path) {
                            let is_huntable = huntable_cars.iter().any(|p| p == &path);
                            check_car_bytes(
                                &mut report,
                                &rel.display().to_string(),
                                &bytes,
                                is_huntable,
                            );
                        }
                    }
                }
                "glb" => {
                    report.push(
                        Severity::Warning,
                        "glb_static_bake",
                        format!(
                            "{}: .glb model will be baked to static .CAR on export",
                            rel.display()
                        ),
                    );
                }
                "wav" => {
                    if let Ok(bytes) = std::fs::read(&path) {
                        if let Ok(parsed) = wav::parse(&bytes) {
                            if parsed.format.is_some_and(|f| f != wav::WavFormat::VANILLA) {
                                report.push(
                                    Severity::Warning,
                                    "wav_resample",
                                    format!(
                                        "{}: non-vanilla WAV will be resampled to 22050 Hz mono 16-bit PCM",
                                        rel.display()
                                    ),
                                );
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    report
}

fn target_huntdat_dir(out: &Path) -> PathBuf {
    let is_huntdat = out
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("huntdat"));
    if is_huntdat {
        out.to_path_buf()
    } else {
        out.join("HUNTDAT")
    }
}

fn copy_real_file(src: &Path, dst: &Path) -> Result<(), ModError> {
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).map_err(io(parent))?;
    }
    let bytes = std::fs::read(src).map_err(io(src))?;
    std::fs::write(dst, bytes).map_err(io(dst))?;
    Ok(())
}

fn convert_or_copy_to_car(src: &Path, dst: &Path) -> Result<(), ModError> {
    let ext = src
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let bytes = std::fs::read(src).map_err(io(src))?;
    let out_bytes = match ext.as_str() {
        "glb" => {
            let c = gltf::car_from_glb(&bytes, &gltf::Options { scale: 1.0 })?;
            car::write(&c)
        }
        "3df" => {
            let model = three_df::parse(&bytes)?;
            let name = src
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let c = car_edit::car_from_three_df(&name, &model);
            car::write(&c)
        }
        _ => bytes,
    };
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).map_err(io(parent))?;
    }
    std::fs::write(dst, out_bytes).map_err(io(dst))?;
    Ok(())
}

fn copy_tree_real(
    src_root: &Path,
    dst_root: &Path,
    strip_sidecars: bool,
    strip_c2map: bool,
    normalize_assets: bool,
) -> Result<(), ModError> {
    if !src_root.is_dir() {
        return Ok(());
    }
    std::fs::create_dir_all(dst_root).map_err(io(dst_root))?;
    for src in walk_files(src_root) {
        let Ok(rel) = src.strip_prefix(src_root) else {
            continue;
        };
        if strip_sidecars && is_c2rs_sidecar(rel) {
            continue;
        }
        if strip_c2map && is_c2map_file(rel) {
            continue;
        }
        let ext = src
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();

        if normalize_assets && ext == "glb" {
            let dst = dst_root.join(rel).with_extension("car");
            convert_or_copy_to_car(&src, &dst)?;
            continue;
        }
        if normalize_assets && ext == "wav" {
            let raw = std::fs::read(&src).map_err(io(&src))?;
            let out_bytes = match wav::parse(&raw) {
                Ok(parsed) => match wav::to_vanilla_pcm(&parsed) {
                    Ok(pcm) => wav::write_vanilla(&pcm),
                    Err(_) => raw,
                },
                Err(_) => raw,
            };
            let dst = dst_root.join(rel);
            if let Some(parent) = dst.parent() {
                std::fs::create_dir_all(parent).map_err(io(parent))?;
            }
            std::fs::write(&dst, out_bytes).map_err(io(&dst))?;
            continue;
        }
        if normalize_assets && ext == "tga" {
            let raw = std::fs::read(&src).map_err(io(&src))?;
            let out_bytes = match tga::parse(&raw) {
                Ok(pic) => tga::write(&pic),
                Err(_) => raw,
            };
            let dst = dst_root.join(rel);
            if let Some(parent) = dst.parent() {
                std::fs::create_dir_all(parent).map_err(io(parent))?;
            }
            std::fs::write(&dst, out_bytes).map_err(io(&dst))?;
            continue;
        }
        copy_real_file(&src, &dst_root.join(rel))?;
    }
    Ok(())
}

fn append_entries_to_res(base_text: &str, project: &CreatorProject, vanilla: bool) -> String {
    let Ok(mut res) = ResTxt::parse(base_text) else {
        return render_res_txt(&project.weapons, &project.animals, vanilla);
    };
    let proj_text = render_res_txt(&project.weapons, &project.animals, vanilla);
    let Ok(proj_res) = ResTxt::parse(&proj_text) else {
        return res.write();
    };
    for psec in proj_res.sections {
        if let Some(bsec) = res
            .sections
            .iter_mut()
            .find(|s| s.name.eq_ignore_ascii_case(&psec.name))
        {
            bsec.blocks.extend(psec.blocks);
            bsec.entries.extend(psec.entries);
            bsec.subs.extend(psec.subs);
        } else {
            res.sections.push(psec);
        }
    }
    res.write()
}

fn copy_root_passthrough_dir(src_root: &Path, dst_root: &Path) -> Result<(), ModError> {
    if !src_root.is_dir() {
        return Ok(());
    }
    for src in walk_files(src_root) {
        let Ok(rel) = src.strip_prefix(src_root) else {
            continue;
        };
        let Some(first) = rel.components().next() else {
            continue;
        };
        let top = first.as_os_str().to_string_lossy();
        if top.eq_ignore_ascii_case("huntdat")
            || top.eq_ignore_ascii_case("creator.toml")
            || top.eq_ignore_ascii_case("mod.toml")
        {
            continue;
        }
        copy_real_file(&src, &dst_root.join(rel))?;
    }
    Ok(())
}

/// Export `project` to `out` in the format specified by `target`.
///
/// Always validates first and writes real files (never symlinks).
pub fn export_project(
    project: &CreatorProject,
    target: ExportTarget,
    out: &Path,
    base_game: Option<&Path>,
) -> Result<ValidationReport, ModError> {
    let report = validate_project(project, target);
    let src_huntdat = project.root.join("HUNTDAT");

    match target {
        ExportTarget::StandaloneCar => {
            let active = project
                .active_car_path()
                .ok_or_else(|| ModError::Manifest {
                    path: project.root.clone(),
                    message: "no active_car set for StandaloneCar export".to_string(),
                })?;
            convert_or_copy_to_car(&active, out)?;
        }
        ExportTarget::C2rsAddonFolder => {
            std::fs::create_dir_all(out).map_err(io(out))?;
            let mod_path = out.join("mod.toml");
            std::fs::write(&mod_path, project.to_manifest().to_toml()).map_err(io(&mod_path))?;
            copy_root_passthrough_dir(&project.root, out)?;
            let dst_huntdat = out.join("HUNTDAT");
            copy_tree_real(&src_huntdat, &dst_huntdat, false, false, false)?;
            let res_path = dst_huntdat.join("_RES.TXT");
            if !res_path.is_file() {
                std::fs::create_dir_all(&dst_huntdat).map_err(io(&dst_huntdat))?;
                std::fs::write(&res_path, project.render_full_res_txt(false))
                    .map_err(io(&res_path))?;
            }
        }
        ExportTarget::C2rsAddonZip => {
            if let Some(parent) = out.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent).map_err(io(parent))?;
                }
            }
            let file = std::fs::File::create(out).map_err(io(out))?;
            let mut zip = ZipWriter::new(file);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

            zip.start_file("mod.toml", opts)
                .map_err(|e| ModError::Manifest {
                    path: out.to_path_buf(),
                    message: format!("zip error: {e}"),
                })?;
            zip.write_all(project.to_manifest().to_toml().as_bytes())
                .map_err(io(out))?;

            if project.root.is_dir() {
                for path in walk_files(&project.root) {
                    let Ok(rel) = path.strip_prefix(&project.root) else {
                        continue;
                    };
                    let Some(first) = rel.components().next() else {
                        continue;
                    };
                    let top = first.as_os_str().to_string_lossy();
                    if top.eq_ignore_ascii_case("huntdat")
                        || top.eq_ignore_ascii_case("creator.toml")
                        || top.eq_ignore_ascii_case("mod.toml")
                    {
                        continue;
                    }
                    let entry_name = rel.to_string_lossy().replace('\\', "/");
                    let data = std::fs::read(&path).map_err(io(&path))?;
                    zip.start_file(&entry_name, opts)
                        .map_err(|e| ModError::Manifest {
                            path: out.to_path_buf(),
                            message: format!("zip error on {entry_name}: {e}"),
                        })?;
                    zip.write_all(&data).map_err(io(out))?;
                }
            }

            let mut wrote_res = false;
            if src_huntdat.is_dir() {
                for path in walk_files(&src_huntdat) {
                    let Ok(rel) = path.strip_prefix(&src_huntdat) else {
                        continue;
                    };
                    let rel_str = rel.to_string_lossy().replace('\\', "/");
                    if rel_str.eq_ignore_ascii_case("_RES.TXT") {
                        wrote_res = true;
                    }
                    let entry_name = format!("HUNTDAT/{rel_str}");
                    let data = std::fs::read(&path).map_err(io(&path))?;
                    zip.start_file(&entry_name, opts)
                        .map_err(|e| ModError::Manifest {
                            path: out.to_path_buf(),
                            message: format!("zip error on {entry_name}: {e}"),
                        })?;
                    zip.write_all(&data).map_err(io(out))?;
                }
            }
            if !wrote_res {
                let res_text = project.render_full_res_txt(false);
                zip.start_file("HUNTDAT/_RES.TXT", opts)
                    .map_err(|e| ModError::Manifest {
                        path: out.to_path_buf(),
                        message: format!("zip error on HUNTDAT/_RES.TXT: {e}"),
                    })?;
                zip.write_all(res_text.as_bytes()).map_err(io(out))?;
            }
            zip.finish().map_err(|e| ModError::Manifest {
                path: out.to_path_buf(),
                message: format!("zip finish error: {e}"),
            })?;
        }
        ExportTarget::HuntdatC2rs | ExportTarget::HuntdatMee | ExportTarget::HuntdatVanillaC2 => {
            let strip_sidecars = matches!(
                target,
                ExportTarget::HuntdatMee | ExportTarget::HuntdatVanillaC2
            );
            let normalize_assets = strip_sidecars;
            let vanilla_res = target == ExportTarget::HuntdatVanillaC2;
            let dst_huntdat = target_huntdat_dir(out);
            std::fs::create_dir_all(&dst_huntdat).map_err(io(&dst_huntdat))?;

            let overlay_on_base = base_game.is_some() && project.kind == ProjectKind::Addon;
            let base_res_text = if let Some(bg) = base_game.filter(|_| overlay_on_base) {
                let bg_huntdat = find_path(bg, "HUNTDAT")
                    .ok_or_else(|| ModError::NoHuntdat(bg.to_path_buf()))?;
                copy_tree_real(
                    &bg_huntdat,
                    &dst_huntdat,
                    strip_sidecars,
                    vanilla_res,
                    false,
                )?;
                find_path(&bg_huntdat, "_RES.TXT")
                    .and_then(|p| std::fs::read(&p).ok())
                    .map(|b| String::from_utf8_lossy(&b).into_owned())
            } else {
                None
            };

            // Copy project files (normalizing .glb/.wav/.tga and stripping C2RS sidecars when targeting MEE/Vanilla).
            copy_tree_real(
                &src_huntdat,
                &dst_huntdat,
                strip_sidecars,
                vanilla_res,
                normalize_assets,
            )?;

            // Write final _RES.TXT.
            let res_path = dst_huntdat.join("_RES.TXT");
            let final_res = if let Some(base_text) = base_res_text {
                append_entries_to_res(&base_text, project, vanilla_res)
            } else if vanilla_res {
                render_res_txt(&project.weapons, &project.animals, true)
            } else {
                project.render_full_res_txt(false)
            };
            std::fs::write(&res_path, final_res).map_err(io(&res_path))?;
        }
    }

    Ok(report)
}
