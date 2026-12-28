//! Public-build stub for `hnet-mods`.
#![forbid(unsafe_code)]

use core::fmt;

pub use entry::{ModSettings, SessionModEntry};

const UNAVAILABLE: &str = "multiplayer unavailable in public source build";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContentHash(pub [u8; 32]);

impl ContentHash {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }
}

impl fmt::Display for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("hc1:")?;
        for b in &self.0 {
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SetHash(pub [u8; 32]);

impl SetHash {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }
}

impl fmt::Display for SetHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("hs1:")?;
        for b in &self.0 {
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}

pub fn session_set_hash(
    _game_id: &str,
    _settings: &ModSettings,
    _mods: &[SessionModEntry],
) -> SetHash {
    SetHash::default()
}

pub mod codes {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Edition {
        #[default]
        Classic,
        Hd,
    }

    impl Edition {
        pub fn loads(self) -> &'static [Kind] {
            match self {
                Self::Classic => &[Kind::Classic, Kind::C2, Kind::Package],
                Self::Hd => &[Kind::Hd, Kind::C2, Kind::Package],
            }
        }
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Kind {
        #[default]
        Classic,
        C2,
        Hd,
        Package,
        Recipe,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Policy {
        Exact,
        #[default]
        Client,
        Any,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Role {
        #[default]
        Solo,
        Client,
        World,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum RoleFrom {
        #[default]
        Declared,
        Listed,
        Files,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Scripts {
        #[default]
        None,
        Client,
        Every,
    }
}

pub mod content {
    use core::fmt;
    use core::marker::PhantomData;

    use crate::codes::Kind;
    use crate::tree::FileTree;
    use crate::{ContentHash, UNAVAILABLE};

    #[derive(Debug)]
    pub enum HashError {
        Io {
            path: String,
            error: std::io::Error,
        },
        Unavailable(&'static str),
    }

    impl fmt::Display for HashError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Io { path, error } => write!(f, "{path}: {error}"),
                Self::Unavailable(msg) => f.write_str(msg),
            }
        }
    }

    impl std::error::Error for HashError {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            match self {
                Self::Io { error, .. } => Some(error),
                Self::Unavailable(_) => None,
            }
        }
    }

    #[derive(Clone, Copy, Debug)]
    pub struct HashOptions<'a> {
        pub loose_kind: Kind,
        _marker: PhantomData<&'a ()>,
    }

    impl<'a> HashOptions<'a> {
        pub fn new(loose_kind: Kind) -> Self {
            Self {
                loose_kind,
                _marker: PhantomData,
            }
        }
    }

    #[derive(Clone, Debug, Default)]
    pub struct FileEntry {
        pub path: String,
    }

    #[derive(Clone, Debug, Default)]
    pub struct Listing {
        files: Vec<FileEntry>,
    }

    impl Listing {
        pub fn files(&self) -> &[FileEntry] {
            &self.files
        }
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub struct Layout {
        pub kind: Kind,
    }

    #[derive(Clone, Debug, Default)]
    pub struct ModHash {
        pub hash: ContentHash,
        pub layout: Layout,
        pub listing: Listing,
    }

    impl ModHash {
        pub fn size(&self) -> u64 {
            0
        }
    }

    pub fn hash_mod(_tree: &dyn FileTree, _options: &HashOptions<'_>) -> Result<ModHash, HashError> {
        Err(HashError::Unavailable(UNAVAILABLE))
    }

    pub fn hash_recipe(_bytes: &[u8], _name: &str) -> Result<ModHash, HashError> {
        Err(HashError::Unavailable(UNAVAILABLE))
    }

    pub fn install_hash(_tree: &dyn FileTree) -> Result<ModHash, HashError> {
        Err(HashError::Unavailable(UNAVAILABLE))
    }
}

pub mod decision {
    use crate::codes::{Edition, Kind, Role};
    use crate::text::Text;
    use crate::{ContentHash, SetHash};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Blocker {
        Edition(Edition),
    }

