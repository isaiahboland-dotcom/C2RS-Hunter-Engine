//! Observer session adapter for `HuntView` (P6).
//!
//! Connects as a read-only observer, receives creature and weather state from
//! `c2-multiplayer::observer::ObserverClient`, and updates `Hunt::herd` puppets
//! during `run_ticks`. Never logs peer IP addresses.

use std::net::SocketAddr;

use anyhow::{Context, Result};
use c2_core::game::Hunt;
use c2_formats::map::Map;
use c2_multiplayer::hnet_proto::ground::{Rule, Terrain};
use c2_multiplayer::hnet_proto::interp::WorldView;
use c2_multiplayer::observer::{connect_udp, BoxedObserverClient, ObserverConfig, ObserverState};
use c2_multiplayer::synthetic::grid_from_map;

/// PC-side observer session driving [`BoxedObserverClient`] against a map's [`Terrain`].
pub struct ObserverSession {
    client: BoxedObserverClient,
    terrain: Terrain,
    species_ids: Vec<String>,
}

impl ObserverSession {
    /// Connects to `host` over UDP as a read-only observer.
    pub fn connect_udp(
        host: SocketAddr,
        config: ObserverConfig,
        map: &Map,
        species_ids: Vec<String>,
    ) -> Result<Self> {
        let client = connect_udp(host, config).context("failed to connect observer UDP socket")?;
        Self::with_client(client, map, species_ids)
    }

    /// Wraps an already-constructed [`BoxedObserverClient`] (e.g. over a virtual link in tests).
    pub fn with_client(
        client: BoxedObserverClient,
        map: &Map,
        species_ids: Vec<String>,
    ) -> Result<Self> {
        let grid = grid_from_map(map).context("failed to build shared terrain grid from map")?;
        Ok(Self {
            client,
            terrain: Terrain {
                grid,
                rule: Rule::M,
            },
            species_ids,
        })
    }

    /// Steps the observer client once, updating `hunt.herd` puppets from the latest
    /// `hnet` snapshot at render time.
    pub fn step(&mut self, hunt: &mut Hunt) -> Result<()> {
        c2_core::game::validate_session(false, hunt.hooks.is_some(), false)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        if !hunt.opts.session {
            hunt.opts.session = true;
            hunt.opts.apply_session_rules();
        }
        let refs: Vec<&str> = self.species_ids.iter().map(String::as_str).collect();
        self.client
            .step(&mut hunt.herd, &self.terrain, &refs)
            .context("observer client step failed")?;
        Ok(())
    }

    /// Current connection lifecycle state.
    pub fn state(&self) -> &ObserverState {
        self.client.state()
    }

    /// Latest sampled world/weather state, if hunting.
    pub fn world(&self) -> Option<&WorldView> {
        self.client.world()
    }
}
