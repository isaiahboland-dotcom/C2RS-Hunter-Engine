//! Observer session adapter for `HuntView` (P6).
//!
//! Connects as a read-only observer, receives creature and weather state from
//! `c2-multiplayer::observer::ObserverClient`, and updates `Hunt::herd` puppets
//! during `run_ticks`. Never logs peer IP addresses.

use std::net::SocketAddr;

use anyhow::{Context, Result};
use c2_core::game::{GameEvent, Hunt};
use c2_formats::map::Map;
use c2_multiplayer::hnet_proto::ground::{Rule, Terrain};
use c2_multiplayer::hnet_proto::interp::WorldView;
use c2_multiplayer::observer::{connect_udp, BoxedObserverClient, ObserverConfig, ObserverState};
use c2_multiplayer::synthetic::grid_from_map;

use super::hunter::HunterSession;

enum SessionInner {
    Observer {
        client: BoxedObserverClient,
        terrain: Terrain,
        species_ids: Vec<String>,
    },
    Hunter(Box<HunterSession>),
}

/// PC-side multiplayer session driving either a read-only observer or an active [`HunterSession`].
pub struct ObserverSession {
    inner: SessionInner,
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
            inner: SessionInner::Observer {
                client,
                terrain: Terrain {
                    grid,
                    rule: Rule::M,
                },
                species_ids,
            },
        })
    }

    /// Wraps an active [`HunterSession`] so `HuntView` can run it through `ObserverSession`.
    pub fn from_hunter(hunter: HunterSession) -> Self {
        Self {
            inner: SessionInner::Hunter(Box::new(hunter)),
        }
    }

    /// Steps the session once without tick events (read-only observer or idle hunter sync).
    pub fn step(&mut self, hunt: &mut Hunt) -> Result<()> {
        self.step_events(hunt, &[])
    }

    /// Steps the session once with the tick's [`GameEvent`]s, syncing local hunter state
    /// and shots (in hunter mode) and updating `hunt.herd` puppets from the latest snapshot.
    pub fn step_events(&mut self, hunt: &mut Hunt, events: &[GameEvent]) -> Result<()> {
        match &mut self.inner {
            SessionInner::Observer {
                client,
                terrain,
                species_ids,
            } => {
                c2_core::game::validate_session(false, hunt.hooks.is_some(), false)
                    .map_err(|e| anyhow::anyhow!("{e}"))?;
                if !hunt.opts.session {
                    hunt.opts.session = true;
                    hunt.opts.apply_session_rules();
                }
                let refs: Vec<&str> = species_ids.iter().map(String::as_str).collect();
                client
                    .step(&mut hunt.herd, terrain, &refs)
                    .context("observer client step failed")?;
                Ok(())
            }
            SessionInner::Hunter(hunter) => hunter.step(hunt, events),
        }
    }

    /// Current connection lifecycle state (in observer mode; `None` if active hunter).
    pub fn state(&self) -> &ObserverState {
        match &self.inner {
            SessionInner::Observer { client, .. } => client.state(),
            SessionInner::Hunter(_) => &ObserverState::Hunting,
        }
    }

    /// Latest sampled world/weather state, if hunting.
    pub fn world(&self) -> Option<&WorldView> {
        match &self.inner {
            SessionInner::Observer { client, .. } => client.world(),
            SessionInner::Hunter(hunter) => hunter.world(),
        }
    }

    /// Active [`HunterSession`], if this session is in hunter mode.
    pub fn hunter(&self) -> Option<&HunterSession> {
        match &self.inner {
            SessionInner::Observer { .. } => None,
            SessionInner::Hunter(hunter) => Some(hunter),
        }
    }

    /// Mutable access to the active [`HunterSession`], if in hunter mode.
    pub fn hunter_mut(&mut self) -> Option<&mut HunterSession> {
        match &mut self.inner {
            SessionInner::Observer { .. } => None,
            SessionInner::Hunter(hunter) => Some(hunter),
        }
    }
}
