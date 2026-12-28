//! Public-build stub for `hnet`.
#![forbid(unsafe_code)]

const UNAVAILABLE: &str = "multiplayer unavailable in public source build";

pub mod clock {
    pub trait Clock: Send + Sync {
        fn now_us(&self) -> u64;
    }

    impl<T: Clock + ?Sized> Clock for Box<T> {
        fn now_us(&self) -> u64 {
            (**self).now_us()
        }
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub struct RealClock;

    impl RealClock {
        pub fn new() -> Self {
            Self
        }
    }

    impl Clock for RealClock {
        fn now_us(&self) -> u64 {
            0
        }
    }
}

pub mod socket {
    use std::io;
    use std::net::{SocketAddr, UdpSocket};

    pub trait DatagramSocket: Send {
        fn send_to(&self, data: &[u8], to: SocketAddr) -> io::Result<usize>;
        fn recv_from(&self, buf: &mut [u8]) -> io::Result<(usize, SocketAddr)>;
        fn local_addr(&self) -> io::Result<SocketAddr>;
    }

    impl<T: DatagramSocket + ?Sized> DatagramSocket for Box<T> {
        fn send_to(&self, data: &[u8], to: SocketAddr) -> io::Result<usize> {
            (**self).send_to(data, to)
        }

        fn recv_from(&self, buf: &mut [u8]) -> io::Result<(usize, SocketAddr)> {
            (**self).recv_from(buf)
        }

        fn local_addr(&self) -> io::Result<SocketAddr> {
            (**self).local_addr()
        }
    }

    impl DatagramSocket for UdpSocket {
        fn send_to(&self, data: &[u8], to: SocketAddr) -> io::Result<usize> {
            UdpSocket::send_to(self, data, to)
        }

        fn recv_from(&self, buf: &mut [u8]) -> io::Result<(usize, SocketAddr)> {
            UdpSocket::recv_from(self, buf)
        }

        fn local_addr(&self) -> io::Result<SocketAddr> {
            UdpSocket::local_addr(self)
        }
    }
}

pub mod authority {
    use core::fmt;

