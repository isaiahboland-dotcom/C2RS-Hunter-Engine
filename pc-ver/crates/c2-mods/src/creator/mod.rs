//! C2RS Creator Suite project model, presets, compatibility validator, and
//! two-way exporter (C2RS add-on, standalone `.CAR`, MEE, and vanilla C2).

pub mod branding;
pub mod export;
pub mod import;
pub mod presets;
pub mod tables;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use c2_formats::res_txt::{c_atof, c_atoi, Block, CharacterDef, ResTxt, WeaponDef};
use serde::{Deserialize, Serialize};

use crate::manifest::{Deps, Engine, Files, Manifest, ModInfo, Res};
use crate::{io, ModError};

/// Whether a creator project produces a loadable add-on or a standalone game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectKind {
    Addon,
    FullConversion,
}

/// Persisted contents of `creator.toml`.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct CreatorFile {
    kind: ProjectKind,
    id: String,
    name: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    animals: Vec<AnimalEntry>,
    #[serde(default)]
    weapons: Vec<WeaponEntry>,
    #[serde(default)]
    active_car: Option<PathBuf>,
    #[serde(default)]
    areas: Vec<tables::AreaEntry>,
    #[serde(default)]
    spawn_groups: Vec<tables::SpawnGroupEntry>,
    #[serde(default)]
    pack_groups: Vec<tables::PackGroupEntry>,
    #[serde(default)]
    trophy_spots: Vec<tables::TrophySpotEntry>,
    #[serde(default)]
    prices: tables::PricesConfig,
    #[serde(default)]
    accessories: tables::AccessoriesConfig,
    #[serde(default)]
    branding: branding::BrandingConfig,
    #[serde(default)]
    sidecars: branding::C2rsSidecars,
}

/// A Creator Suite project backed by a directory on disk.
#[derive(Debug, Clone)]
pub struct CreatorProject {
    pub kind: ProjectKind,
    pub root: PathBuf,
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
    pub animals: Vec<AnimalEntry>,
    pub weapons: Vec<WeaponEntry>,
    pub active_car: Option<PathBuf>,
    pub areas: Vec<tables::AreaEntry>,
    pub spawn_groups: Vec<tables::SpawnGroupEntry>,
    pub pack_groups: Vec<tables::PackGroupEntry>,
    pub trophy_spots: Vec<tables::TrophySpotEntry>,
    pub prices: tables::PricesConfig,
    pub accessories: tables::AccessoriesConfig,
    pub branding: branding::BrandingConfig,
    pub sidecars: branding::C2rsSidecars,
}

fn unquote(s: &str) -> String {
    let t = s.trim();
    match (t.find('\''), t.rfind('\'')) {
        (Some(a), Some(b)) if b > a => t[a + 1..b].to_string(),
        _ => t.to_string(),
    }
}

fn parse_bool(s: &str) -> bool {
    let t = s.trim();
    t.eq_ignore_ascii_case("true") || t == "1" || t.eq_ignore_ascii_case("yes")
}

fn parse_rgb(s: &str) -> [u8; 3] {
    let mut parts = s
        .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .filter(|p| !p.is_empty());
    let mut next = || parts.next().map(c_atoi).unwrap_or(255).clamp(0, 255) as u8;
    [next(), next(), next()]
}

fn fmt_f32(v: f32) -> String {
    if (v - v.round()).abs() < 1e-6 {
        format!("{:.1}", v)
    } else {
        format!("{v}")
    }
}

fn fmt_bool(v: bool) -> &'static str {
    if v {
        "TRUE"
    } else {
        "FALSE"
    }
}

/// Core and Modder's Edition Engine `_RES.TXT` fields for an animal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnimalEntry {
    pub name: String,
    pub file: String,
    pub pic: String,
    pub ai: i32,
    pub call_no: i32,
    pub price: i32,
    pub rank: i32,
    pub health: i32,
    pub hp_a: i32,
    pub mass: f32,
    pub length: f32,
    pub radius: f32,
    pub scale0: i32,
    pub scale_a: i32,
    pub basescore: f32,
    pub shipdelta: f32,
    pub morph_time: f32,
    pub smell_k: f32,
    pub hear_k: f32,
    pub look_k: f32,
    pub aggress: i32,
    pub killdist: i32,
    pub defensive: bool,
    pub fear_shot_hit: bool,
    pub fear_shot_hear: bool,
    pub weave_range: f32,
    pub dont_weave: bool,
    pub dash: bool,
    pub danger_fish: bool,
    pub trex_obj_collide: bool,
    pub wlkspd: f32,
    pub runspd: f32,
    pub swmspd: f32,
    pub jmpspd: f32,
    pub flyspd: f32,
    pub gldspd: f32,
    pub tkfspd: f32,
    pub lndspd: f32,
    pub divspd: f32,
    pub canswim: bool,
    pub water_level: i32,
    pub radar: bool,
    pub rad_rgb: [u8; 3],
    pub mystery: bool,
    pub hide_binoc: bool,
    pub run_anim: i32,
    pub walk_anim: i32,
    pub swim_anim: i32,
    pub jump_anim: i32,
    pub fly_anim: i32,
    pub look_anim: i32,
    pub roar_anim: i32,
    pub die_anim: i32,
    pub sleep_anim: i32,
}

