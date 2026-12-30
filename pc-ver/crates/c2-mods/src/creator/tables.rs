//! Full-conversion `_RES.TXT` tables (`areatable`, `spawntable`, `packtable`,
//! `trophytable`, `prices`, `accessories`) and `.c2map` area descriptors.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{fmt_bool, fmt_f32, AnimalEntry, WeaponEntry};

/// Snow particle settings (`areatable` `snow { ... }`), matching
/// `c2_formats::mee::Snow`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SnowEntry {
    pub v_spd: i32,
    pub h_spd: i32,
    pub dens: i32,
    pub rgba: [u8; 4],
    pub rad: f32,
}

impl Default for SnowEntry {
    /// Ice Age's snow defaults.
    fn default() -> Self {
        Self {
            v_spd: 192,
            h_spd: 4,
            dens: 2000,
            rgba: [240, 240, 240, 255],
            rad: 1.0,
        }
    }
}

impl SnowEntry {
    /// Format as a `snow { ... }` sub-block inside an `areatable` entry.
    pub fn to_res_block(&self) -> String {
        format!(
            " snow {{\r\n  vSpd = {}\r\n  hSpd = {}\r\n  dens = {}\r\n  red = {}\r\n  gre = {}\r\n  blu = {}\r\n  alp = {}\r\n  rad = {}\r\n }}\r\n",
            self.v_spd,
            self.h_spd,
            self.dens,
            self.rgba[0],
            self.rgba[1],
            self.rgba[2],
            self.rgba[3],
            fmt_f32(self.rad),
        )
    }
}

/// Survival mode player start and spawn rectangle for an area.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SurvivalSpotEntry {
    pub player_x: i32,
    pub player_y: i32,
    pub player_a: f32,
    pub dino_x_min: i32,
    pub dino_x_max: i32,
    pub dino_y_min: i32,
    pub dino_y_max: i32,
}

impl Default for SurvivalSpotEntry {
    fn default() -> Self {
        Self {
            player_x: 256,
            player_y: 256,
            player_a: 0.0,
            dino_x_min: 192,
            dino_x_max: 320,
            dino_y_min: 192,
            dino_y_max: 320,
        }
    }
}

/// A hunt area entry (generates both `HUNTDAT/AREAS/<stem>.c2map` and an
/// `areatable` entry in `_RES.TXT`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AreaEntry {
    pub name: String,
    pub mapfile: String,
    pub rscfile: String,
    pub pic: String,
    pub text: String,
    pub price: i32,
    pub rank: i32,
    pub snow: bool,
    pub snow_fx: Option<SnowEntry>,
    pub survival: Option<SurvivalSpotEntry>,
}

impl AreaEntry {
    /// File stem derived from `mapfile` (strips directory and `.map` extension).
    pub fn stem(&self) -> String {
        let normalized = self.mapfile.replace('\\', "/");
        let file = normalized.rsplit('/').next().unwrap_or(&normalized);
        file.strip_suffix(".map")
            .or_else(|| file.strip_suffix(".MAP"))
            .unwrap_or(file)
            .to_string()
    }

    /// Render as a `HUNTDAT/AREAS/<stem>.c2map` descriptor compatible with
    /// `c2_formats::menu_txt::parse_c2map`.
    pub fn to_c2map_text(&self) -> String {
        let mut s = String::from("info {\r\n");
        s.push_str(&format!(" name = '{}'\r\n", self.name));
        s.push_str(&format!(" mapfile = '{}'\r\n", self.mapfile));
        if !self.rscfile.is_empty() {
            s.push_str(&format!(" rscfile = '{}'\r\n", self.rscfile));
        }
        if !self.pic.is_empty() {
            s.push_str(&format!(" pic = '{}'\r\n", self.pic));
        }
        if !self.text.is_empty() {
            s.push_str(&format!(" text = '{}'\r\n", self.text));
        }
        s.push_str(&format!(" price = {}\r\n", self.price));
        if self.rank != 0 {
            s.push_str(&format!(" rank = {}\r\n", self.rank));
        }
        if self.snow {
            s.push_str(" snow = TRUE\r\n");
        }
        s.push_str("}\r\n.\r\n");
        s
    }