    use hnet_proto::msg::Kill;
    use hnet_proto::rules::DhSpecies;
    use hnet_proto::types::{Pos, Ref, Scale, Time32};

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct AcceptedShot {
        pub seen: hnet_proto::msg::ShotSeen,
        pub hits: Vec<CreatureHit>,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct CreatureHit {
        pub creature: u16,
        pub effect: HitEffect,
        pub dart: bool,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub enum HitEffect {
        #[default]
        EffectsOnly,
        Wound,
        Lethal,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct KillCheck;

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct KillError;

    impl fmt::Display for KillError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(crate::UNAVAILABLE)
        }
    }

    impl std::error::Error for KillError {}

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct KillerShot {
        pub player: u8,
        pub shot: u16,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct KillReport {
        pub creature: u16,
        pub species: Ref,
        pub scale: Scale,
        pub at: Pos,
        pub time: Time32,
        pub killer: Option<KillerShot>,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct BankedTrophy {
        pub kill: Kill,
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct Settled {
        pub banked: Vec<BankedTrophy>,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct SpeciesRules {
        pub bounds: Option<()>,
        pub model: Option<()>,
        pub score: Option<DhSpecies>,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct WeaponRules {
        pub spread_deg: f32,
    }

    impl WeaponRules {
        pub fn new(_damage: u16, _pellets: u8) -> Self {
            Self { spread_deg: 0.0 }
        }
    }
}

pub mod record {
    use core::fmt;

    use hnet_proto::figure::FigureLengths;
    use hnet_proto::msg::IdTable;
    use hnet_proto::types::{Pos, Ref, Time32};

    use crate::session::{ClientEvent, ClientSession};

    pub const LATE_SOUND_MS: u32 = 1_000;
    pub const THUNDER_UNITS_PER_SECOND: f64 = 1_000.0;

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct RecordError(String);

    impl fmt::Display for RecordError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    impl std::error::Error for RecordError {}

    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct ShownCreature {
        pub id: u16,
        pub species: String,
        pub pos: [f32; 3],
        pub heading: f32,
        pub tilt: [f32; 2],
        pub clip: u8,
        pub clip_time: u16,
        pub life: u8,
        pub health: u8,
    }

    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct ShownHunter {
        pub player: u8,
        pub pos: [f32; 3],
        pub yaw: f32,
        pub clip: String,
        pub clip_time: u16,
        pub weapon: Option<String>,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct ShownWorld {
        pub time_of_day: u8,
        pub wind_toward: f32,
        pub wind_speed: f32,
        pub rain: f32,
        pub snow: f32,
        pub cover: f32,
        pub fog: f32,
        pub lightning: u8,
        pub view_distance: u16,
        pub clouds_speed: u16,
        pub fog_override: Option<[f32; 2]>,
        pub color_override: Option<[u8; 3]>,
    }

    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct Sound {
        pub time: Time32,
        pub kind: String,
        pub source: String,
        pub sound: String,
        pub pos: [f32; 3],
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct TrophyEntry {
        pub creature: u16,
        pub species: String,
        pub killer: u8,
        pub shot: u16,
        pub weapon: Option<String>,
        pub score: u32,
        pub weight: u32,
        pub time: Time32,
    }

    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct Frame {
        pub t: Time32,
        pub creatures: Vec<ShownCreature>,
        pub hunters: Vec<ShownHunter>,
        pub world: Option<ShownWorld>,
    }

    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct Dump {
        pub recording: String,
        pub figure: Option<FigureLengths>,
        pub frames: Vec<Frame>,
        pub sounds: Vec<Sound>,
        pub trophies: Vec<TrophyEntry>,
    }

    impl Dump {
        pub fn to_json(&self) -> String {
            "{}".to_owned()
        }
    }

    #[derive(Clone, Debug, Default)]
    pub struct DumpFile;

    impl DumpFile {
        pub fn parse(_text: &str) -> Result<Self, RecordError> {
            Err(RecordError(crate::UNAVAILABLE.to_owned()))
        }
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub struct Tolerances;

    #[derive(Clone, Debug, Default)]
    pub struct CompareReport;

    impl CompareReport {
        pub fn passed(&self) -> bool {
            false
        }

        pub fn display(&self, _limit: usize) -> String {
            crate::UNAVAILABLE.to_owned()
        }
    }

    pub fn compare(_expected: &DumpFile, _actual: &DumpFile, _tol: Tolerances) -> CompareReport {
        CompareReport
    }

    pub fn ref_name(ids: Option<&IdTable>, r: Ref) -> String {
        ids.and_then(|t| t.get(r))
            .map(|e| e.id.as_str().to_owned())
            .unwrap_or_default()
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub struct ReplayConfig;

    #[derive(Clone, Debug, Default)]
    pub struct ReplayStep {
        pub dump: Vec<Time32>,
    }

    #[derive(Clone, Debug)]
    pub struct OwnHunter {
        pub pos: Pos,
    }

    pub struct Replay {
        session: ClientSession,
    }

    impl Replay {
        pub fn open(_bytes: &[u8], _cfg: ReplayConfig) -> Result<Self, RecordError> {
            Err(RecordError(crate::UNAVAILABLE.to_owned()))
        }

        pub fn step(&mut self) -> Option<ReplayStep> {
            None
        }

        pub fn poll_event(&mut self) -> Option<ClientEvent> {
            None
        }

        pub fn own_hunter(&self) -> Option<OwnHunter> {
            None
        }

        pub fn session(&self) -> &ClientSession {
            &self.session
        }
    }
}

pub mod sync {
    use hnet_proto::ground::Ground;
    use hnet_proto::interp::CreatureView;
    use hnet_proto::types::{Ref, Time32};

    pub mod world {
        use hnet_proto::snapshot::HunterEntry;
        use hnet_proto::types::Time32;

        #[derive(Clone, Copy, Debug, Default)]
        pub struct StoredHunter {
            pub sample_time: Time32,
            pub state: HunterEntry,
        }
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub struct CreatureSample {
        pub id: u16,
        pub species: Ref,
        pub view: CreatureView,
        pub time: Time32,
        pub newest: Time32,
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub struct DelayStats;

    impl DelayStats {
        pub fn delay_ms(&self) -> f64 {
            0.0
        }

        pub fn jitter_ms(&self) -> f64 {
            0.0
        }

        pub fn loss(&self) -> f64 {
            0.0
        }
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub struct DecoderStats;

    impl DecoderStats {
        pub fn interval_ms(&self) -> f64 {
            0.0
        }

        pub fn tracked_creatures(&self) -> usize {
            0
        }

        pub fn creature_at(
            &self,
            _id: u16,
            _t: Time32,
            _ground: &dyn Ground,
        ) -> Option<CreatureSample> {
            None
        }
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub struct ClientSync {
        delay: DelayStats,
        decoder: DecoderStats,
    }

    impl ClientSync {
        pub fn delay(&self) -> &DelayStats {
            &self.delay
        }

        pub fn decoder(&self) -> &DecoderStats {
            &self.decoder
        }
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub struct EncoderStats {
        pub without_baseline: u64,
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub struct ClientEncoder {
        stats: EncoderStats,
    }

    impl ClientEncoder {
        pub fn budget(&self) -> usize {
            0
        }

        pub fn stats(&self) -> &EncoderStats {
            &self.stats
        }
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub struct UploadCap;

    impl UploadCap {
        pub fn cap(&self) -> u32 {
            0
        }
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub struct HostSync {
        cap: UploadCap,
    }

    impl HostSync {
        pub fn client(&self, _player: u8) -> Option<&ClientEncoder> {
            None
        }

        pub fn snapshot_rate(&self) -> u32 {
            0
        }

        pub fn upload_per_second(&self, _now: Time32) -> usize {
            0
        }

        pub fn upload_cap(&self) -> &UploadCap {
            &self.cap
        }
    }
}

pub mod transport {
    use std::io;
    use std::net::{IpAddr, SocketAddr};

    use crate::clock::Clock;
    use crate::socket::DatagramSocket;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Entropy {
        System,
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct LanInfo {
        pub session_name: String,
        pub map_id: String,
        pub players: u8,
        pub max_players: u8,
        pub game_id: String,
    }

    #[derive(Clone, Debug)]
    pub struct LanEntry {
        pub addr: SocketAddr,
        pub protocol: u16,
        pub info: Option<LanInfo>,
    }

    #[derive(Clone, Debug, Default)]
    pub struct Discovery {
        entries: Vec<LanEntry>,
    }

    impl Discovery {
        pub fn new(_entropy: Entropy) -> io::Result<Self> {
            Err(io::Error::new(io::ErrorKind::Unsupported, crate::UNAVAILABLE))
        }

        pub fn set_targets(&mut self, _targets: Vec<IpAddr>) {}

        pub fn refresh(&mut self, _now_us: u64) {}

        pub fn entries(&self) -> &[LanEntry] {
            &self.entries
        }
    }

    pub struct Driver<M, S, C> {
        machine: M,
        _socket: S,
        clock: C,
    }

    impl<M, S: DatagramSocket, C: Clock> Driver<M, S, C> {
        pub fn new(machine: M, socket: S, clock: C) -> Self {
            Self {
                machine,
                _socket: socket,
                clock,
            }
        }

        pub fn now_us(&self) -> u64 {
            self.clock.now_us()
        }

        pub fn machine(&self) -> &M {
            &self.machine
        }

        pub fn machine_mut(&mut self) -> &mut M {
            &mut self.machine
        }

        pub fn update(&mut self) -> io::Result<()> {
            Err(io::Error::new(io::ErrorKind::Unsupported, crate::UNAVAILABLE))
        }

        pub fn flush(&mut self) {}
    }
}

pub mod session {
    use core::fmt;
    use std::collections::BTreeMap;
    use std::io;
    use std::net::SocketAddr;

    use hnet_mods::decision::{JoinDecision, JoinReport, Joiner, ListAccess};
    use hnet_mods::{ModSettings, SessionModEntry};
    use hnet_proto::figure::{FigureLengths, FigurePose};
    use hnet_proto::ground::Ground;
    use hnet_proto::interp::{HunterView, WorldView};
    use hnet_proto::msg::{
        Action, Call, Collect, CreatureSound, Despawn, DespawnReason, DropPoint, HuntEnd,
        HuntEndReason, HuntResult, HunterAction, HunterCorrection, HunterKilled, HunterLife,
        IdTable, Kill, LifeCause, Lightning, LoadResult, LobbySettings, Message, OwnMod,
        PlayerInfo, Shot, ShotSeen, Spawn, SupplyDrop,
    };
    use hnet_proto::snapshot::{CreatureEntry, HunterEntry, WorldState};
    use hnet_proto::types::{Engine, Hash33, Life, Pos, Reason, Ref, Time32};

    use crate::authority::{KillCheck, KillReport, Settled, SpeciesRules, WeaponRules};
    use crate::clock::Clock;
    use crate::socket::DatagramSocket;
    use crate::sync::world::StoredHunter;
    use crate::sync::{ClientSync, CreatureSample, HostSync};

    pub mod data {
        use hnet_mods::codes::Edition;
        use hnet_mods::SetHash;
        use hnet_proto::types::{Engine, Hash33};

        pub fn edition(engine: Engine) -> Edition {
            match engine {
                Engine::Hd => Edition::Hd,
                Engine::Classic | Engine::Test => Edition::Classic,
            }
        }

        pub fn set_hash(_h: &Hash33) -> Option<SetHash> {
            None
        }
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct SessionError(String);

    impl fmt::Display for SessionError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    impl std::error::Error for SessionError {}

    fn unavailable() -> SessionError {
        SessionError(crate::UNAVAILABLE.to_owned())
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub struct ConnStats {
        pub rtt_us: u64,
        pub rttvar_us: u64,
        pub loss: f32,
        pub bytes_sent: u64,
        pub bytes_received: u64,
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub struct Endpoint;

    impl Endpoint {
        pub fn has_problem(&self) -> bool {
            false
        }
    }

    #[derive(Clone, Debug, Default)]
    pub struct EquipmentRefs;

    #[derive(Clone, Debug, Default)]
    pub struct SessionData {
        pub game_id: String,
        pub base_hash: [u8; 32],
        pub engine: Engine,
        pub engine_version: String,
        pub mod_settings: ModSettings,
        pub mods: Vec<SessionModEntry>,
    }

    impl SessionData {
        /// A session of `game_id` without mods.
        pub fn new(
            game_id: &str,
            base_hash: [u8; 32],
            engine: Engine,
            engine_version: &str,
        ) -> Self {
            Self {
                game_id: game_id.to_owned(),
                base_hash,
                engine,
                engine_version: engine_version.to_owned(),
                ..Self::default()
            }
        }
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub enum HostPhase {
        #[default]
        Lobby,
        Loading,
        Hunting,
        Closed,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub enum ClientPhase {
        #[default]
        Connecting,
        Lobby,
        Loading,
        Hunting,
        Reconnecting,
    }

    #[derive(Clone, Debug)]
    pub struct HostConfig {
        pub session_name: String,
        pub host_name: String,
        pub data: SessionData,
        pub ids: IdTable,
        pub max_players: u8,
        pub password: Option<String>,
        pub lan_visible: bool,
        pub lan_only: bool,
        pub host_observer: bool,
        pub observers: bool,
        pub lobby: Option<LobbySettings>,
        pub species: BTreeMap<Ref, SpeciesRules>,
        pub weapons: BTreeMap<Ref, WeaponRules>,
        pub equipment: EquipmentRefs,
        pub stand_ins: Vec<String>,
    }

    impl HostConfig {
        pub fn new(session_name: &str, host_name: &str, data: SessionData, ids: IdTable) -> Self {
            Self {
                session_name: session_name.to_owned(),
                host_name: host_name.to_owned(),
                data,
                ids,
                max_players: 8,
                password: None,
                lan_visible: true,
                lan_only: false,
                host_observer: false,
                observers: true,
                lobby: None,
                species: BTreeMap::new(),
                weapons: BTreeMap::new(),
                equipment: EquipmentRefs,
                stand_ins: Vec::new(),
            }
        }
    }

    #[derive(Clone, Debug)]
    pub struct ClientConfig {
        pub name: String,
        pub engine: Engine,
        pub engine_version: String,
        pub game_id: String,
        pub base_hash: [u8; 32],
        pub view_distance: u16,
        pub script_api: u16,
        pub lua: bool,
        pub features: Vec<String>,
    }

    impl ClientConfig {
        pub fn new(
            name: &str,
            engine: Engine,
            engine_version: &str,
            game_id: &str,
            base_hash: [u8; 32],
        ) -> Self {
            Self {
                name: name.to_owned(),
                engine,
                engine_version: engine_version.to_owned(),
                game_id: game_id.to_owned(),
                base_hash,
                view_distance: 512,
                script_api: 0,
                lua: false,
                features: Vec::new(),
            }
        }
    }

    #[derive(Clone, Debug, Default)]
    pub struct JoinRequest {
        pub password: Option<String>,
        pub observer: bool,
    }

    #[derive(Clone, Debug, Default)]
    pub struct SessionInfo {
        pub set_hash: Hash33,
    }

    #[derive(Clone, Debug, Default)]
    pub struct HuntStartInfo {
        pub settings: LobbySettings,
        pub drops: Vec<DropPoint>,
    }

    #[non_exhaustive]
    #[derive(Clone, Debug)]
    pub enum ClientEvent {
        SessionInfo(SessionInfo),
        Welcome { player: u8 },
        Enter,
        Joined,
        Reconnected,
        HuntStart { missing: Vec<Ref>, resumed: bool },
        PlayerJoined { info: PlayerInfo },
        PlayerLeft { player: u8 },
        HuntEnd(HuntEnd),
        Spawn(Spawn),
        Despawn(Despawn),
        ShotSeen(ShotSeen),
        Kill { kill: Kill, check: KillCheck },
        Trophies(Settled),
        HunterKilled(HunterKilled),
        HunterLife(HunterLife),
        HunterAction(HunterAction),
        Call(Call),
        Collect(Collect),
        SupplyDrop(SupplyDrop),
        Correction(HunterCorrection),
        CreatureSound(CreatureSound),
        Lightning(Lightning),
        Chat { player: u8, time: Time32, text: String },
        ConnectionProblem { on: bool },
        Ended { reason: Reason, text: String },
    }

    #[non_exhaustive]
    #[derive(Clone, Debug)]
    pub enum HostEvent {
        PlayerJoined {
            player: u8,
            reconnected: bool,
        },
        PlayerLeft {
            player: u8,
            reason: Reason,
        },
        Shot {
            player: u8,
            seen: ShotSeen,
            hits: Vec<crate::authority::CreatureHit>,
        },
        Kill {
            kill: Kill,
            check: KillCheck,
        },
        Trophies(Settled),
        HuntRunning {
            hunt: u8,
        },
        HuntEnded {
            hunt: u8,
            reason: HuntEndReason,
            hunt_time: u32,
            results: Vec<HuntResult>,
        },
        HunterLife {
            player: u8,
            life: Life,
            cause: LifeCause,
        },
        Action(HunterAction),
        Call(Call),
        SupplyDrop(SupplyDrop),
        Chat {
            player: u8,
            time: Time32,
            text: String,
        },
    }

    #[derive(Clone, Debug, Default)]
    pub struct ClientSession {
        endpoint: Endpoint,
        roster: BTreeMap<u8, PlayerInfo>,
    }

    impl ClientSession {
        pub fn stats(&self) -> Option<ConnStats> {
            None
        }

        pub fn sync(&self) -> Option<&ClientSync> {
            None
        }

        pub fn endpoint(&self) -> &Endpoint {
            &self.endpoint
        }

        pub fn host_overloaded(&self) -> bool {
            false
        }

        pub fn phase(&self) -> ClientPhase {
            ClientPhase::Connecting
        }

        pub fn player(&self) -> Option<u8> {
            None
        }

        pub fn ids(&self) -> Option<&IdTable> {
            None
        }

        pub fn lobby(&self) -> Option<&LobbySettings> {
            None
        }

        pub fn hunt(&self) -> Option<&HuntStartInfo> {
            None
        }

        pub fn roster(&self) -> &BTreeMap<u8, PlayerInfo> {
            &self.roster
        }

        pub fn life(&self) -> Life {
            Life::None
        }

        pub fn render_time(&self) -> Option<Time32> {
            None
        }

        pub fn creatures_at(&self, _t: Time32, _ground: &dyn Ground) -> Vec<CreatureSample> {
            Vec::new()
        }

        pub fn hunters_at(&self, _t: Time32) -> Vec<(u8, HunterView)> {
            Vec::new()
        }

        pub fn figure_at(
            &self,
            _player: u8,
            _t: Time32,
            _lengths: &FigureLengths,
        ) -> Option<FigurePose> {
            None
        }

        pub fn world_at(&self, _t: Time32) -> Option<WorldView> {
            None
        }
    }

    #[derive(Clone, Debug, Default)]
    pub struct HostWorld;

    impl HostWorld {
        pub fn hunters(&self) -> Vec<(u8, &StoredHunter)> {
            Vec::new()
        }
    }

    #[derive(Clone, Debug, Default)]
    pub struct HostSession {
        lobby: LobbySettings,
        ids: IdTable,
    }

    impl HostSession {
        pub fn sync(&self) -> Option<&HostSync> {
            None
        }

        pub fn session_time(&self) -> Time32 {
            0
        }

        pub fn roster(&self) -> Vec<PlayerInfo> {
            Vec::new()
        }

        pub fn player(&self, _player: u8) -> Option<PlayerInfo> {
            None
        }

        pub fn player_stats(&self, _player: u8) -> Option<ConnStats> {
            None
        }

        pub fn overloaded(&self) -> bool {
            false
        }

        pub fn phase(&self) -> HostPhase {
            HostPhase::Lobby
        }

        pub fn lobby(&self) -> &LobbySettings {
            &self.lobby
        }

        pub fn set_lobby(&mut self, _settings: LobbySettings) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn ids(&self) -> &IdTable {
            &self.ids
        }

        pub fn set_hash(&self) -> Hash33 {
            Hash33::default()
        }

        pub fn player_mods(&self, _player: u8) -> &[OwnMod] {
            &[]
        }

        pub fn set_ground(&mut self, _ground: Box<dyn Ground>) {}

        pub fn set_loadout(&mut self, _weapons: &[Ref], _equipment: &[Ref]) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn start_hunt(&mut self, _drops: &[DropPoint], _required: &[Ref]) -> Result<u8, SessionError> {
            Err(unavailable())
        }

        pub fn hunt(&self) -> Option<u8> {
            None
        }

        pub fn hunt_loaded(&mut self) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn end_hunt(&mut self) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn kill(&mut self, _report: KillReport) -> Result<Kill, SessionError> {
            Err(unavailable())
        }

        pub fn collect(&mut self, _collect: Collect) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn set_local_life(&mut self, _life: Life, _cause: LifeCause) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn set_local_hunter(&mut self, _entry: HunterEntry) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn hunter_killed(&mut self, _ev: HunterKilled) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn local_event(&mut self, _msg: Message) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn shot(&mut self, _shot: Shot) -> Result<crate::authority::AcceptedShot, SessionError> {
            Err(unavailable())
        }

        pub fn set_world(&mut self, _world: WorldState) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn spawn(
            &mut self,
            _id: u16,
            _species: Ref,
            _extra: u8,
            _entry: CreatureEntry,
        ) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn update_creature(
            &mut self,
            _id: u16,
            _entry: CreatureEntry,
        ) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn despawn(&mut self, _id: u16, _reason: DespawnReason) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn world(&self) -> Option<&HostWorld> {
            None
        }

        pub fn kick(&mut self, _player: u8, _ban: bool) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn is_muted(&self, _player: u8) -> bool {
            false
        }

        pub fn lightning(&mut self, _l: Lightning) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn creature_sound(&mut self, _s: CreatureSound) -> Result<(), SessionError> {
            Err(unavailable())
        }
    }

    pub struct Client<S: DatagramSocket, C: Clock> {
        session: ClientSession,
        _socket: S,
        clock: C,
    }

    impl<S: DatagramSocket, C: Clock> core::ops::Deref for Client<S, C> {
        type Target = ClientSession;

        fn deref(&self) -> &Self::Target {
            &self.session
        }
    }

    impl<S: DatagramSocket, C: Clock> core::ops::DerefMut for Client<S, C> {
        fn deref_mut(&mut self) -> &mut Self::Target {
            &mut self.session
        }
    }

    impl<S: DatagramSocket, C: Clock> Client<S, C> {
        pub fn connect(
            _host: SocketAddr,
            _config: ClientConfig,
            _socket: S,
            _clock: C,
        ) -> io::Result<Self> {
            Err(io::Error::new(io::ErrorKind::Unsupported, crate::UNAVAILABLE))
        }

        pub fn update(&mut self) -> io::Result<()> {
            Err(io::Error::new(io::ErrorKind::Unsupported, crate::UNAVAILABLE))
        }

        pub fn flush(&mut self) {}

        pub fn poll_event(&mut self) -> Option<ClientEvent> {
            None
        }

        pub fn now_us(&self) -> u64 {
            self.clock.now_us()
        }

        pub fn host_now_us(&self) -> Option<u64> {
            None
        }

        pub fn stats(&self) -> Option<ConnStats> {
            self.session.stats()
        }

        pub fn sync(&self) -> Option<&ClientSync> {
            self.session.sync()
        }

        pub fn endpoint(&self) -> &Endpoint {
            self.session.endpoint()
        }

        pub fn host_overloaded(&self) -> bool {
            self.session.host_overloaded()
        }

        pub fn phase(&self) -> ClientPhase {
            self.session.phase()
        }

        pub fn player(&self) -> Option<u8> {
            self.session.player()
        }

        pub fn ids(&self) -> Option<&IdTable> {
            self.session.ids()
        }

        pub fn lobby(&self) -> Option<&LobbySettings> {
            self.session.lobby()
        }

        pub fn hunt(&self) -> Option<&HuntStartInfo> {
            self.session.hunt()
        }

        pub fn roster(&self) -> &BTreeMap<u8, PlayerInfo> {
            self.session.roster()
        }

        pub fn life(&self) -> Life {
            self.session.life()
        }

        pub fn render_time(&self) -> Option<Time32> {
            self.session.render_time()
        }

        pub fn creatures_at(&self, t: Time32, ground: &dyn Ground) -> Vec<CreatureSample> {
            self.session.creatures_at(t, ground)
        }

        pub fn hunters_at(&self, t: Time32) -> Vec<(u8, HunterView)> {
            self.session.hunters_at(t)
        }

        pub fn figure_at(
            &self,
            player: u8,
            t: Time32,
            lengths: &FigureLengths,
        ) -> Option<FigurePose> {
            self.session.figure_at(player, t, lengths)
        }

        pub fn world_at(&self, t: Time32) -> Option<WorldView> {
            self.session.world_at(t)
        }

        pub fn decide(&mut self, _joiner: &Joiner, _list: ListAccess<'_>) -> Option<JoinDecision> {
            None
        }

        pub fn join(&mut self, _req: JoinRequest) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn leave(&mut self, _reason: Reason, _text: &str) {}

        pub fn join_report(&mut self, _report: &JoinReport) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn confirm_ids(&mut self, _unknown: &[Ref]) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn hunt_loaded(&mut self, _result: LoadResult, _missing: &[Ref]) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn set_ready(&mut self, _ready: bool) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn set_loadout(&mut self, _weapons: &[Ref], _equipment: &[Ref]) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn set_local_hunter(&mut self, _entry: HunterEntry) {}

        pub fn send_shot(&mut self, _shot: Shot) -> Result<u16, SessionError> {
            Err(unavailable())
        }

        pub fn set_life(&mut self, _life: Life, _cause: LifeCause, _pos: Pos) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn send_action(&mut self, _action: Action, _param: u16) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn send_call(&mut self, _call: Ref, _variant: u8, _pos: Pos) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn send_supply_drop(&mut self, _pos: Pos) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn chat(&mut self, _line: &str) -> Result<(), SessionError> {
            Err(unavailable())
        }
    }

    pub struct Host<S: DatagramSocket, C: Clock> {
        session: HostSession,
        socket: S,
        _clock: C,
    }

    impl<S: DatagramSocket, C: Clock> Host<S, C> {
        pub fn open(_config: HostConfig, _socket: S, _clock: C) -> io::Result<Self> {
            Err(io::Error::new(io::ErrorKind::Unsupported, crate::UNAVAILABLE))
        }

        pub fn update(&mut self) -> io::Result<()> {
            Err(io::Error::new(io::ErrorKind::Unsupported, crate::UNAVAILABLE))
        }

        pub fn flush(&mut self) {}

        pub fn poll_event(&mut self) -> Option<HostEvent> {
            None
        }

        pub fn local_addr(&self) -> io::Result<SocketAddr> {
            self.socket.local_addr()
        }

        pub fn session(&self) -> &HostSession {
            &self.session
        }

        pub fn session_mut(&mut self) -> &mut HostSession {
            &mut self.session
        }

        pub fn chat(&mut self, _line: &str) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn notice(&mut self, _line: &str) -> Result<(), SessionError> {
            Err(unavailable())
        }

        pub fn mute(&mut self, _player: u8, _muted: bool) -> Result<(), SessionError> {
            Err(unavailable())
        }
    }

    pub fn default_lobby(_ids: &IdTable) -> Option<LobbySettings> {
        None
    }
}
