//! Starting a hunt from a cooked pack and turning 3DS input into the
//! simulation's controls.

mod controls;
mod load;
mod setup;
mod start;

use std::rc::Rc;

use anyhow::Result;
use c2_core::area::Area;
use c2_core::dhc::hunt_end::console::Books;
use c2_core::game::trophy_room;
use c2_core::game::{GameEvent, Hunt};
use c2_core::load as core_load;
use c2_formats::car::Car;
use c2_formats::sav::Save;
use c2_vfs::Vfs;

use self::load as load_phases;
use crate::budget::Plan;
use crate::rules::Rules;
use crate::world::DrawInfo;

pub use controls::Pad;
pub use setup::Setup;

/// Simulation step: 20 ms, half the PC's rate. Every animal costs about
/// 0.1 ms a step on an Old 3DS; the original updates once per frame with
/// any `TimeDt`, so the game plays the same, and the camera is
/// interpolated between steps.
pub const TICK_MS: u32 = 20;
/// Most ticks run in one frame (40 ms of game time).
pub const MAX_TICKS: u32 = 4;

use crate::pack_info::{kv, WeaponModel};
pub use crate::pack_info::{PackInfo, PACK_OLDEST, PACK_VERSION};

impl PackInfo {
    /// How to draw `area` (`C2RS/AREAn/INFO.TXT`).
    pub fn draw_info(&self, vfs: &Vfs, area: &str) -> DrawInfo {
        let m = kv(&String::from_utf8_lossy(
            &vfs.read(&format!("C2RS/{area}/INFO.TXT"))
                .unwrap_or_default(),
        ));
        let num = |k: &str, d: usize| m.get(k).and_then(|v| v.parse().ok()).unwrap_or(d);
        DrawInfo {
            area: area.to_string(),
            tile: num("terrain_tile", 64),
            cols: num("atlas_cols", 16),
            view: self.view,
            detail: self.detail.min(self.view),
            object_view: self.object_view,
            terrain_count: num("terrain_count", 1),
            all_sprites: false,
            shadows: false,
        }
    }
}

/// The most snowflakes on the 3DS (an area asks for up to 2000).
const SNOW_MAX: usize = 300;

/// A fish's spray on the 3DS: bursts of five drops, and water rings (each
/// one posed and drawn on its own).
const SPRAY_CAP: c2_core::effects::SprayCap = c2_core::effects::SprayCap {
    bursts: 60,
    rings: 64,
};

/// The most animals in a survival wave on the 3DS.
pub const SURVIVAL_MAX: usize = 6;

/// The phone's `ctViewR` (`Game::Process`: 19 456 units, fixed): how far
/// animals notice, chase and give up on the hunter with "3DS friendly" off.
pub const MOBILE_VIEW_R: i32 = 76;

pub struct Game {
    pub info: PackInfo,
    pub setup: Setup,
    pub draw: DrawInfo,
    pub area: Area,
    pub hunt: Hunt,
    /// Per character; the skins of one body hold the same one (`bodies`).
    pub cars: Vec<Option<Rc<Car>>>,
    /// Per character, the name its model is cooked under (`C2RS/M/`).
    pub keys: Vec<String>,
    pub weapon_cars: Vec<Option<Car>>,
    /// Per weapon, where the pack has its model for this hunt (`None`: it
    /// doesn't).
    pub weapon_models: Vec<Option<WeaponModel>>,
    pub events: Vec<GameEvent>,
    acc_ms: f32,
    /// Ticks run by the last `update`.
    pub ticks_last: u32,
    /// `RunMode`.
    pub run: bool,
    /// Stealth crouch: crouched (ZL toggles).
    pub crouched: bool,
    /// Crouch on L: how long it has been held (ms).
    l_ms: f32,
    /// Crouch on D-Pad Up: 0 walk, 1 run, 2 crouch.
    gait: u8,
    /// The trophy room's question waiting for A / B.
    pub ask: Option<TrophyAsk>,
    /// The trophy room's memory plan (`None` outside it).
    pub trophy_plan: Option<trophy_room::RoomPlan>,
    /// The hunt's memory plan: what was loaded and the animals' limits.
    pub plan: Plan,
    /// The gyroscope, on for a stealth hunt: raw-to-degrees/s.
    gyro: Option<f32>,
    /// Extra ammo refills left.
    pub resupplies: u32,
    pub prev_cam: [f32; 3],
}

/// What the trophy room asks before doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrophyAsk {
    Remove,
    Lock,
}

/// Frees what the 3DS doesn't need once the GPU has its copies.
fn trim(area: &mut Area) {
    area.rsc.textures = Vec::new();
    area.rsc.skies = Default::default();
    area.rsc.random_sounds = Vec::new();
    for a in &mut area.rsc.ambients {
        a.pcm = Vec::new();
    }
    for o in &mut area.rsc.objects {
        o.model.mesh.texture = Vec::new();
        o.sprite = Vec::new();
    }
    area.map.texture2 = Vec::new();
    for (i, l) in area.map.light.iter_mut().enumerate() {
        if i != area.time as usize {
            *l = Vec::new();
        }
    }
}