    /// Format as an anonymous `{ ... }` block inside `areatable { ... }`.
    pub fn to_areatable_block(&self) -> String {
        let mut s = String::from("{\r\n");
        if !self.name.is_empty() {
            s.push_str(&format!(" name = '{}'\r\n", self.name));
        }
        if !self.mapfile.is_empty() {
            s.push_str(&format!(" mapfile = '{}'\r\n", self.mapfile));
        }
        if !self.rscfile.is_empty() {
            s.push_str(&format!(" rscfile = '{}'\r\n", self.rscfile));
        }
        if !self.pic.is_empty() {
            s.push_str(&format!(" pic = '{}'\r\n", self.pic));
        }
        if !self.text.is_empty() {
            s.push_str(&format!(" text = '{}'\r\n", self.text));
        }
        if self.price != 0 {
            s.push_str(&format!(" price = {}\r\n", self.price));
        }
        if self.rank != 0 {
            s.push_str(&format!(" rank = {}\r\n", self.rank));
        }
        if self.snow {
            s.push_str(" snow = TRUE\r\n");
        }
        if let Some(fx) = &self.snow_fx {
            s.push_str(&fx.to_res_block());
        } else if self.snow {
            s.push_str(&SnowEntry::default().to_res_block());
        }
        if let Some(sv) = &self.survival {
            s.push_str(&format!(" survivalPlayerX = {}\r\n", sv.player_x));
            s.push_str(&format!(" survivalPlayerY = {}\r\n", sv.player_y));
            s.push_str(&format!(" survivalPlayerA = {}\r\n", fmt_f32(sv.player_a)));
            s.push_str(&format!(" survivalDinoXMin = {}\r\n", sv.dino_x_min));
            s.push_str(&format!(" survivalDinoXMax = {}\r\n", sv.dino_x_max));
            s.push_str(&format!(" survivalDinoYMin = {}\r\n", sv.dino_y_min));
            s.push_str(&format!(" survivalDinoYMax = {}\r\n", sv.dino_y_max));
        }
        s.push_str("}\r\n");
        s
    }
}

/// Rectangular spawn or avoid region in map cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RegionEntry {
    pub xmin: i32,
    pub xmax: i32,
    pub ymin: i32,
    pub ymax: i32,
}

impl RegionEntry {
    fn to_sub_block(self, kind: &str) -> String {
        format!(
            " {kind} {{\r\n  xmin = {}\r\n  xmax = {}\r\n  ymin = {}\r\n  ymax = {}\r\n }}\r\n",
            self.xmin, self.xmax, self.ymin, self.ymax
        )
    }
}

/// A `spawngroup { ... }` entry inside `spawntable`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpawnGroupEntry {
    pub name: String,
    pub min: i32,
    pub max: i32,
    pub rate: f32,
    pub density_multi: i32,
    pub move_forward: bool,
    pub randomise: bool,
    pub only_active_nearby: bool,
    pub stay_in_region: bool,
    pub regions: Vec<RegionEntry>,
    pub avoid: Vec<RegionEntry>,
}

impl Default for SpawnGroupEntry {
    fn default() -> Self {
        Self {
            name: String::new(),
            min: 0,
            max: 1,
            rate: 1.0,
            density_multi: 0,
            move_forward: false,
            randomise: false,
            only_active_nearby: false,
            stay_in_region: false,
            regions: Vec::new(),
            avoid: Vec::new(),
        }
    }
}

impl SpawnGroupEntry {
    /// Format as a `spawngroup { ... }` block for `spawntable`.
    pub fn to_res_block(&self) -> String {
        let mut s = String::from("spawngroup {\r\n");
        if !self.name.is_empty() {
            s.push_str(&format!(" // {}\r\n", self.name));
        }
        s.push_str(&format!(" min = {}\r\n", self.min));
        s.push_str(&format!(" max = {}\r\n", self.max));
        s.push_str(&format!(" rate = {}\r\n", fmt_f32(self.rate)));
        if self.density_multi != 0 {
            s.push_str(&format!(" densityMulti = {}\r\n", self.density_multi));
        }
        if self.move_forward {
            s.push_str(&format!(" moveForward = {}\r\n", fmt_bool(true)));
        }
        if self.randomise {
            s.push_str(&format!(" randomise = {}\r\n", fmt_bool(true)));
        }
        if self.only_active_nearby {
            s.push_str(&format!(" onlyActiveNearby = {}\r\n", fmt_bool(true)));
        }
        if self.stay_in_region {
            s.push_str(&format!(" stayInRegion = {}\r\n", fmt_bool(true)));
        }
        for r in &self.regions {
            s.push_str(&r.to_sub_block("region"));
        }
        for a in &self.avoid {
            s.push_str(&a.to_sub_block("avoid"));
        }
        s.push_str("}\r\n");
        s
    }
}

/// A link from a pack group to a spawn group index (`spawninfo { ... }`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpawnLinkEntry {
    pub group: usize,
    pub ratio: f32,
}

impl Default for SpawnLinkEntry {
    fn default() -> Self {
        Self {
            group: 0,
            ratio: 1.0,
        }
    }
}