impl Default for AnimalEntry {
    fn default() -> Self {
        Self {
            name: String::new(),
            file: String::new(),
            pic: String::new(),
            ai: 10,
            call_no: -1,
            price: 0,
            rank: 0,
            health: 100,
            hp_a: 0,
            mass: 1.0,
            length: 4.0,
            radius: 100.0,
            scale0: 1000,
            scale_a: 0,
            basescore: 100.0,
            shipdelta: 0.0,
            morph_time: 0.0,
            smell_k: 0.5,
            hear_k: 0.5,
            look_k: 0.5,
            aggress: 0,
            killdist: 0,
            defensive: false,
            fear_shot_hit: true,
            fear_shot_hear: true,
            weave_range: 0.0,
            dont_weave: false,
            dash: false,
            danger_fish: false,
            trex_obj_collide: false,
            wlkspd: 0.6,
            runspd: 1.5,
            swmspd: 0.0,
            jmpspd: 0.0,
            flyspd: 0.0,
            gldspd: 0.0,
            tkfspd: 0.0,
            lndspd: 0.0,
            divspd: 0.0,
            canswim: false,
            water_level: 0,
            radar: true,
            rad_rgb: [0, 255, 0],
            mystery: false,
            hide_binoc: false,
            run_anim: -1,
            walk_anim: -1,
            swim_anim: -1,
            jump_anim: -1,
            fly_anim: -1,
            look_anim: -1,
            roar_anim: -1,
            die_anim: -1,
            sleep_anim: -1,
        }
    }
}

impl AnimalEntry {
    /// Build an `AnimalEntry` from a parsed [`CharacterDef`], also scanning
    /// `ch.extra` for MEE keys.
    pub fn from_character_def(ch: &CharacterDef) -> Self {
        let mut a = Self::default();
        if let Some(v) = &ch.name {
            a.name = v.clone();
        }
        if let Some(v) = &ch.file {
            a.file = v.clone();
        }
        if let Some(v) = &ch.pic {
            a.pic = v.clone();
        }
        if let Some(v) = ch.ai {
            a.ai = v;
        }
        if let Some(v) = ch.health {
            a.health = v;
        }
        if let Some(v) = ch.mass {
            a.mass = v;
        }
        if let Some(v) = ch.length {
            a.length = v;
        }
        if let Some(v) = ch.radius {
            a.radius = v;
        }
        if let Some(v) = ch.scale0 {
            a.scale0 = v;
        }
        if let Some(v) = ch.scale_a {
            a.scale_a = v;
        }
        if let Some(v) = ch.basescore {
            a.basescore = v as f32;
        }
        if let Some(v) = ch.shipdelta {
            a.shipdelta = v;
        }
        if let Some(v) = ch.smell {
            a.smell_k = v;
        }
        if let Some(v) = ch.hear {
            a.hear_k = v;
        }
        if let Some(v) = ch.look {
            a.look_k = v;
        }
        for e in &ch.extra {
            a.apply_kv(&e.key, &e.value);
        }
        a
    }

    /// Build an `AnimalEntry` directly from a raw `_RES.TXT` [`Block`].
    pub fn from_res_block(b: &Block) -> Self {
        Self::from_character_def(&CharacterDef::from_block(b))
    }

    fn apply_kv(&mut self, key: &str, value: &str) {
        match key.to_ascii_lowercase().as_str() {
            "callno" | "call_no" | "call" => self.call_no = c_atoi(value),
            "price" => self.price = c_atoi(value),
            "rank" => self.rank = c_atoi(value),
            "hpa" | "hp_a" => self.hp_a = c_atoi(value),
            "morphtime" | "morph_time" => self.morph_time = c_atof(value),
            "aggress" => self.aggress = c_atoi(value),
            "killdist" => self.killdist = c_atoi(value),
            "defensive" => self.defensive = parse_bool(value),
            "fearshothit" | "fear_shot_hit" => self.fear_shot_hit = parse_bool(value),
            "fearshothear" | "fear_shot_hear" => self.fear_shot_hear = parse_bool(value),
            "weaverange" | "weave_range" => self.weave_range = c_atof(value),
            "dontweave" | "dont_weave" => self.dont_weave = parse_bool(value),
            "dash" => self.dash = parse_bool(value),
            "dangerfish" | "danger_fish" => self.danger_fish = parse_bool(value),
            "trexobjcollide" | "trex_obj_collide" => self.trex_obj_collide = parse_bool(value),
            "wlkspd" => self.wlkspd = c_atof(value),
            "runspd" => self.runspd = c_atof(value),
            "swmspd" => self.swmspd = c_atof(value),
            "jmpspd" => self.jmpspd = c_atof(value),
            "flyspd" => self.flyspd = c_atof(value),
            "gldspd" => self.gldspd = c_atof(value),
            "tkfspd" => self.tkfspd = c_atof(value),
            "lndspd" => self.lndspd = c_atof(value),
            "divspd" => self.divspd = c_atof(value),
            "canswim" => self.canswim = parse_bool(value),
            "waterlevel" | "water_level" => self.water_level = c_atoi(value),
            "radar" => self.radar = parse_bool(value),
            "radrgb" | "rad_rgb" => self.rad_rgb = parse_rgb(value),
            "mystery" => self.mystery = parse_bool(value),
            "hidebinoc" | "hide_binoc" => self.hide_binoc = parse_bool(value),
            "runanim" => self.run_anim = c_atoi(value),
            "walkanim" => self.walk_anim = c_atoi(value),
            "swimanim" => self.swim_anim = c_atoi(value),
            "jumpanim" => self.jump_anim = c_atoi(value),
            "flyanim" => self.fly_anim = c_atoi(value),
            "lookanim" => self.look_anim = c_atoi(value),
            "roaranim" => self.roar_anim = c_atoi(value),
            "dieanim" => self.die_anim = c_atoi(value),
            "sleepanim" => self.sleep_anim = c_atoi(value),
            _ => {}
        }
    }