impl Game {
    /// Loads what `setup` needs: its area, the hunter, ambient and target
    /// animals, the carried weapons.
    pub fn load(
        vfs: &Vfs,
        info: PackInfo,
        setup: Setup,
        room: Save,
        seed: u32,
        progress: &mut dyn FnMut(&str),
    ) -> Result<Self> {
        // The area first, while the heap is empty: it needs the largest
        // blocks. Its map and resources, the biggest files, are read in pieces.
        // `c2-cook`'s `load_peak` repeats these steps; keep them in step.
        // It reads both files whole, so its figure errs high.
        let mut setup = setup;
        setup.silent_calls = load_phases::silent_calls(vfs, &setup);
        progress(&c2_core::text::trf(
            c2_core::text::Key::CommonLoadingArea,
            &[&setup.area],
        ));
        let area = core_load::area_with(vfs, &setup.area, setup.time, true)?;
        progress(c2_core::text::tr(c2_core::text::Key::CommonLoadingRules));
        let menu_rules = Rules::load(vfs)?;
        // The species registry (docs/SPECIES-VARIANTS.md P11): trophies
        // taken with a registry token follow their animal; an unreadable
        // file is left out (the hunt plays as without it).
        let registry = core_load::species_registry(vfs).and_then(Result::ok);
        let mut room = room;
        if let Some(reg) = &registry {
            c2_core::dino::registry::remap_room(reg, &mut room);
        }
        let rules = menu_rules.hunt_with(&setup.area, setup.time, setup.targets, &setup.roamers);
        progress(c2_core::text::tr(c2_core::text::Key::CommonLoadingAnimals));
        let (trophies, trophy_plan) = load_phases::trophy_models(vfs, &info, &setup, &rules, &room);
        let ambients = load_phases::random_ambients(&setup, &rules, seed);
        // The memory plan: the picks, then the instance's secret animals
        // (`_RULES.TXT`) and the map's own roamers, ambient animals and
        // aquatic ones as far as memory goes (`budget.rs`).
        let mut inst = core_load::rules(vfs);
        let hunting = !setup.trophy() && setup.survival.is_none();
        let dens = room.options.dens;
        let plan = setup.plan(&info, &rules, &inst, dens, ambients, Some(seed));
        let (species, cars) = load_phases::animals(
            vfs,
            &info,
            &setup,
            &rules,
            &menu_rules,
            registry.as_ref(),
            &trophies,
            &plan,
            &mut inst,
        );
        let res = &rules.res;
        progress(c2_core::text::tr(c2_core::text::Key::CommonLoadingWeapons));
        let carried = setup.carried();
        let (weapon_models, weapon_cars, weapon_info) =
            load_phases::weapons(vfs, &info, res, &carried);
        let ship_ms = core_load::ship_anim_ms(vfs);
        let seed = start::next_seed(seed);
        let mut hunt = start::new_hunt(
            &area,
            &setup,
            &plan,
            &species,
            rules.tables.as_ref(),
            &weapon_info,
            ship_ms,
            seed,
            room,
            trophy_plan.as_ref().is_some_and(|p| p.low_memory()),
        );
        start::apply_rules(
            vfs,
            &setup,
            &area,
            &rules,
            &menu_rules,
            &plan,
            &inst,
            hunting,
            &mut hunt,
        );
        start::finish_hunt(&info, &setup, &area, &mut hunt);
        anyhow::ensure!(
            hunt.survival.as_ref().is_none_or(|s| s.opts.budget_ready()),
            c2_core::text::tr(c2_core::text::Key::SurvivalErrAttacker)
        );
        let keys = rules.keys;
        let resupplies = setup.resupplies;
        let setup_stealth = setup.stealth;
        Ok(Self {
            prev_cam: hunt.camera().0,
            draw: DrawInfo {
                all_sprites: setup.tree_sprites,
                shadows: setup.shadows,
                ..info.draw_info(vfs, &setup.area)
            },
            info,
            setup,
            area,
            hunt,
            cars,
            keys,
            weapon_cars,
            weapon_models,
            events: Vec::new(),
            acc_ms: 0.0,
            ticks_last: 0,
            run: false,
            crouched: false,
            l_ms: 0.0,
            gait: 0,
            ask: None,
            trophy_plan,
            plan,
            gyro: controls::gyro_on(setup_stealth),
            resupplies,
        })
    }

    /// What the record calls this hunt's map, area and weapons.
    pub fn books(&self, vfs: &Vfs) -> Books {
        let n = self.hunt.area_no;
        Books {
            map: self.setup.area.clone(),
            area: crate::menu::title(
                vfs,
                &format!("AREA{n}.TXT"),
                c2_core::text::trf(c2_core::text::Key::MainMenuAreaDefault, &[&n]),
            ),
            weapons: self
                .hunt
                .weapons
                .info
                .iter()
                .map(|w| w.name.clone())
                .collect(),
        }
    }

    /// Frees load-time data; call once the GPU copies exist.
    pub fn trim(&mut self) {
        // The animals' `.CAR`s were loaded without (`bodies::species`).
        trim(&mut self.area);
        for c in self.weapon_cars.iter_mut().flatten() {
            c.mesh.texture = Vec::new();
            for s in &mut c.sounds {
                s.pcm = Vec::new();
            }
        }
    }
}

/// `n` of `from`, picked by `seed` (all of them if there are no more).
pub(crate) fn pick(from: &[usize], n: usize, seed: u32) -> Vec<usize> {
    let mut left = from.to_vec();
    let mut x = seed | 1;
    let mut out = Vec::new();
    while out.len() < n && !left.is_empty() {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        out.push(left.swap_remove(x as usize % left.len()));
    }
    out
}
