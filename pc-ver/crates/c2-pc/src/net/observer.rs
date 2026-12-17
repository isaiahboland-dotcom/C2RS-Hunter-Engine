//! Observer session adapter for `HuntView` (P6).
//!
//! Connects as a read-only observer, receives creature and weather state from
//! `c2-multiplayer::observer::ObserverClient`, and updates `Hunt::herd` puppets
//! during `run_ticks`. Never logs peer IP addresses.

use std::net::SocketAddr;

use anyhow::{Context, Result};
use c2_core::area::Area;
use c2_core::game::{GameEvent, Hunt};
use c2_formats::map::Map;
use c2_multiplayer::hnet_proto::ground::{Rule, Terrain};
use c2_multiplayer::hnet_proto::interp::WorldView;
use c2_multiplayer::observer::{connect_udp, BoxedObserverClient, ObserverConfig, ObserverState};
use c2_multiplayer::synthetic::grid_from_map;

use super::host::HostSession;
use super::hunter::HunterSession;

struct ObserverInner {
    client: BoxedObserverClient,
    terrain: Terrain,
    species_ids: Vec<String>,
}

enum SessionInner {
    Observer(Box<ObserverInner>),
    Hunter(Box<HunterSession>),
    Host(Box<HostSession>),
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
            inner: SessionInner::Observer(Box::new(ObserverInner {
                client,
                terrain: Terrain {
                    grid,
                    rule: Rule::M,
                },
                species_ids,
            })),
        })
    }

    /// Wraps an active [`HunterSession`] so `HuntView` can run it through `ObserverSession`.
    pub fn from_hunter(hunter: HunterSession) -> Self {
        Self {
            inner: SessionInner::Hunter(Box::new(hunter)),
        }
    }

    /// Wraps an authoritative [`HostSession`] so `HuntView` can run it through `ObserverSession`.
    pub fn from_host(host: HostSession) -> Self {
        Self {
            inner: SessionInner::Host(Box::new(host)),
        }
    }

    /// Steps the session once without tick events (read-only observer or idle hunter sync).
    pub fn step(&mut self, hunt: &mut Hunt) -> Result<()> {
        self.step_events(hunt, &[])
    }

    /// Steps the session once with the tick's [`GameEvent`]s, syncing local hunter state
    /// and shots (in hunter mode) and updating `hunt.herd` puppets from the latest snapshot.
    pub fn step_events(&mut self, hunt: &mut Hunt, events: &[GameEvent]) -> Result<()> {
        self.step_inner(hunt, None, events)
    }

    /// Steps the session once with the tick's [`GameEvent`]s and [`Area`] context
    /// (required when running an authoritative [`HostSession`]).
    pub fn step_events_with_area(
        &mut self,
        hunt: &mut Hunt,
        area: &Area,
        events: &[GameEvent],
    ) -> Result<()> {
        self.step_inner(hunt, Some(area), events)
    }

    fn step_inner(
        &mut self,
        hunt: &mut Hunt,
        area: Option<&Area>,
        events: &[GameEvent],
    ) -> Result<()> {
        match &mut self.inner {
            SessionInner::Observer(obs) => {
                c2_core::game::validate_session(false, hunt.hooks.is_some(), false)
                    .map_err(|e| anyhow::anyhow!("{e}"))?;
                if !hunt.opts.session {
                    hunt.opts.session = true;
                    hunt.opts.apply_session_rules();
                }
                let refs: Vec<&str> = obs.species_ids.iter().map(String::as_str).collect();
                obs.client
                    .step(&mut hunt.herd, &obs.terrain, &refs)
                    .context("observer client step failed")?;
                Ok(())
            }
            SessionInner::Hunter(hunter) => hunter.step(hunt, events),
            SessionInner::Host(host) => {
                let area = area.context("host session step requires area context")?;
                host.step(hunt, area, events)
            }
        }
    }

    /// Current connection lifecycle state (in observer mode; `Hunting` in hunter/host mode).
    pub fn state(&self) -> &ObserverState {
        match &self.inner {
            SessionInner::Observer(obs) => obs.client.state(),
            SessionInner::Hunter(_) | SessionInner::Host(_) => &ObserverState::Hunting,
        }
    }

    /// Latest sampled world/weather state, if hunting.
    pub fn world(&self) -> Option<&WorldView> {
        match &self.inner {
            SessionInner::Observer(obs) => obs.client.world(),
            SessionInner::Hunter(hunter) => hunter.world(),
            SessionInner::Host(_) => None,
        }
    }

    /// Active [`HunterSession`], if this session is in hunter mode.
    pub fn hunter(&self) -> Option<&HunterSession> {
        match &self.inner {
            SessionInner::Hunter(hunter) => Some(hunter),
            SessionInner::Observer(_) | SessionInner::Host(_) => None,
        }
    }

    /// Mutable access to the active [`HunterSession`], if in hunter mode.
    pub fn hunter_mut(&mut self) -> Option<&mut HunterSession> {
        match &mut self.inner {
            SessionInner::Hunter(hunter) => Some(hunter),
            SessionInner::Observer(_) | SessionInner::Host(_) => None,
        }
    }

    /// Authoritative [`HostSession`], if this session is in host mode.
    pub fn host(&self) -> Option<&HostSession> {
        match &self.inner {
            SessionInner::Host(host) => Some(host),
            SessionInner::Observer(_) | SessionInner::Hunter(_) => None,
        }
    }

    /// Mutable access to the authoritative [`HostSession`], if in host mode.
    pub fn host_mut(&mut self) -> Option<&mut HostSession> {
        match &mut self.inner {
            SessionInner::Host(host) => Some(host),
            SessionInner::Observer(_) | SessionInner::Hunter(_) => None,
        }
    }
}