    /// Format this animal as a full MEE/C2RS `_RES.TXT` `{ ... }` block.
    pub fn to_res_block(&self) -> String {
        let mut s = String::from("{\r\n");
        let mut line = |k: &str, v: &str| {
            s.push_str(&format!(" {k} = {v}\r\n"));
        };
        line("name", &format!("'{}'", self.name));
        line("file", &format!("'{}'", self.file));
        if !self.pic.is_empty() {
            line("pic", &format!("'{}'", self.pic));
        }
        line("ai", &self.ai.to_string());
        if self.call_no >= 0 {
            line("callNo", &self.call_no.to_string());
        }
        if self.rank != 0 {
            line("rank", &self.rank.to_string());
        }
        line("health", &self.health.to_string());
        if self.hp_a != 0 {
            line("hpA", &self.hp_a.to_string());
        }
        line("mass", &fmt_f32(self.mass));
        line("length", &fmt_f32(self.length));
        line("radius", &fmt_f32(self.radius));
        line("scale0", &self.scale0.to_string());
        line("scaleA", &self.scale_a.to_string());
        line("basescore", &fmt_f32(self.basescore));
        if self.shipdelta != 0.0 {
            line("shipdelta", &fmt_f32(self.shipdelta));
        }
        if self.morph_time != 0.0 {
            line("morphTime", &fmt_f32(self.morph_time));
        }
        line("smellK", &fmt_f32(self.smell_k));
        line("hearK", &fmt_f32(self.hear_k));
        line("lookK", &fmt_f32(self.look_k));
        if self.aggress != 0 {
            line("aggress", &self.aggress.to_string());
        }
        if self.killdist != 0 {
            line("killdist", &self.killdist.to_string());
        }
        if self.defensive {
            line("defensive", fmt_bool(true));
        }
        line("fearShotHit", fmt_bool(self.fear_shot_hit));
        line("fearShotHear", fmt_bool(self.fear_shot_hear));
        if self.weave_range != 0.0 {
            line("weaveRange", &fmt_f32(self.weave_range));
        }
        if self.dont_weave {
            line("dontWeave", fmt_bool(true));
        }
        if self.dash {
            line("dash", fmt_bool(true));
        }
        if self.danger_fish {
            line("dangerFish", fmt_bool(true));
        }
        if self.trex_obj_collide {
            line("trexObjCollide", fmt_bool(true));
        }
        line("wlkspd", &fmt_f32(self.wlkspd));
        line("runspd", &fmt_f32(self.runspd));
        if self.swmspd != 0.0 {
            line("swmspd", &fmt_f32(self.swmspd));
        }
        if self.jmpspd != 0.0 {
            line("jmpspd", &fmt_f32(self.jmpspd));
        }
        if self.flyspd != 0.0 {
            line("flyspd", &fmt_f32(self.flyspd));
        }
        if self.gldspd != 0.0 {
            line("gldspd", &fmt_f32(self.gldspd));
        }
        if self.tkfspd != 0.0 {
            line("tkfspd", &fmt_f32(self.tkfspd));
        }
        if self.lndspd != 0.0 {
            line("lndspd", &fmt_f32(self.lndspd));
        }
        if self.divspd != 0.0 {
            line("divspd", &fmt_f32(self.divspd));
        }
        if self.canswim {
            line("canswim", fmt_bool(true));
        }
        if self.water_level != 0 {
            line("waterLevel", &self.water_level.to_string());
        }
        line("radar", fmt_bool(self.radar));
        line(
            "radRGB",
            &format!(
                "{} {} {}",
                self.rad_rgb[0], self.rad_rgb[1], self.rad_rgb[2]
            ),
        );
        if self.mystery {
            line("mystery", fmt_bool(true));
        }
        if self.hide_binoc {
            line("hideBinoc", fmt_bool(true));
        }
        for (k, v) in [
            ("runAnim", self.run_anim),
            ("walkAnim", self.walk_anim),
            ("swimAnim", self.swim_anim),
            ("jumpAnim", self.jump_anim),
            ("flyAnim", self.fly_anim),
            ("lookAnim", self.look_anim),
            ("roarAnim", self.roar_anim),
            ("dieAnim", self.die_anim),
            ("sleepAnim", self.sleep_anim),
        ] {
            if v >= 0 {
                line(k, &v.to_string());
            }
        }
        s.push_str("}\r\n");
        s
    }

    /// Format this animal as a vanilla C2 `_RES.TXT` block (omitting MEE keys).
    pub fn to_vanilla_res_block(&self) -> String {
        let mut s = String::from("{\r\n");
        let mut line = |k: &str, v: &str| {
            s.push_str(&format!(" {k} = {v}\r\n"));
        };
        line("name", &format!("'{}'", self.name));
        line("file", &format!("'{}'", self.file));
        if !self.pic.is_empty() {
            line("pic", &format!("'{}'", self.pic));
        }
        line("ai", &self.ai.to_string());
        line("health", &self.health.to_string());
        line("mass", &fmt_f32(self.mass));
        line("length", &fmt_f32(self.length));
        line("radius", &fmt_f32(self.radius));
        line("scale0", &self.scale0.to_string());
        line("scaleA", &self.scale_a.to_string());
        line("basescore", &((self.basescore.round()) as i32).to_string());
        if self.shipdelta != 0.0 {
            line("shipdelta", &fmt_f32(self.shipdelta));
        }
        line("smell", &fmt_f32(self.smell_k));
        line("hear", &fmt_f32(self.hear_k));
        line("look", &fmt_f32(self.look_k));
        s.push_str("}\r\n");
        s
    }
}

