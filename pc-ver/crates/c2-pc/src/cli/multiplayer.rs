//! The multiplayer launch flags of `c2-pc play`.

use super::args::Opts;
use anyhow::{bail, Context, Result};

/// Default UDP port for `c2-pc` multiplayer sessions.
pub const DEFAULT_MP_PORT: u16 = 29170;

/// Multiplayer mode requested via CLI arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MultiplayerMode {
    Host { port: u16, session_name: String },
    Join { addr: std::net::SocketAddr },
    Observe { addr: std::net::SocketAddr },
}

/// Parsed multiplayer launch options from `c2-pc play`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiplayerLaunch {
    pub mode: MultiplayerMode,
    pub player_name: Option<String>,
    pub password: Option<String>,
}

fn parse_mp_addr(raw: &str, flag: &str) -> Result<std::net::SocketAddr> {
    let trimmed = raw.trim();
    if let Ok(addr) = trimmed.parse::<std::net::SocketAddr>() {
        return Ok(addr);
    }
    if let Ok(ip) = trimmed.parse::<std::net::IpAddr>() {
        return Ok(std::net::SocketAddr::new(ip, DEFAULT_MP_PORT));
    }
    bail!("--{flag}: invalid address {raw:?} (expected IP or IP:PORT)")
}

pub(super) fn parse_multiplayer_args(o: &Opts) -> Result<Option<MultiplayerLaunch>> {
    let is_host = o.has("mp-host");
    let join = o.value("mp-join");
    let observe = o.value("mp-observe");
    let count = usize::from(is_host) + usize::from(join.is_some()) + usize::from(observe.is_some());
    if count > 1 {
        bail!("--mp-host, --mp-join, and --mp-observe are mutually exclusive");
    }
    if count == 0 {
        return Ok(None);
    }
    let mode = if is_host {
        let port = o.num("mp-port", DEFAULT_MP_PORT)?;
        anyhow::ensure!(port > 0, "--mp-port must be > 0");
        let session_name = o
            .value("mp-session")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("C2RS Hunt")
            .to_owned();
        MultiplayerMode::Host { port, session_name }
    } else if let Some(raw) = join {
        MultiplayerMode::Join {
            addr: parse_mp_addr(raw, "mp-join")?,
        }
    } else {
        let raw = observe.context("--mp-observe requires an address")?;
        MultiplayerMode::Observe {
            addr: parse_mp_addr(raw, "mp-observe")?,
        }
    };
    let player_name = o
        .value("mp-name")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let password = o
        .value("mp-password")
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    Ok(Some(MultiplayerLaunch {
        mode,
        player_name,
        password,
    }))
}

#[cfg(test)]
mod tests {
    use super::super::args::Opts;
    use super::{parse_multiplayer_args, MultiplayerLaunch, MultiplayerMode, DEFAULT_MP_PORT};

    fn parse(args: &[&str]) -> Opts {
        Opts::parse(args.iter().map(|s| (*s).to_owned()))
    }

    #[test]
    fn no_mp_flags_returns_none() {
        let o = parse(&["play", "game"]);
        assert_eq!(parse_multiplayer_args(&o).expect("parse"), None);
    }

    #[test]
    fn mp_host_parses_port_session_name_and_password() {
        let o = parse(&[
            "play",
            "game",
            "--mp-host",
            "--mp-port",
            "29172",
            "--mp-session",
            "Valley",
            "--mp-name",
            "Host",
            "--mp-password",
            "pw",
        ]);
        assert_eq!(
            parse_multiplayer_args(&o).expect("parse"),
            Some(MultiplayerLaunch {
                mode: MultiplayerMode::Host {
                    port: 29172,
                    session_name: "Valley".into(),
                },
                player_name: Some("Host".into()),
                password: Some("pw".into()),
            })
        );
    }

    #[test]
    fn mp_join_and_observe_default_port_when_omitted() {
        let j = parse(&["play", "game", "--mp-join", "192.168.1.10"]);
        assert_eq!(
            parse_multiplayer_args(&j).expect("join"),
            Some(MultiplayerLaunch {
                mode: MultiplayerMode::Join {
                    addr: format!("192.168.1.10:{DEFAULT_MP_PORT}")
                        .parse()
                        .expect("addr"),
                },
                player_name: None,
                password: None,
            })
        );

        let obs = parse(&["play", "game", "--mp-observe", "127.0.0.1:29175"]);
        assert_eq!(
            parse_multiplayer_args(&obs).expect("obs"),
            Some(MultiplayerLaunch {
                mode: MultiplayerMode::Observe {
                    addr: "127.0.0.1:29175".parse().expect("addr"),
                },
                player_name: None,
                password: None,
            })
        );
    }

    #[test]
    fn mp_flags_reject_conflicting_modes_and_zero_port() {
        let conflict = parse(&["play", "game", "--mp-host", "--mp-join", "127.0.0.1:29170"]);
        assert!(parse_multiplayer_args(&conflict).is_err());

        let zero_port = parse(&["play", "game", "--mp-host", "--mp-port", "0"]);
        assert!(parse_multiplayer_args(&zero_port).is_err());
    }
}