    #[derive(Clone, Debug, Default)]
    pub struct Capabilities {
        pub edition: Edition,
        pub version: String,
        pub mod_kinds: Vec<Kind>,
        pub content_api: u16,
        pub script_api: u16,
        pub lua: bool,
        pub features: Vec<String>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum ModOutcome {
        Blocked { blocker: Blocker },
    }

    #[derive(Clone, Debug)]
    pub struct HostModDecision {
        pub row: Option<RowA>,
        pub notes: Vec<RowA>,
        pub outcome: ModOutcome,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Outcome {
        Join,
        JoinCached,
        DownloadAndJoin { bytes: u64 },
        CannotJoin,
    }

    #[derive(Clone, Debug, Default)]
    pub struct OwnMod {
        pub id: String,
        pub name: String,
        pub version: String,
        pub hash: ContentHash,
        pub kind: Kind,
        pub role: Role,
        pub advantage: Option<bool>,
        pub has_scripts: bool,
        pub enabled: bool,
        pub requires: Vec<String>,
        pub conflicts: Vec<String>,
    }

    impl OwnMod {
        pub fn new(
            id: &str,
            name: &str,
            version: &str,
            hash: ContentHash,
            kind: Kind,
            role: Role,
        ) -> Self {
            Self {
                id: id.to_owned(),
                name: name.to_owned(),
                version: version.to_owned(),
                hash,
                kind,
                role,
                advantage: None,
                has_scripts: false,
                enabled: true,
                requires: Vec::new(),
                conflicts: Vec::new(),
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum OwnState {
        Off,
        Kept,
        SessionMod(usize),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct OwnModDecision {
        pub row: RowB,
        pub state: OwnState,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Reason {
        ModsListInvalid,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum RowA {
        A1,
        A8,
        A11,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum RowB {
        B1,
        B4,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum RowC {
        C1,
        C2,
    }

    #[derive(Clone, Debug, Default)]
    pub struct JoinReport {
        pub set_hash: SetHash,
        pub own_mods: Vec<OwnMod>,
    }

    #[derive(Clone, Debug)]
    pub struct JoinDecision {
        pub outcome: Outcome,
        pub reason: Option<Reason>,
        pub rows: Vec<RowC>,
        pub texts: Vec<Text>,
        host_mods: Vec<HostModDecision>,
        own_mods: Vec<OwnModDecision>,
    }

    impl JoinDecision {
        pub fn report(&self) -> Option<JoinReport> {
            None
        }

        pub fn host_mod(&self, i: usize) -> &HostModDecision {
            static EMPTY: HostModDecision = HostModDecision {
                row: None,
                notes: Vec::new(),
                outcome: ModOutcome::Blocked {
                    blocker: Blocker::Edition(Edition::Classic),
                },
            };
            self.host_mods.get(i).unwrap_or(&EMPTY)
        }

        pub fn own_mod(&self, i: usize) -> Option<&OwnModDecision> {
            self.own_mods.get(i)
        }
    }

    #[derive(Clone, Debug, Default)]
    pub struct Joiner {
        pub caps: Capabilities,
        pub playable_games: Vec<String>,
        pub installed_games: Vec<String>,
        pub own_mods: Vec<OwnMod>,
        pub store: Vec<ContentHash>,
        pub cached_set: Option<SetHash>,
        pub download_without_asking: bool,
        pub metered: bool,
    }

    #[derive(Clone, Copy, Debug)]
    pub enum ListAccess<'a> {
        Reachable(&'a [ListedVersion]),
        Unreachable,
    }

    #[derive(Clone, Debug, Default)]
    pub struct ListedVersion;
}

pub mod entry {
    use crate::codes::{Kind, Policy, Role, RoleFrom, Scripts};
    use crate::ContentHash;

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct ModRef {
        pub id: String,
    }

    impl ModRef {
        pub fn any(id: &str) -> Self {
            Self { id: id.to_owned() }
        }
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct ModSettings {
        pub policy: Policy,
        pub advantage: bool,
        pub raised: Vec<ModRef>,
        pub allow: Vec<ModRef>,
        pub deny: Vec<ModRef>,
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct SessionModEntry {
        pub id: String,
        pub name: String,
        pub version: String,
        pub hash: ContentHash,
        pub kind: Kind,
        pub role: Role,
        pub size: u64,
        pub role_from: RoleFrom,
        pub scripts: Option<Scripts>,
        pub has_scripts: bool,
        pub advantage: Option<bool>,
        pub authors: Vec<String>,
        pub features: Vec<String>,
        pub requires: Vec<String>,
        pub conflicts: Vec<String>,
        pub homepage: String,
        pub player_settings: Vec<String>,
    }

    impl SessionModEntry {
        pub fn new(
            id: &str,
            name: &str,
            version: &str,
            hash: ContentHash,
            kind: Kind,
            role: Role,
        ) -> Self {
            Self {
                id: id.to_owned(),
                name: name.to_owned(),
                version: version.to_owned(),
                hash,
                kind,
                role,
                ..Self::default()
            }
        }
    }
}

pub mod role {
    use crate::codes::{Role, RoleFrom, Scripts};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Naming {
        Toml,
        Json,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum RoleWarning {
        NotABlock,
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct MultiplayerBlock {
        pub role: Option<Role>,
        pub advantage: Option<bool>,
        pub player_settings: Vec<String>,
    }

    impl MultiplayerBlock {
        pub fn from_value(
            value: &serde_json::Value,
            _naming: Naming,
        ) -> (Option<Self>, Vec<RoleWarning>) {
            let Some(obj) = value.as_object() else {
                return (None, vec![RoleWarning::NotABlock]);
            };
            let role = obj.get("role").and_then(|v| v.as_str()).and_then(|s| match s {
                "solo" => Some(Role::Solo),
                "client" => Some(Role::Client),
                "world" => Some(Role::World),
                _ => None,
            });
            let advantage = obj.get("advantage").and_then(|v| v.as_bool());
            let player_settings = obj
                .get("player_settings")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|item| item.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            (
                Some(Self {
                    role,
                    advantage,
                    player_settings,
                }),
                Vec::new(),
            )
        }
    }

    #[derive(Clone, Debug, Default)]
    pub struct PresentationList;

    impl PresentationList {
        pub fn c2_start() -> Self {
            Self
        }
    }

    #[derive(Clone, Debug, Default)]
    pub struct FileMinimum;

    impl FileMinimum {
        pub fn new(_list: &PresentationList) -> Self {
            Self
        }

        pub fn whole_game<'a>(&mut self, _paths: impl Iterator<Item = &'a str>) {}

        pub fn minimum(&self) -> Option<Role> {
            None
        }
    }

    #[derive(Clone, Debug, Default)]
    pub struct EffectiveRole {
        pub role: Role,
        pub from: RoleFrom,
        pub scripts: Option<Scripts>,
        pub advantage: Option<bool>,
        pub warnings: Vec<RoleWarning>,
    }

    pub fn effective_role(
        own: Option<&MultiplayerBlock>,
        _listed: Option<&MultiplayerBlock>,
        minimum: Option<Role>,
        _has_scripts: bool,
    ) -> EffectiveRole {
        let role = own
            .and_then(|b| b.role)
            .or(minimum)
            .unwrap_or(Role::World);
        EffectiveRole {
            role,
            from: RoleFrom::Declared,
            scripts: None,
            advantage: own.and_then(|b| b.advantage),
            warnings: Vec::new(),
        }
    }
}

pub mod text {
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct Text(String);

    impl Text {
        pub fn english(&self) -> String {
            self.0.clone()
        }
    }
}

pub mod tree {
    use std::path::{Path, PathBuf};

    pub trait FileTree {}

    #[derive(Clone, Debug)]
    pub struct DirTree {
        _root: PathBuf,
    }

    impl DirTree {
        pub fn new(root: &Path) -> Self {
            Self {
                _root: root.to_path_buf(),
            }
        }
    }

    impl FileTree for DirTree {}

    #[derive(Clone, Debug, Default)]
    pub struct MemTree;

    impl MemTree {
        pub fn new() -> Self {
            Self
        }

        pub fn with_file(self, _path: impl Into<String>, _bytes: impl Into<Vec<u8>>) -> Self {
            self
        }
    }

    impl FileTree for MemTree {}
}