/// Core and Modder's Edition Engine `_RES.TXT` fields for a weapon.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeaponEntry {
    pub name: String,
    pub file: String,
    pub pic1: String,
    pub picc: String,
    pub b_model: String,
    pub gunshot: String,
    pub price: i32,
    pub rank: i32,
    pub land_power: f32,
    pub land_prec: f32,
    pub land_veloc: f32,
    pub land_fall: f32,
    pub aqua_power: f32,
    pub aqua_prec: f32,
    pub aqua_veloc: f32,
    pub aqua_fall: f32,
    pub loud: f32,
    pub rate: f32,
    pub shots: i32,
    pub reload: i32,
    pub trace: i32,
    pub cannot_mortal: bool,
    pub harpoon: bool,
    pub retrieve: bool,
    pub optic: f32,
    pub unzoom: bool,
    pub shake: f32,
    pub recoil: f32,
    pub can_run: bool,
    pub semi_auto: bool,
    pub full_auto: bool,
    pub must_rack: bool,
    pub auto_rack: bool,
    pub auto_reload: bool,
    pub cross: bool,
    pub cro_rgb: [u8; 3],
    pub muzzflash: bool,
    pub chamflash: bool,
    pub radar: bool,
    pub rad_rgb: [u8; 3],
    pub rad_time: i32,
    pub get_anim: i32,
    pub sht_anim: i32,
    pub put_anim: i32,
    pub rld_anim_full: i32,
    pub rld_anim_part: i32,
    pub rck_anim: i32,
}

impl Default for WeaponEntry {
    fn default() -> Self {
        Self {
            name: String::new(),
            file: String::new(),
            pic1: String::new(),
            picc: String::new(),
            b_model: String::new(),
            gunshot: String::new(),
            price: 0,
            rank: 0,
            land_power: 1.0,
            land_prec: 1.0,
            land_veloc: 0.0,
            land_fall: 0.0,
            aqua_power: 0.0,
            aqua_prec: 0.0,
            aqua_veloc: 0.0,
            aqua_fall: 0.0,
            loud: 0.5,
            rate: 1.0,
            shots: 6,
            reload: 1,
            trace: 1,
            cannot_mortal: false,
            harpoon: false,
            retrieve: false,
            optic: 0.0,
            unzoom: false,
            shake: 0.0,
            recoil: 0.0,
            can_run: true,
            semi_auto: true,
            full_auto: false,
            must_rack: false,
            auto_rack: false,
            auto_reload: false,
            cross: true,
            cro_rgb: [255, 255, 255],
            muzzflash: true,
            chamflash: false,
            radar: false,
            rad_rgb: [255, 0, 0],
            rad_time: 0,
            get_anim: -1,
            sht_anim: -1,
            put_anim: -1,
            rld_anim_full: -1,
            rld_anim_part: -1,
            rck_anim: -1,
        }
    }
}

impl WeaponEntry {
    /// Build a `WeaponEntry` from a parsed [`WeaponDef`], also scanning
    /// `w.extra` for MEE keys.
    pub fn from_weapon_def(w: &WeaponDef) -> Self {
        let mut e = Self::default();
        if let Some(v) = &w.name {
            e.name = v.clone();
        }
        if let Some(v) = &w.file {
            e.file = v.clone();
        }
        if let Some(v) = &w.pic {
            e.pic1 = v.clone();
        }
        if let Some(v) = w.power {
            e.land_power = v;
        }
        if let Some(v) = w.prec {
            e.land_prec = v;
        }
        if let Some(v) = w.loud {
            e.loud = v;
        }
        if let Some(v) = w.rate {
            e.rate = v;
        }
        if let Some(v) = w.shots {
            e.shots = v;
        }
        if let Some(v) = w.reload {
            e.reload = v;
        }
        if let Some(v) = w.trace {
            e.trace = v;
        }
        if let Some(v) = w.optic {
            e.optic = v;
        }
        if let Some(v) = w.fall {
            e.land_fall = v as f32;
        }
        for kv in &w.extra {
            e.apply_kv(&kv.key, &kv.value);
        }
        e
    }

    /// Build a `WeaponEntry` directly from a raw `_RES.TXT` [`Block`].
    pub fn from_res_block(b: &Block) -> Self {
        Self::from_weapon_def(&WeaponDef::from_block(b))
    }

