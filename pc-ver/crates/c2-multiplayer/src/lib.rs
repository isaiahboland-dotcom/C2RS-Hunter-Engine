//! Adapter between the multiplayer networking library (`hnet`) and C2RS (`c2-core`, `c2-formats`).
//!
//! P5 scope: the dedicated synthetic base (`dh:` species with 6, 8, and 4 clips
//! and the canonical synthetic grid), C2RS puppet management on [`c2_core::dino::Herd`],
//! and offline conformance replay reading dumps directly from C2RS's puppets.

pub mod content_check;
pub mod discovery;
pub mod extraction;
pub mod feed;
pub mod host;
mod host_figures;
pub mod hunter;
pub mod landing;
pub mod mod_join;
pub mod moderation;
pub mod observer;
pub mod puppets;
pub mod replay;
pub mod respawn;
pub mod rig;
pub mod sim;
pub mod spectate;
pub mod stats;
pub mod synthetic;
pub mod world_fx;

#[cfg(test)]
mod rejoin_tests;

pub use hnet;
pub use hnet_mods;
pub use hnet_proto;

use thiserror::Error;

/// Errors returned by the multiplayer adapter.
#[derive(Debug, Error)]
pub enum Error {
    /// I/O error from socket or transport driver.
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),

    /// A session state machine error.
    #[error("session error: {0}")]
    Session(String),

    /// A recording could not be opened or replayed.
    #[error("replay error: {0}")]
    Replay(#[from] hnet::record::RecordError),

    /// A dump could not be parsed or compared.
    #[error("dump error: {0}")]
    Dump(String),

    /// A species in the session's id table is missing or has the wrong clip count.
    #[error("species mismatch for {id}: {detail}")]
    Species {
        /// The `dh:` content identifier.
        id: String,
        /// What failed validation.
        detail: String,
    },
}

/// Returns `true` when compiled against the public-source `hnet` stub crates.
///
/// Uses only existing `hnet-mods` API surface so swapping in real `Herbivores-Net`
/// compiles and runs every protocol test unchanged.
#[cfg(test)]
pub(crate) fn is_hnet_stub() -> bool {
    matches!(
        hnet_mods::content::hash_recipe(b"", "probe.toml"),
        Err(ref e) if e.to_string().contains("multiplayer unavailable in public source build")
    )
}

#[cfg(test)]
mod stub_tests {
    use super::*;
    use crate::sim::{SimClock, VirtualNet};
    use hnet::session::{Host, HostConfig, SessionData};
    use hnet::transport::{Discovery, Entropy};
    use hnet_proto::msg::IdTable;
    use hnet_proto::types::Engine;

    #[test]
    fn stub_runtime_entry_points_report_unavailable() {
        if !is_hnet_stub() {
            return;
        }
        let net = VirtualNet::new();
        let addr: std::net::SocketAddr = match "127.0.0.1:0".parse() {
            Ok(a) => a,
            Err(e) => panic!("parse addr: {e}"),
        };
        let sock = match net.bind(addr) {
            Ok(s) => s,
            Err(e) => panic!("bind: {e}"),
        };
        let data = SessionData::new("stub", [0; 32], Engine::Classic, "0");
        let cfg = HostConfig::new("Stub", "Host", data, IdTable::default());
        let host_err = match Host::open(cfg, sock, SimClock::new()) {
            Ok(_) => panic!("expected Host::open to fail in public stub build"),
            Err(e) => e,
        };
        assert!(
            host_err
                .to_string()
                .contains("multiplayer unavailable in public source build"),
            "unexpected Host::open error: {host_err}"
        );

        let disc_err = match Discovery::new(Entropy::System) {
            Ok(_) => panic!("expected Discovery::new to fail in public stub build"),
            Err(e) => e,
        };
        assert!(
            disc_err
                .to_string()
                .contains("multiplayer unavailable in public source build"),
            "unexpected Discovery::new error: {disc_err}"
        );
    }
}
