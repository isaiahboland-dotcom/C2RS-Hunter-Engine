//! Public-build stub for `hnet-proto`.
#![forbid(unsafe_code)]

pub mod clip {
    use crate::types::Time32;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct ClipTriple {
        pub clip: u8,
        pub time: u16,
        pub at: Time32,
    }
}

pub mod figure {
    use crate::types::{Gear, HunterFlags, Life, Stance, Time32, WeaponState};

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum FigureClip {
        Idle,
        Walk,
        Run,
        CrouchIdle,
        CrouchWalk,
        Swim,
        SwimIdle,
        Dive,
        Fall,
        Aim,
        Shoot,
        Reload,
        Draw,
        Holster,
        Call,
        Binoculars,
        Die,
        Dead,
    }

    impl FigureClip {
        pub const ALL: [FigureClip; 18] = [
            Self::Idle,
            Self::Walk,
            Self::Run,
            Self::CrouchIdle,
            Self::CrouchWalk,
            Self::Swim,
            Self::SwimIdle,
            Self::Dive,
            Self::Fall,
            Self::Aim,
            Self::Shoot,
            Self::Reload,
            Self::Draw,
            Self::Holster,
            Self::Call,
            Self::Binoculars,
            Self::Die,
            Self::Dead,
        ];

        pub fn name(self) -> &'static str {
            match self {
                Self::Idle => "idle",
                Self::Walk => "walk",
                Self::Run => "run",
                Self::CrouchIdle => "crouch_idle",
                Self::CrouchWalk => "crouch_walk",
                Self::Swim => "swim",
                Self::SwimIdle => "swim_idle",
                Self::Dive => "dive",
                Self::Fall => "fall",
                Self::Aim => "aim",
                Self::Shoot => "shoot",
                Self::Reload => "reload",
                Self::Draw => "draw",
                Self::Holster => "holster",
                Self::Call => "call",
                Self::Binoculars => "binoculars",
                Self::Die => "die",
                Self::Dead => "dead",
            }
        }

        pub fn holds(self) -> bool {
            matches!(self, Self::Die | Self::Dead)
        }
    }

    pub type FigureLengths = [u16; FigureClip::ALL.len()];

    pub const FIGURE_LENGTHS: FigureLengths = [
        2000, 1000, 700, 2000, 1100, 1200, 1600, 1200, 800, 2000, 300, 1200, 400, 400, 1000, 1000,
        1000, 1000,
    ];

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct FigurePose {
        pub clip: FigureClip,
        pub time: u16,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct FigureInput {
        pub flags: HunterFlags,
        pub life: Life,
        pub stance: Stance,
        pub speed: u32,
        pub weapon_state: WeaponState,
        pub gear: Gear,
        pub last_shot: Option<Time32>,
    }

    pub fn select(_input: &FigureInput, _now_ms: Time32) -> Option<FigureClip> {
        Some(FigureClip::Idle)
    }

    #[derive(Clone, Debug, Default)]
    pub struct FigureTrack;

    impl FigureTrack {
        pub fn states<'a>(
            &mut self,
            _time: Time32,
            _states: impl IntoIterator<Item = (Time32, &'a crate::snapshot::HunterEntry)>,
        ) {
        }

        pub fn shot(&mut self, _fire_time: Time32) {}

        pub fn prune(&mut self, _t: Time32) {}

        pub fn pose(&self, _t: Time32, _lengths: &FigureLengths) -> Option<FigurePose> {
            None
        }
    }
}

pub mod ground {
    pub const GRID_SIZE: usize = 1024;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Rule {
        #[default]
        P,
        M,
    }

    pub trait Ground: Send + Sync {
        fn ground(&self, x: f64, z: f64) -> f32;
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct Flat(pub f32);

    impl Ground for Flat {
        fn ground(&self, _x: f64, _z: f64) -> f32 {
            self.0
        }
    }

    #[derive(Clone, Debug)]
    pub struct Grid {
        _height: Vec<u8>,
        _reverse: Vec<u8>,
    }