    fn apply_kv(&mut self, key: &str, value: &str) {
        match key.to_ascii_lowercase().as_str() {
            "pic1" => self.pic1 = unquote(value),
            "picc" => self.picc = unquote(value),
            "bmodel" | "b_model" => self.b_model = unquote(value),
            "gunshot" => self.gunshot = unquote(value),
            "price" => self.price = c_atoi(value),
            "rank" => self.rank = c_atoi(value),
            "landpower" | "land_power" => self.land_power = c_atof(value),
            "landprec" | "land_prec" => self.land_prec = c_atof(value),
            "landveloc" | "land_veloc" => self.land_veloc = c_atof(value),
            "landfall" | "land_fall" => self.land_fall = c_atof(value),
            "aquapower" | "aqua_power" => self.aqua_power = c_atof(value),
            "aquaprec" | "aqua_prec" => self.aqua_prec = c_atof(value),
            "aquaveloc" | "aqua_veloc" => self.aqua_veloc = c_atof(value),
            "aquafall" | "aqua_fall" => self.aqua_fall = c_atof(value),
            "cannotmortal" | "cannot_mortal" => self.cannot_mortal = parse_bool(value),
            "harpoon" => self.harpoon = parse_bool(value),
            "retrieve" => self.retrieve = parse_bool(value),
            "unzoom" => self.unzoom = parse_bool(value),
            "shake" => self.shake = c_atof(value),
            "recoil" => self.recoil = c_atof(value),
            "canrun" | "can_run" => self.can_run = parse_bool(value),
            "semiauto" | "semi_auto" => self.semi_auto = parse_bool(value),
            "fullauto" | "full_auto" => self.full_auto = parse_bool(value),
            "mustrack" | "must_rack" => self.must_rack = parse_bool(value),
            "autorack" | "auto_rack" => self.auto_rack = parse_bool(value),
            "autoreload" | "auto_reload" => self.auto_reload = parse_bool(value),
            "cross" => self.cross = parse_bool(value),
            "crorgb" | "cro_rgb" => self.cro_rgb = parse_rgb(value),
            "muzzflash" => self.muzzflash = parse_bool(value),
            "chamflash" => self.chamflash = parse_bool(value),
            "radar" => self.radar = parse_bool(value),
            "radrgb" | "rad_rgb" => self.rad_rgb = parse_rgb(value),
            "radtime" | "rad_time" => self.rad_time = c_atoi(value),
            "getanim" => self.get_anim = c_atoi(value),
            "shtanim" => self.sht_anim = c_atoi(value),
            "putanim" => self.put_anim = c_atoi(value),
            "rldanimfull" | "rld_anim_full" => self.rld_anim_full = c_atoi(value),
            "rldanimpart" | "rld_anim_part" => self.rld_anim_part = c_atoi(value),
            "rckanim" => self.rck_anim = c_atoi(value),
            _ => {}
        }
    }

    /// Format this weapon as a full MEE/C2RS `_RES.TXT` `{ ... }` block.
    pub fn to_res_block(&self) -> String {
        let mut s = String::from("{\r\n");
        let mut line = |k: &str, v: &str| {
            s.push_str(&format!(" {k} = {v}\r\n"));
        };
        line("name", &format!("'{}'", self.name));
        line("file", &format!("'{}'", self.file));
        if !self.pic1.is_empty() {
            line("pic", &format!("'{}'", self.pic1));
        }
        if !self.picc.is_empty() {
            line("picc", &format!("'{}'", self.picc));
        }
        if !self.b_model.is_empty() {
            line("bmodel", &format!("'{}'", self.b_model));
        }
        if !self.gunshot.is_empty() {
            line("gunshot", &format!("'{}'", self.gunshot));
        }
        if self.rank != 0 {
            line("rank", &self.rank.to_string());
        }
        line("power", &fmt_f32(self.land_power));
        line("prec", &fmt_f32(self.land_prec));
        if self.land_veloc != 0.0 {
            line("landVeloc", &fmt_f32(self.land_veloc));
        }
        if self.land_fall != 0.0 {
            line("fall", &fmt_f32(self.land_fall));
        }
        if self.aqua_power != 0.0 {
            line("aquaPower", &fmt_f32(self.aqua_power));
        }
        if self.aqua_prec != 0.0 {
            line("aquaPrec", &fmt_f32(self.aqua_prec));
        }
        if self.aqua_veloc != 0.0 {
            line("aquaVeloc", &fmt_f32(self.aqua_veloc));
        }
        if self.aqua_fall != 0.0 {
            line("aquaFall", &fmt_f32(self.aqua_fall));
        }
        line("loud", &fmt_f32(self.loud));
        line("rate", &fmt_f32(self.rate));
        line("shots", &self.shots.to_string());
        line("reload", &self.reload.to_string());
        line("trace", &self.trace.to_string());
        if self.cannot_mortal {
            line("cannotMortal", fmt_bool(true));
        }
        if self.harpoon {
            line("harpoon", fmt_bool(true));
        }
        if self.retrieve {
            line("retrieve", fmt_bool(true));
        }
        if self.optic != 0.0 {
            line("optic", &fmt_f32(self.optic));
        }
        if self.unzoom {
            line("unzoom", fmt_bool(true));
        }
        if self.shake != 0.0 {
            line("shake", &fmt_f32(self.shake));
        }
        if self.recoil != 0.0 {
            line("recoil", &fmt_f32(self.recoil));
        }
        line("canRun", fmt_bool(self.can_run));
        line("semiAuto", fmt_bool(self.semi_auto));
        if self.full_auto {
            line("fullAuto", fmt_bool(true));
        }
        if self.must_rack {
            line("mustRack", fmt_bool(true));
        }
        if self.auto_rack {
            line("autoRack", fmt_bool(true));
        }
        if self.auto_reload {
            line("autoReload", fmt_bool(true));
        }
        line("cross", fmt_bool(self.cross));
        line(
            "croRGB",
            &format!(
                "{} {} {}",
                self.cro_rgb[0], self.cro_rgb[1], self.cro_rgb[2]
            ),
        );
        line("muzzflash", fmt_bool(self.muzzflash));
        if self.chamflash {
            line("chamflash", fmt_bool(true));
        }
        if self.radar {
            line("radar", fmt_bool(true));
            line(
                "radRGB",
                &format!(
                    "{} {} {}",
                    self.rad_rgb[0], self.rad_rgb[1], self.rad_rgb[2]
                ),
            );
            if self.rad_time != 0 {
                line("radTime", &self.rad_time.to_string());
            }
        }
        for (k, v) in [
            ("getAnim", self.get_anim),
            ("shtAnim", self.sht_anim),
            ("putAnim", self.put_anim),
            ("rldAnimFull", self.rld_anim_full),
            ("rldAnimPart", self.rld_anim_part),
            ("rckAnim", self.rck_anim),
        ] {
            if v >= 0 {
                line(k, &v.to_string());
            }
        }
        s.push_str("}\r\n");
        s
    }