/// A `packgroup { ... }` entry inside `packtable`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PackGroupEntry {
    pub name: String,
    pub min: i32,
    pub max: i32,
    pub density: f32,
    pub spawn: Vec<SpawnLinkEntry>,
}

impl Default for PackGroupEntry {
    fn default() -> Self {
        Self {
            name: String::new(),
            min: 1,
            max: 1,
            density: 1.0,
            spawn: Vec::new(),
        }
    }
}

impl PackGroupEntry {
    /// Format as a `packgroup { ... }` block for `packtable`.
    pub fn to_res_block(&self) -> String {
        let mut s = String::from("packgroup {\r\n");
        if !self.name.is_empty() {
            s.push_str(&format!(" // {}\r\n", self.name));
        }
        s.push_str(&format!(" min = {}\r\n", self.min));
        s.push_str(&format!(" max = {}\r\n", self.max));
        s.push_str(&format!(" density = {}\r\n", fmt_f32(self.density)));
        for link in &self.spawn {
            s.push_str(&format!(
                " spawninfo {{\r\n  spawngroup = {}\r\n  ratio = {}\r\n }}\r\n",
                link.group,
                fmt_f32(link.ratio),
            ));
        }
        s.push_str("}\r\n");
        s
    }
}

/// A trophy room placement entry (`tropinfo { ... }`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrophySpotEntry {
    pub group: Option<i32>,
    pub pos: usize,
    pub alpha: f32,
    pub beta: f32,
    pub gamma: f32,
    pub offset: [i32; 3],
    pub scale: [i32; 3],
    pub plaque: [i32; 3],
    pub anim: i32,
    pub play: bool,
}

impl Default for TrophySpotEntry {
    fn default() -> Self {
        Self {
            group: None,
            pos: 0,
            alpha: 0.0,
            beta: 0.0,
            gamma: 0.0,
            offset: [0; 3],
            scale: [0; 3],
            plaque: [0; 3],
            anim: -1,
            play: false,
        }
    }
}

impl TrophySpotEntry {
    /// Format as a `tropinfo { ... }` block for `trophytable`.
    pub fn to_res_block(&self) -> String {
        let mut s = String::from("tropinfo {\r\n");
        s.push_str(&format!(" tropPos = {}\r\n", self.pos));
        if self.alpha != 0.0 {
            s.push_str(&format!(" alpha = {}\r\n", fmt_f32(self.alpha)));
        }
        if self.beta != 0.0 {
            s.push_str(&format!(" beta = {}\r\n", fmt_f32(self.beta)));
        }
        if self.gamma != 0.0 {
            s.push_str(&format!(" gamma = {}\r\n", fmt_f32(self.gamma)));
        }
        if self.offset != [0; 3] {
            s.push_str(&format!(" xoffset = {}\r\n", self.offset[0]));
            s.push_str(&format!(" yoffset = {}\r\n", self.offset[1]));
            s.push_str(&format!(" zoffset = {}\r\n", self.offset[2]));
        }
        if self.scale != [0; 3] {
            s.push_str(&format!(" xscale = {}\r\n", self.scale[0]));
            s.push_str(&format!(" yscale = {}\r\n", self.scale[1]));
            s.push_str(&format!(" zscale = {}\r\n", self.scale[2]));
        }
        if self.plaque != [0; 3] {
            s.push_str(&format!(" xdata = {}\r\n", self.plaque[0]));
            s.push_str(&format!(" ydata = {}\r\n", self.plaque[1]));
            s.push_str(&format!(" zdata = {}\r\n", self.plaque[2]));
        }
        if self.anim >= 0 {
            s.push_str(&format!(" tropAnim = {}\r\n", self.anim));
        }
        if self.play {
            s.push_str(&format!(" playAnim = {}\r\n", fmt_bool(true)));
        }
        s.push_str("}\r\n");
        s
    }
}

/// Economy pricing configuration (`prices { ... }`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PricesConfig {
    pub start: i32,
    pub survival_start: u32,
    pub accessory_prices: [i32; 6],
}

impl Default for PricesConfig {
    fn default() -> Self {
        Self {
            start: 100,
            survival_start: 0,
            accessory_prices: [0; 6],
        }
    }
}