    impl Grid {
        pub fn new(height: &[u8], reverse: &[u8]) -> Option<Self> {
            let expected = GRID_SIZE * GRID_SIZE;
            if height.len() != expected || reverse.len() != expected {
                return None;
            }
            Some(Self {
                _height: height.to_vec(),
                _reverse: reverse.to_vec(),
            })
        }

        pub fn hash(&self) -> [u8; 32] {
            [0u8; 32]
        }
    }

    #[derive(Clone, Debug)]
    pub struct Terrain {
        pub grid: Grid,
        pub rule: Rule,
    }

    impl Ground for Terrain {
        fn ground(&self, _x: f64, _z: f64) -> f32 {
            0.0
        }
    }
}

pub mod interp {
    use crate::msg::CreatureFlags;
    use crate::snapshot::AiFlags;
    use crate::types::{Frac8, Gear, Life, Ref, Stance, TimeOfDay, WeaponState};

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct FogOverride {
        pub start: f32,
        pub end: f32,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct CreatureView {
        pub pos: [f32; 3],
        pub heading: f32,
        pub tilt_pitch: f32,
        pub tilt_roll: f32,
        pub clip: u8,
        pub clip_time: u16,
        pub flags: CreatureFlags,
        pub health: Frac8,
        pub ai: AiFlags,
        pub ai_player: u8,
        pub scale: f32,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct HunterView {
        pub pos: [f32; 3],
        pub yaw: f32,
        pub pitch: f32,
        pub stance: Stance,
        pub life: Life,
        pub health: Frac8,
        pub weapon: Ref,
        pub weapon_state: WeaponState,
        pub gear: Gear,
        pub speed: u32,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct WorldView {
        pub time_of_day: TimeOfDay,
        pub wind_toward: f32,
        pub wind_speed: f32,
        pub rain: f32,
        pub snow: f32,
        pub cover: f32,
        pub fog: f32,
        pub lightning: u8,
        pub view_distance: u16,
        pub clouds_speed: u16,
        pub fog_override: Option<FogOverride>,
        pub color_override: Option<[u8; 3]>,
    }
}

pub mod limits {
    pub const SUPPLY_INTERVAL_MS: u32 = 10_000;
}

pub mod msg {
    use crate::types::{
        ContentId, Engine, Frac8, Heading, Life, Pitch, Pos, PosXZ, Ref, Scale, Time32, TimeOfDay,
    };

    pub const BASE_GAME_MOD: u8 = 0xFF;
    pub const NO_KILLER: u8 = 0xFF;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Action {
        #[default]
        SupplyPickedUp,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Ammo {
        #[default]
        Regular,
        Dart,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Call {
        pub player: u8,
        pub hunt: u8,
        pub time: Time32,
        pub call: Ref,
        pub variant: u8,
        pub pos: Pos,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Collect {
        pub hunt: u8,
        pub creature: u16,
        pub from: PosXZ,
        pub at: Pos,
        pub start: Time32,
        pub lift: u16,
        pub duration: u16,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct CreatureFlags(pub u8);

    impl CreatureFlags {
        pub const LIFE_MASK: u8 = 0b0000_0011;
        pub const GROUNDED: u8 = 1 << 2;
        pub const HOLD: u8 = 1 << 3;
        pub const ALERTED: u8 = 1 << 4;
        pub const BLEEDING: u8 = 1 << 5;
        pub const HIDDEN: u8 = 1 << 6;

        pub fn has(self, flag: u8) -> bool {
            (self.0 & flag) != 0
        }

        pub fn with_life(self, life: CreatureLife) -> Self {
            Self((self.0 & !Self::LIFE_MASK) | (life as u8))
        }
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    #[repr(u8)]
    pub enum CreatureLife {
        #[default]
        Alive = 0,
        Asleep = 1,
        Dead = 2,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct CreatureSound {
        pub hunt: u8,
        pub creature: u16,
        pub sound: u8,
        pub time: Time32,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Despawn {
        pub creature: u16,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum DespawnReason {
        #[default]
        LeftMap,
        BodyCleanup,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct DropPoint {
        pub player: u8,
        pub pos: Pos,
        pub heading: Heading,
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct HuntEnd {
        pub hunt: u8,
        pub reason: HuntEndReason,
        pub hunt_time: u32,
        pub results: Vec<HuntResult>,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum HuntEndReason {
        #[default]
        HostEnded,
        TimeLimit,
        NoHunterLeft,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct HuntResult {
        pub player: u8,
        pub score: u32,
        pub trophies: u16,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct HunterAction {
        pub player: u8,
        pub hunt: u8,
        pub action: Action,
        pub param: u16,
        pub time: Time32,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct HunterCorrection {
        pub reason: crate::types::Reason,
        pub correction: u16,
        pub rejected_seq: u32,
        pub pos: Pos,
        pub heading: Heading,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct HunterKilled {
        pub hunt: u8,
        pub victim: u8,
        pub killer: u16,
        pub kill_clip: u8,
        pub at: Pos,
        pub time: Time32,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct HunterLife {
        pub hunt: u8,
        pub player: u8,
        pub state: Life,
        pub cause: LifeCause,
        pub pos: Pos,
        pub heading: Heading,
        pub time: Time32,
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct IdEntry {
        pub kind: IdKind,
        pub mod_index: u8,
        pub id: ContentId,
        pub species: Option<SpeciesClips>,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum IdKind {
        #[default]
        Species,
        Map,
        Weapon,
        Equipment,
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct IdTable {
        pub entries: Vec<IdEntry>,
    }

    impl IdTable {
        pub fn get(&self, r: Ref) -> Option<&IdEntry> {
            self.entries.get(usize::from(r.0))
        }
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Impact {
        pub target: ImpactTarget,
        pub point: Pos,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub enum ImpactTarget {
        #[default]
        Ground,
        Water,
        Object,
        Creature {
            creature: u16,
            zone: Zone,
        },
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Kill {
        pub hunt: u8,
        pub creature: u16,
        pub species: Ref,
        pub killer: u8,
        pub shot: u16,
        pub weapon: Ref,
        pub flags: KillFlags,
        pub scale: Scale,
        pub weight: u32,
        pub score: u32,
        pub distance: u16,
        pub at: Pos,
        pub time: Time32,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct KillFlags(pub u8);

    impl KillFlags {
        pub const ASLEEP: u8 = 1;

        pub fn has(self, flag: u8) -> bool {
            (self.0 & flag) != 0
        }
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum LifeCause {
        #[default]
        None,
        Creature,
        Survived,
        Fell,
        Respawn,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Lightning {
        pub hunt: u8,
        pub time: Time32,
        pub point: PosXZ,
        pub strength: Frac8,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum LoadResult {
        #[default]
        Ok,
        MissingContent,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct LobbyFlags(pub u16);

    impl LobbyFlags {
        pub const RESPAWN: u16 = 1 << 0;
        pub const SUPPLIES: u16 = 1 << 1;

        pub fn has(self, flag: u16) -> bool {
            (self.0 & flag) != 0
        }
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct LobbySettings {
        pub map: Ref,
        pub species: Vec<Ref>,
        pub weapons: Vec<Ref>,
        pub equipment: Vec<Ref>,
        pub max_weapons: u8,
        pub max_equipment: u8,
        pub time_of_day: TimeOfDay,
        pub flags: LobbyFlags,
        pub respawn_delay: u8,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum Message {
        Call(Call),
        SupplyDrop(SupplyDrop),
        HunterAction(HunterAction),
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct OwnMod {
        pub id: ContentId,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct PlayerFlags(pub u8);

    impl PlayerFlags {
        pub const READY: u8 = 1 << 0;

        pub fn has(self, flag: u8) -> bool {
            (self.0 & flag) != 0
        }
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct PlayerInfo {
        pub player: u8,
        pub name: String,
        pub engine: Engine,
        pub flags: PlayerFlags,
        pub preparing: u8,
        pub life: Life,
        pub weapons: Vec<Ref>,
        pub equipment: Vec<Ref>,
        pub hunt_score: u32,
        pub hunt_trophies: u16,
        pub session_score: u32,
        pub ping: u16,
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct Shot {
        pub hunt: u8,
        pub shot: u16,
        pub fire_time: Time32,
        pub view_time: Time32,
        pub weapon: Ref,
        pub ammo: Ammo,
        pub origin: Pos,
        pub yaw: Heading,
        pub pitch: Pitch,
        pub impacts: Vec<Impact>,
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct ShotSeen {
        pub hunt: u8,
        pub shooter: u8,
        pub shot: u16,
        pub fire_time: Time32,
        pub weapon: Ref,
        pub ammo: Ammo,
        pub origin: Pos,
        pub yaw: Heading,
        pub pitch: Pitch,
        pub impacts: Vec<Impact>,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum SoundMode {
        #[default]
        Derived,
        Explicit,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Spawn {
        pub creature: u16,
        pub species: Ref,
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct SpeciesClips {
        pub clips: Vec<u16>,
        pub sounds: SoundMode,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct SupplyDrop {
        pub hunt: u8,
        pub player: u8,
        pub at: Pos,
        pub time: Time32,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Zone {
        #[default]
        Body,
        Mortal,
    }
}

pub mod rules {
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct DhSpecies {
        pub id: &'static str,
        pub base_score: f32,
        pub weight_base: f32,
        pub length_base: f32,
        pub scale0: f32,
        pub scale_a: f32,
        pub hunted: bool,
    }

    pub fn base_species(_game_id: &str, _id: &str) -> Option<&'static DhSpecies> {
        None
    }
}

pub mod snapshot {
    use crate::clip::ClipTriple;
    use crate::interp::FogOverride;
    use crate::msg::CreatureFlags;
    use crate::types::{
        Frac8, Gear, Heading, HunterFlags, Life, Pitch, Pos, Ref, Scale, Speed8, Stance, Tilt,
        TimeOfDay, WeaponState,
    };

    pub const NO_AI_PLAYER: u8 = 0xFF;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct AiFlags(pub u8);

    impl AiFlags {
        pub const FLEEING: u8 = 1;
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct CreatureEntry {
        pub flags: CreatureFlags,
        pub pos: Pos,
        pub heading: Heading,
        pub tilt_pitch: Tilt,
        pub tilt_roll: Tilt,
        pub clip: ClipTriple,
        pub health: Frac8,
        pub ai: AiFlags,
        pub ai_player: u8,
        pub scale: Scale,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct HunterEntry {
        pub pos: Pos,
        pub yaw: Heading,
        pub pitch: Pitch,
        pub stance: Stance,
        pub flags: HunterFlags,
        pub speed: Speed8,
        pub weapon: Ref,
        pub weapon_state: WeaponState,
        pub gear: Gear,
        pub health: Frac8,
        pub life: Life,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct FogVolume {
        pub index: u8,
        pub altitude: i32,
        pub poisonous: bool,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Water {
        pub index: u8,
        pub rgb: [u8; 3],
        pub opacity: Frac8,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct WeatherTarget;

    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct WorldState {
        pub time_of_day: TimeOfDay,
        pub wind_toward: Heading,
        pub wind_speed: u8,
        pub rain: Frac8,
        pub snow: Frac8,
        pub cover: Frac8,
        pub fog: Frac8,
        pub lightning: u8,
        pub fog_override: Option<FogOverride>,
        pub color_override: Option<[u8; 3]>,
        pub view_distance: u16,
        pub clouds_speed: u16,
        pub fog_volumes: Vec<FogVolume>,
        pub waters: Vec<Water>,
        pub preset: u8,
        pub fade_left: u16,
        pub target: WeatherTarget,
    }
}

pub mod types {
    use core::fmt;

    pub type Time32 = u32;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Engine {
        #[default]
        Classic,
        Hd,
        Test,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Reason {
        #[default]
        Other,
        Kicked,
        Banned,
        IdTable,
        ModsListInvalid,
        BaseGameMismatch,
        ModsMismatch,
        SessionEnded,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct Ref(pub u16);

    impl Ref {
        pub const NONE: Self = Self(u16::MAX);

        pub fn is_none(self) -> bool {
            self.0 == Self::NONE.0
        }
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ContentId(String);

    impl ContentId {
        pub fn new(s: &str) -> Option<Self> {
            (!s.is_empty()).then(|| Self(s.to_owned()))
        }

        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl fmt::Display for ContentId {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct Hash33(pub [u8; 33]);

    impl Default for Hash33 {
        fn default() -> Self {
            Self([0u8; 33])
        }
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct Frac8(pub u8);

    impl Frac8 {
        pub fn from_f32(v: f32) -> Self {
            Self((v.clamp(0.0, 1.0) * 255.0).round() as u8)
        }
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct Pos {
        pub x: i32,
        pub y: i32,
        pub z: i32,
    }

    impl Pos {
        pub fn from_units(x: f64, y: f64, z: f64) -> Self {
            Self {
                x: (x * 16.0).round() as i32,
                y: (y * 16.0).round() as i32,
                z: (z * 16.0).round() as i32,
            }
        }

        pub fn to_units(self) -> [f32; 3] {
            [self.x as f32 / 16.0, self.y as f32 / 16.0, self.z as f32 / 16.0]
        }
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct PosXZ {
        pub x: i32,
        pub z: i32,
    }

    impl PosXZ {
        pub fn from_units(x: f64, z: f64) -> Self {
            Self {
                x: (x * 16.0).round() as i32,
                z: (z * 16.0).round() as i32,
            }
        }
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct Heading(pub u16);

    impl Heading {
        pub fn from_degrees(deg: f64) -> Self {
            let norm = deg.rem_euclid(360.0);
            Self(((norm / 360.0) * 65536.0).round() as u16)
        }

        pub fn to_degrees(self) -> f32 {
            (f32::from(self.0) / 65536.0) * 360.0
        }
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct Pitch(pub i16);

    impl Pitch {
        pub fn from_degrees(deg: f64) -> Self {
            Self((deg.clamp(-90.0, 90.0) / 90.0 * 32767.0).round() as i16)
        }

        pub fn to_degrees(self) -> f32 {
            (f32::from(self.0) / 32767.0) * 90.0
        }
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct Tilt(pub i16);

    impl Tilt {
        pub fn from_radians(r: f64) -> Self {
            Self((r.to_degrees().clamp(-180.0, 180.0) * 100.0).round() as i16)
        }

        pub fn to_degrees(self) -> f32 {
            f32::from(self.0) / 100.0
        }
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct Scale(pub u16);

    impl Scale {
        pub const ONE: Self = Self(256);

        pub fn from_f32(v: f32) -> Self {
            Self((v.max(0.0) * 256.0).round() as u16)
        }
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct Speed8(pub u8);

    impl Speed8 {
        pub fn from_units_per_second(v: f32) -> Self {
            Self((v.max(0.0) / 4.0).clamp(0.0, 255.0).round() as u8)
        }

        pub fn units_per_second(self) -> u32 {
            u32::from(self.0) * 4
        }
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum TimeOfDay {
        Dawn,
        #[default]
        Day,
        Night,
    }

    impl TimeOfDay {
        pub fn as_u8(self) -> u8 {
            self as u8
        }
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    #[repr(u8)]
    pub enum Life {
        #[default]
        None = 0,
        Loading = 1,
        Arriving = 2,
        Alive = 3,
        Evacuating = 4,
        Evacuated = 5,
        Dead = 6,
        Spectating = 7,
    }

    impl From<Life> for u8 {
        fn from(value: Life) -> Self {
            value as u8
        }
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Stance {
        #[default]
        Stand,
        Crouch,
        Airborne,
        Swim,
        Underwater,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum WeaponState {
        #[default]
        None,
        Drawing,
        Ready,
        Aiming,
        Reloading,
        Holstering,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct Gear(pub u8);

    impl Gear {
        pub const BINOCULARS: u8 = 1 << 0;
        pub const MAP: u8 = 1 << 1;
        pub const CAMOUFLAGE: u8 = 1 << 2;
        pub const COVER_SCENT: u8 = 1 << 3;
        pub const DARTS: u8 = 1 << 4;
        pub const CALLING: u8 = 1 << 5;
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct HunterFlags(pub u8);

    impl HunterFlags {
        pub const RUNNING: u8 = 1 << 0;
        pub const AWAY: u8 = 1 << 1;
    }
}