    /// Format this weapon as a vanilla C2 `_RES.TXT` block (omitting MEE keys).
    pub fn to_vanilla_res_block(&self) -> String {
        let mut s = String::from("{\r\n");
        let mut line = |k: &str, v: &str| {
            s.push_str(&format!(" {k} = {v}\r\n"));
        };
        line("name", &format!("'{}'", self.name));
        line("file", &format!("'{}'", self.file));
        if !self.pic1.is_empty() {
            line("pic", &format!("'{}'", self.pic1));
        }
        line("power", &fmt_f32(self.land_power));
        line("prec", &fmt_f32(self.land_prec));
        line("loud", &fmt_f32(self.loud));
        line("rate", &fmt_f32(self.rate));
        line("shots", &self.shots.to_string());
        line("reload", &self.reload.to_string());
        line("trace", &self.trace.to_string());
        if self.optic != 0.0 {
            line("optic", "1");
        }
        if self.land_fall != 0.0 {
            line("fall", &(self.land_fall.round() as i32).to_string());
        }
        s.push_str("}\r\n");
        s
    }
}

pub(crate) fn render_res_txt(
    weapons: &[WeaponEntry],
    animals: &[AnimalEntry],
    vanilla: bool,
) -> String {
    let mut s = String::new();
    s.push_str("weapons {\r\n");
    for w in weapons {
        s.push_str(&if vanilla {
            w.to_vanilla_res_block()
        } else {
            w.to_res_block()
        });
        s.push_str("\r\n");
    }
    s.push_str("}\r\n\r\n");

    s.push_str("characters {\r\n");
    for a in animals {
        s.push_str(&if vanilla {
            a.to_vanilla_res_block()
        } else {
            a.to_res_block()
        });
        s.push_str("\r\n");
    }
    s.push_str("}\r\n\r\n");

    let has_prices = weapons.iter().any(|w| w.price != 0) || animals.iter().any(|a| a.price != 0);
    if has_prices {
        s.push_str("prices {\r\n");
        for a in animals {
            if a.ai >= 10 {
                s.push_str(&format!(" dino = {}\r\n", a.price));
            }
        }
        for w in weapons {
            s.push_str(&format!(" weapon = {}\r\n", w.price));
        }
        s.push_str("}\r\n\r\n");
    }

    s.push_str(".\r\n");
    s
}

impl CreatorProject {
    /// Create a new add-on project rooted at `root`.
    pub fn new_addon(root: PathBuf, id: &str, name: &str) -> Self {
        Self {
            kind: ProjectKind::Addon,
            root,
            id: id.to_string(),
            name: name.to_string(),
            author: String::new(),
            version: "1.0.0".to_string(),
            description: String::new(),
            animals: Vec::new(),
            weapons: Vec::new(),
            active_car: None,
            areas: Vec::new(),
            spawn_groups: Vec::new(),
            pack_groups: Vec::new(),
            trophy_spots: Vec::new(),
            prices: tables::PricesConfig::default(),
            accessories: tables::AccessoriesConfig::default(),
            branding: branding::BrandingConfig::default(),
            sidecars: branding::C2rsSidecars::default(),
        }
    }

    /// Create a new full-conversion project rooted at `root`.
    pub fn new_full_conversion(root: PathBuf, id: &str, name: &str) -> Self {
        Self {
            kind: ProjectKind::FullConversion,
            root,
            id: id.to_string(),
            name: name.to_string(),
            author: String::new(),
            version: "1.0.0".to_string(),
            description: String::new(),
            animals: Vec::new(),
            weapons: Vec::new(),
            active_car: None,
            areas: Vec::new(),
            spawn_groups: Vec::new(),
            pack_groups: Vec::new(),
            trophy_spots: Vec::new(),
            prices: tables::PricesConfig::default(),
            accessories: tables::AccessoriesConfig::default(),
            branding: branding::BrandingConfig::default(),
            sidecars: branding::C2rsSidecars::default(),
        }
    }