impl PricesConfig {
    /// Emit the `prices { ... }` section for `_RES.TXT`.
    pub fn to_res_section(
        &self,
        areas: &[AreaEntry],
        animals: &[AnimalEntry],
        weapons: &[WeaponEntry],
    ) -> String {
        let has_any = self.start != 100
            || self.survival_start != 0
            || self.accessory_prices.iter().any(|&p| p != 0)
            || areas.iter().any(|a| a.price != 0)
            || animals.iter().any(|a| a.price != 0)
            || weapons.iter().any(|w| w.price != 0);
        if !has_any {
            return String::new();
        }
        let mut s = String::from("prices {\r\n");
        s.push_str(&format!(" start = {}\r\n", self.start));
        if self.survival_start > 0 {
            s.push_str(&format!(" survival_start = {}\r\n", self.survival_start));
        }
        for a in areas {
            s.push_str(&format!(" area = {}\r\n", a.price));
        }
        for a in animals {
            if a.ai >= 10 {
                s.push_str(&format!(" dino = {}\r\n", a.price));
            }
        }
        for w in weapons {
            s.push_str(&format!(" weapon = {}\r\n", w.price));
        }
        if self.accessory_prices.iter().any(|&p| p != 0) {
            for p in self.accessory_prices {
                s.push_str(&format!(" acces = {p}\r\n"));
            }
        }
        s.push_str("}\r\n\r\n");
        s
    }
}

/// Score multipliers for hunt accessories (`accessories { ... }`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AccessoriesConfig {
    pub camo: f32,
    pub radar: f32,
    pub scent: f32,
    pub double: f32,
    pub tranq: f32,
    pub observe: f32,
}

impl Default for AccessoriesConfig {
    fn default() -> Self {
        Self {
            camo: 1.0,
            radar: 1.0,
            scent: 1.0,
            double: 1.0,
            tranq: 1.0,
            observe: 1.0,
        }
    }
}

impl AccessoriesConfig {
    fn is_default(&self) -> bool {
        (self.camo - 1.0).abs() < 1e-6
            && (self.radar - 1.0).abs() < 1e-6
            && (self.scent - 1.0).abs() < 1e-6
            && (self.double - 1.0).abs() < 1e-6
            && (self.tranq - 1.0).abs() < 1e-6
            && (self.observe - 1.0).abs() < 1e-6
    }

    /// Emit the `accessories { ... }` section for `_RES.TXT`.
    pub fn to_res_section(&self) -> String {
        if self.is_default() {
            return String::new();
        }
        format!(
            "accessories {{\r\n camo = {}\r\n radar = {}\r\n scent = {}\r\n double = {}\r\n tranq = {}\r\n observe = {}\r\n}}\r\n\r\n",
            fmt_f32(self.camo),
            fmt_f32(self.radar),
            fmt_f32(self.scent),
            fmt_f32(self.double),
            fmt_f32(self.tranq),
            fmt_f32(self.observe),
        )
    }
}

/// Render all non-empty table, price, and accessory sections for `_RES.TXT`.
#[allow(clippy::too_many_arguments)]
pub fn render_tables_sections(
    areas: &[AreaEntry],
    spawn_groups: &[SpawnGroupEntry],
    pack_groups: &[PackGroupEntry],
    trophy_spots: &[TrophySpotEntry],
    prices: &PricesConfig,
    accessories: &AccessoriesConfig,
    animals: &[AnimalEntry],
    weapons: &[WeaponEntry],
) -> String {
    let mut s = String::new();

    if !areas.is_empty() {
        s.push_str("areatable {\r\n");
        for a in areas {
            s.push_str(&a.to_areatable_block());
            s.push_str("\r\n");
        }
        s.push_str("}\r\n\r\n");
    }

    if !spawn_groups.is_empty() {
        s.push_str("spawntable {\r\n");
        for sg in spawn_groups {
            s.push_str(&sg.to_res_block());
            s.push_str("\r\n");
        }
        s.push_str("}\r\n\r\n");
    }

    if !pack_groups.is_empty() {
        s.push_str("packtable {\r\n");
        for pg in pack_groups {
            s.push_str(&pg.to_res_block());
            s.push_str("\r\n");
        }
        s.push_str("}\r\n\r\n");
    }

    if !trophy_spots.is_empty() {
        s.push_str("trophytable {\r\n");
        let mut grouped: BTreeMap<i32, Vec<&TrophySpotEntry>> = BTreeMap::new();
        let mut ungrouped: Vec<&TrophySpotEntry> = Vec::new();
        for spot in trophy_spots {
            if let Some(g) = spot.group {
                grouped.entry(g).or_default().push(spot);
            } else {
                ungrouped.push(spot);
            }
        }
        for (_g, spots) in grouped {
            s.push_str("trophygroup {\r\n");
            for spot in spots {
                for line in spot.to_res_block().lines() {
                    s.push(' ');
                    s.push_str(line);
                    s.push_str("\r\n");
                }
            }
            s.push_str("}\r\n\r\n");
        }
        for spot in ungrouped {
            s.push_str(&spot.to_res_block());
            s.push_str("\r\n");
        }
        s.push_str("}\r\n\r\n");
    }

    s.push_str(&prices.to_res_section(areas, animals, weapons));
    s.push_str(&accessories.to_res_section());
    s
}