    /// Build a [`Manifest`] describing this project (used for `mod.toml`).
    pub fn to_manifest(&self) -> Manifest {
        Manifest {
            info: ModInfo {
                id: self.id.clone(),
                name: self.name.clone(),
                version: self.version.clone(),
                authors: if self.author.trim().is_empty() {
                    Vec::new()
                } else {
                    vec![self.author.clone()]
                },
                source_url: String::new(),
            },
            files: Files::default(),
            res: Res {
                adds_dinos: self
                    .animals
                    .iter()
                    .map(|a| a.name.to_ascii_lowercase())
                    .collect(),
                modifies_dinos: Vec::new(),
                adds_weapons: self
                    .weapons
                    .iter()
                    .map(|w| w.name.to_ascii_lowercase())
                    .collect(),
                modifies_weapons: Vec::new(),
            },
            deps: Deps::default(),
            engine: Engine::default(),
            multiplayer: None,
        }
    }

    /// Render this project's `_RES.TXT`, including MEE tables, prices, and
    /// accessories when `vanilla` is `false`.
    pub(crate) fn render_full_res_txt(&self, vanilla: bool) -> String {
        if vanilla {
            return render_res_txt(&self.weapons, &self.animals, true);
        }
        let mut s = String::new();
        s.push_str("weapons {\r\n");
        for w in &self.weapons {
            s.push_str(&w.to_res_block());
            s.push_str("\r\n");
        }
        s.push_str("}\r\n\r\n");

        s.push_str("characters {\r\n");
        for a in &self.animals {
            s.push_str(&a.to_res_block());
            s.push_str("\r\n");
        }
        s.push_str("}\r\n\r\n");

        s.push_str(&tables::render_tables_sections(
            &self.areas,
            &self.spawn_groups,
            &self.pack_groups,
            &self.trophy_spots,
            &self.prices,
            &self.accessories,
            &self.animals,
            &self.weapons,
        ));
        s.push_str(".\r\n");
        s
    }

    /// Save `creator.toml`, `mod.toml` (when [`ProjectKind::Addon`]),
    /// `HUNTDAT/_RES.TXT`, `.c2map` descriptors, branding texts/themes, and
    /// C2RS sidecars under `self.root`.
    pub fn save(&self) -> Result<(), ModError> {
        let huntdat = self.root.join("HUNTDAT");
        std::fs::create_dir_all(&huntdat).map_err(io(&huntdat))?;

        let cf = CreatorFile {
            kind: self.kind,
            id: self.id.clone(),
            name: self.name.clone(),
            author: self.author.clone(),
            version: self.version.clone(),
            description: self.description.clone(),
            animals: self.animals.clone(),
            weapons: self.weapons.clone(),
            active_car: self.active_car.clone(),
            areas: self.areas.clone(),
            spawn_groups: self.spawn_groups.clone(),
            pack_groups: self.pack_groups.clone(),
            trophy_spots: self.trophy_spots.clone(),
            prices: self.prices.clone(),
            accessories: self.accessories.clone(),
            branding: self.branding.clone(),
            sidecars: self.sidecars.clone(),
        };
        let creator_path = self.root.join("creator.toml");
        let creator_text = toml::to_string_pretty(&cf).map_err(|e| ModError::Manifest {
            path: creator_path.clone(),
            message: format!("failed to serialize creator.toml: {e}"),
        })?;
        std::fs::write(&creator_path, creator_text).map_err(io(&creator_path))?;

        if self.kind == ProjectKind::Addon {
            let mod_path = self.root.join("mod.toml");
            std::fs::write(&mod_path, self.to_manifest().to_toml()).map_err(io(&mod_path))?;
        }

        let res_path = huntdat.join("_RES.TXT");
        let res_text = self.render_full_res_txt(false);
        std::fs::write(&res_path, res_text).map_err(io(&res_path))?;

        if !self.areas.is_empty() {
            let areas_dir = huntdat.join("AREAS");
            std::fs::create_dir_all(&areas_dir).map_err(io(&areas_dir))?;
            for area in &self.areas {
                let stem = area.stem();
                if !stem.is_empty() {
                    let c2map_path = areas_dir.join(format!("{stem}.c2map"));
                    std::fs::write(&c2map_path, area.to_c2map_text()).map_err(io(&c2map_path))?;
                }
            }
        }

        for entry in &self.branding.menu_texts {
            if entry.rel_path.trim().is_empty() {
                continue;
            }
            let path = self.root.join(&entry.rel_path);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(io(parent))?;
            }
            std::fs::write(&path, &entry.content).map_err(io(&path))?;
        }

        if let Some(theme_toml) = &self.branding.theme_toml {
            if !theme_toml.is_empty() {
                let theme_dir = self.root.join("themes").join(&self.id);
                std::fs::create_dir_all(&theme_dir).map_err(io(&theme_dir))?;
                let theme_path = theme_dir.join("theme.toml");
                std::fs::write(&theme_path, theme_toml).map_err(io(&theme_path))?;
            }
        }

        branding::write_sidecars(&self.root, &self.sidecars)?;
        Ok(())
    }

    /// Open a project from:
    /// - a directory containing `creator.toml`
    /// - a directory containing `mod.toml` or `HUNTDAT/_RES.TXT`
    /// - a single `.car` file (wrapped into an [`ProjectKind::Addon`] project
    ///   rooted at its parent directory with `active_car = Some(path)`)
    pub fn open(path: &Path) -> Result<Self, ModError> {
        if path.is_file()
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("car"))
        {
            let root = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            let stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "car".to_string());
            let mut proj = Self::new_addon(root, &crate::manifest::slug(&stem), &stem);
            proj.active_car = Some(path.to_path_buf());
            return Ok(proj);
        }

        let creator_path = path.join("creator.toml");
        if creator_path.is_file() {
            let text = std::fs::read_to_string(&creator_path).map_err(io(&creator_path))?;
            let cf: CreatorFile = toml::from_str(&text).map_err(|e| ModError::Manifest {
                path: creator_path,
                message: format!("invalid creator.toml: {e}"),
            })?;
            let mut sidecars = cf.sidecars;
            let disk_sidecars = branding::read_sidecars(path);
            if sidecars.rules_txt.is_empty() && !disk_sidecars.rules_txt.is_empty() {
                sidecars.rules_txt = disk_sidecars.rules_txt;
            }
            if sidecars.behavior_txt.is_empty() && !disk_sidecars.behavior_txt.is_empty() {
                sidecars.behavior_txt = disk_sidecars.behavior_txt;
            }
            if sidecars.predation_txt.is_empty() && !disk_sidecars.predation_txt.is_empty() {
                sidecars.predation_txt = disk_sidecars.predation_txt;
            }
            if sidecars.flee_txt.is_empty() && !disk_sidecars.flee_txt.is_empty() {
                sidecars.flee_txt = disk_sidecars.flee_txt;
            }
            if sidecars.map_rules_txt.is_empty() && !disk_sidecars.map_rules_txt.is_empty() {
                sidecars.map_rules_txt = disk_sidecars.map_rules_txt;
            }

            let mut branding_cfg = cf.branding;
            if branding_cfg.theme_toml.is_none() {
                let theme_path = path.join("themes").join(&cf.id).join("theme.toml");
                if let Ok(t) = std::fs::read_to_string(&theme_path) {
                    branding_cfg.theme_toml = Some(t);
                }
            }

            return Ok(Self {
                kind: cf.kind,
                root: path.to_path_buf(),
                id: cf.id,
                name: cf.name,
                author: cf.author,
                version: cf.version,
                description: cf.description,
                animals: cf.animals,
                weapons: cf.weapons,
                active_car: cf.active_car,
                areas: cf.areas,
                spawn_groups: cf.spawn_groups,
                pack_groups: cf.pack_groups,
                trophy_spots: cf.trophy_spots,
                prices: cf.prices,
                accessories: cf.accessories,
                branding: branding_cfg,
                sidecars,
            });
        }

        let folder_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "project".to_string());
        let mod_path = crate::pack::find_path(path, "mod.toml");
        let res_path = crate::pack::find_path(path, "HUNTDAT/_RES.TXT");

        if mod_path.is_none() && res_path.is_none() {
            return Err(ModError::NoHuntdat(path.to_path_buf()));
        }

        let kind = if mod_path.is_some() {
            ProjectKind::Addon
        } else {
            ProjectKind::FullConversion
        };
        let mut proj = Self {
            kind,
            root: path.to_path_buf(),
            id: crate::manifest::slug(&folder_name),
            name: folder_name,
            author: String::new(),
            version: "1.0.0".to_string(),
            description: String::new(),
            animals: Vec::new(),
            weapons: Vec::new(),
            active_car: None,
            areas: Vec::new(),
            spawn_groups: Vec::new(),
            pack_groups: Vec::new(),
            trophy_spots: Vec::new(),
            prices: tables::PricesConfig::default(),
            accessories: tables::AccessoriesConfig::default(),
            branding: branding::BrandingConfig::default(),
            sidecars: branding::read_sidecars(path),
        };

        if let Some(mp) = mod_path {
            let text = std::fs::read_to_string(&mp).map_err(io(&mp))?;
            if let Ok(m) = Manifest::parse(&text) {
                if !m.info.id.is_empty() {
                    proj.id = m.info.id;
                }
                if !m.info.name.is_empty() {
                    proj.name = m.info.name;
                }
                if !m.info.version.is_empty() {
                    proj.version = m.info.version;
                }
                if let Some(a) = m.info.authors.first() {
                    proj.author = a.clone();
                }
            }
        }

        if let Some(rp) = res_path {
            let bytes = std::fs::read(&rp).map_err(io(&rp))?;
            let text = String::from_utf8_lossy(&bytes);
            if let Ok(res) = ResTxt::parse(&text) {
                if let Some(sec) = res.section("characters") {
                    proj.animals = sec.blocks.iter().map(AnimalEntry::from_res_block).collect();
                }
                if let Some(sec) = res.section("weapons") {
                    proj.weapons = sec.blocks.iter().map(WeaponEntry::from_res_block).collect();
                }
                if let Some(prices) = res.to_data().prices {
                    let mut hunt_idx = 0usize;
                    for a in &mut proj.animals {
                        if a.ai >= 10 {
                            if let Some(&p) = prices.dino.get(hunt_idx) {
                                a.price = p;
                            }
                            hunt_idx += 1;
                        }
                    }
                    for (i, w) in proj.weapons.iter_mut().enumerate() {
                        if let Some(&p) = prices.weapon.get(i) {
                            w.price = p;
                        }
                    }
                }
            }
        }

        Ok(proj)
    }

    /// Resolve `self.active_car` relative to `self.root` or `self.root/HUNTDAT`.
    pub fn active_car_path(&self) -> Option<PathBuf> {
        let p = self.active_car.as_ref()?;
        if p.is_absolute() {
            return Some(p.clone());
        }
        let direct = self.root.join(p);
        if direct.exists() {
            return Some(direct);
        }
        let in_huntdat = self.root.join("HUNTDAT").join(p);
        if in_huntdat.exists() {
            return Some(in_huntdat);
        }
        Some(direct)
    }
}
