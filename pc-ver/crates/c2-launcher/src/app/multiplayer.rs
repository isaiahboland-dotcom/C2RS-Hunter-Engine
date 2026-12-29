//! Multiplayer launch arguments for `c2-pc` (`--mp-host`, `--mp-join`, `--mp-observe`).

use crate::number_field::NumberField;
use std::net::Ipv4Addr;

use c2_net::lan::host_bind::{detect_bind_presets, generate_pin, HostAuthMode};
use eframe::egui;

/// Default UDP port for `c2-pc` multiplayer sessions.
pub const DEFAULT_MP_PORT: u16 = 29170;

/// Multiplayer mode selected in the launcher before starting `c2-pc`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum MultiplayerLaunchMode {
    /// Normal single-player launch (no `--mp-*` arguments).
    #[default]
    SinglePlayer,
    /// Host an authoritative multiplayer session on `port`.
    Host {
        port: u16,
        session_name: String,
        bind_ip: Ipv4Addr,
        lan_only: bool,
        auth_mode: HostAuthMode,
        pin: String,
    },
    /// Join an existing session as an active hunter at `addr`.
    Join { addr: String },
    /// Join an existing session as a read-only observer at `addr`.
    Observe { addr: String },
}

/// Multiplayer launch options forwarded to `c2-pc play`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiplayerLaunch {
    pub mode: MultiplayerLaunchMode,
    pub player_name: String,
    pub password: String,
}

impl Default for MultiplayerLaunch {
    fn default() -> Self {
        Self {
            mode: MultiplayerLaunchMode::SinglePlayer,
            player_name: String::new(),
            password: String::new(),
        }
    }
}

impl MultiplayerLaunch {
    /// Whether a multiplayer mode (host, join, or observe) is active.
    #[cfg(test)]
    pub fn is_active(&self) -> bool {
        !matches!(self.mode, MultiplayerLaunchMode::SinglePlayer)
    }

    /// Formats the `c2-pc play` CLI arguments for this configuration.
    pub fn to_args(&self) -> Vec<String> {
        let mut args = Vec::new();
        let host_auth_password = match &self.mode {
            MultiplayerLaunchMode::SinglePlayer => return args,
            MultiplayerLaunchMode::Host {
                port,
                session_name,
                bind_ip,
                lan_only,
                auth_mode,
                pin,
            } => {
                args.push("--mp-host".into());
                if *port != 0 && *port != DEFAULT_MP_PORT {
                    args.push("--mp-port".into());
                    args.push(port.to_string());
                }
                let session_name = session_name.trim();
                if !session_name.is_empty() {
                    args.push("--mp-session".into());
                    args.push(session_name.to_owned());
                }
                if !bind_ip.is_unspecified() {
                    args.push("--mp-bind".into());
                    args.push(bind_ip.to_string());
                }
                if !*lan_only {
                    args.push("--mp-allow-non-lan".into());
                }
                match auth_mode {
                    HostAuthMode::Pin => {
                        let p = pin.trim();
                        (!p.is_empty()).then(|| p.to_owned())
                    }
                    HostAuthMode::Password => {
                        (!self.password.is_empty()).then(|| self.password.clone())
                    }
                    HostAuthMode::Yolo => None,
                }
            }
            MultiplayerLaunchMode::Join { addr } => {
                let addr = addr.trim();
                if addr.is_empty() {
                    return args;
                }
                args.push("--mp-join".into());
                args.push(addr.to_owned());
                (!self.password.is_empty()).then(|| self.password.clone())
            }
            MultiplayerLaunchMode::Observe { addr } => {
                let addr = addr.trim();
                if addr.is_empty() {
                    return args;
                }
                args.push("--mp-observe".into());
                args.push(addr.to_owned());
                (!self.password.is_empty()).then(|| self.password.clone())
            }
        };
        let name = self.player_name.trim();
        if !name.is_empty() {
            args.push("--mp-name".into());
            args.push(name.to_owned());
        }
        if let Some(pw) = host_auth_password {
            args.push("--mp-password".into());
            args.push(pw);
        }
        args
    }
}

impl super::Launcher {
    /// Multiplayer toggle (`[settings] enable_multiplayer`) and optional
    /// quick-launch mode (`--mp-host`, `--mp-join`, `--mp-observe`) on the
    /// instance editor's Base game page.
    pub(super) fn multiplayer_ui(&mut self, ui: &mut egui::Ui) -> bool {
        ui.label(super::RichText::new("Multiplayer").color(super::theme::section()));
        let changed = crate::setting_previews_ui::setting_switch(
            ui,
            &mut self.cfg.multiplayer,
            "Enable multiplayer",
            self.ui.mode,
        )
        .changed();
        super::help(
            ui,
            "Off by default; each instance has its own (saved in recipe.toml as \
             enable_multiplayer). On, the game's main menu offers Multiplayer (requires a \
             c2-pc build with the multiplayer feature), and you can optionally launch straight \
             into hosting, joining, or observing below.",
        );
        if self.cfg.multiplayer && self.plays_with_balance() {
            ui.label(
                super::RichText::new(
                    "Multiplayer hunts are refused while balance changes are on. Remove the \
                     Balance changes and keep PC rules (not Phone) to host or join.",
                )
                .color(super::theme::warn()),
            );
        }
        ui.add_enabled_ui(self.cfg.multiplayer, |ui| {
            ui.indent("multiplayer_setup", |ui| {
                let mp = &mut self.ui.multiplayer;
                ui.horizontal_wrapped(|ui| {
                    ui.label("Launch:");
                    let is_single = matches!(mp.mode, MultiplayerLaunchMode::SinglePlayer);
                    let is_host = matches!(mp.mode, MultiplayerLaunchMode::Host { .. });
                    let is_join = matches!(mp.mode, MultiplayerLaunchMode::Join { .. });
                    let is_observe = matches!(mp.mode, MultiplayerLaunchMode::Observe { .. });
                    if ui.radio(is_single, "In-game menu").clicked() && !is_single {
                        mp.mode = MultiplayerLaunchMode::SinglePlayer;
                    }
                    if ui.radio(is_host, "Host").clicked() && !is_host {
                        mp.mode = MultiplayerLaunchMode::Host {
                            port: DEFAULT_MP_PORT,
                            session_name: String::new(),
                            bind_ip: Ipv4Addr::UNSPECIFIED,
                            lan_only: true,
                            auth_mode: HostAuthMode::Pin,
                            pin: generate_pin(),
                        };
                    }
                    if ui.radio(is_join, "Join").clicked() && !is_join {
                        mp.mode = MultiplayerLaunchMode::Join {
                            addr: format!("127.0.0.1:{DEFAULT_MP_PORT}"),
                        };
                    }
                    if ui.radio(is_observe, "Observe").clicked() && !is_observe {
                        mp.mode = MultiplayerLaunchMode::Observe {
                            addr: format!("127.0.0.1:{DEFAULT_MP_PORT}"),
                        };
                    }
                });
                match &mut mp.mode {
                    MultiplayerLaunchMode::SinglePlayer => {}
                    MultiplayerLaunchMode::Host {
                        port,
                        session_name,
                        bind_ip,
                        lan_only,
                        auth_mode,
                        pin,
                    } => {
                        ui.horizontal(|ui| {
                            ui.label("Port:");
                            ui.add(NumberField::new(port).range(1..=u16::MAX));
                            ui.label("Session:");
                            ui.text_edit_singleline(session_name);
                        });
                        let presets = detect_bind_presets();
                        let selected_label = presets
                            .iter()
                            .find(|p| p.ip == *bind_ip)
                            .map_or_else(|| format!("{bind_ip}"), |p| p.label.clone());
                        ui.horizontal(|ui| {
                            ui.label("Bind interface:");
                            egui::ComboBox::from_id_salt("mp_bind_interface")
                                .selected_text(selected_label)
                                .show_ui(ui, |ui| {
                                    for preset in &presets {
                                        if ui
                                            .selectable_label(
                                                *bind_ip == preset.ip,
                                                &preset.label,
                                            )
                                            .clicked()
                                        {
                                            *bind_ip = preset.ip;
                                            *lan_only = preset.lan_only;
                                            *auth_mode = preset.default_auth_mode();
                                        }
                                    }
                                });
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Auth mode:");
                            ui.radio_value(auth_mode, HostAuthMode::Pin, HostAuthMode::Pin.label());
                            ui.radio_value(
                                auth_mode,
                                HostAuthMode::Password,
                                HostAuthMode::Password.label(),
                            );
                            ui.radio_value(
                                auth_mode,
                                HostAuthMode::Yolo,
                                HostAuthMode::Yolo.label(),
                            );
                        });
                        match auth_mode {
                            HostAuthMode::Pin => {
                                ui.horizontal(|ui| {
                                    ui.label("PIN:");
                                    ui.monospace(pin.as_str());
                                    if ui.button("Regenerate").clicked() {
                                        *pin = generate_pin();
                                    }
                                });
                            }
                            HostAuthMode::Password => {
                                ui.horizontal(|ui| {
                                    ui.label("Password:");
                                    ui.add(
                                        egui::TextEdit::singleline(&mut mp.password).password(true),
                                    );
                                });
                            }
                            HostAuthMode::Yolo => {
                                ui.label(
                                    super::RichText::new(
                                        "No password required — anyone on the bind interface can join.",
                                    )
                                    .color(super::theme::warn()),
                                );
                            }
                        }
                        ui.horizontal(|ui| {
                            ui.label("Player name:");
                            ui.text_edit_singleline(&mut mp.player_name);
                        });
                    }
                    MultiplayerLaunchMode::Join { addr }
                    | MultiplayerLaunchMode::Observe { addr } => {
                        ui.horizontal(|ui| {
                            ui.label("Address:");
                            ui.text_edit_singleline(addr);
                        });
                        ui.horizontal(|ui| {
                            ui.label("Player name:");
                            ui.text_edit_singleline(&mut mp.player_name);
                            ui.label("Password:");
                            ui.add(egui::TextEdit::singleline(&mut mp.password).password(true));
                        });
                    }
                }
            });
        });
        changed
    }

    /// Play would pass `--balance`, which sessions refuse: the edited
    /// instance's balance (else the one in use) or the phone's rules.
    pub(super) fn plays_with_balance(&self) -> bool {
        let own = match &self.ui.recipe_edit {
            Some(e) => e
                .recipe
                .settings
                .balance
                .as_ref()
                .is_some_and(|b| !b.is_empty()),
            None => self.ui.balance.file().is_some(),
        };
        own || self.phone_rules().is_some_and(|b| !b.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use c2_net::lan::host_bind::{classify_interface, BindKind, BindPreset, HostAuthMode};

    use super::{MultiplayerLaunch, MultiplayerLaunchMode, DEFAULT_MP_PORT};

    #[test]
    fn single_player_emits_no_multiplayer_args() {
        let mp = MultiplayerLaunch::default();
        assert!(!mp.is_active());
        assert!(mp.to_args().is_empty());
    }

    #[test]
    fn host_default_all_lan_pin_emits_pin_and_omits_default_bind_and_non_lan() {
        let mp = MultiplayerLaunch {
            mode: MultiplayerLaunchMode::Host {
                port: DEFAULT_MP_PORT,
                session_name: String::new(),
                bind_ip: Ipv4Addr::UNSPECIFIED,
                lan_only: true,
                auth_mode: HostAuthMode::Pin,
                pin: "123456".into(),
            },
            player_name: String::new(),
            password: String::new(),
        };
        assert!(mp.is_active());
        assert_eq!(mp.to_args(), vec!["--mp-host", "--mp-password", "123456"]);
    }

    #[test]
    fn host_emits_host_port_session_name_and_password() {
        let mp = MultiplayerLaunch {
            mode: MultiplayerLaunchMode::Host {
                port: 29175,
                session_name: "Dino Hunt".into(),
                bind_ip: Ipv4Addr::UNSPECIFIED,
                lan_only: true,
                auth_mode: HostAuthMode::Password,
                pin: String::new(),
            },
            player_name: "Alice".into(),
            password: "secret".into(),
        };
        assert!(mp.is_active());
        assert_eq!(
            mp.to_args(),
            vec![
                "--mp-host",
                "--mp-port",
                "29175",
                "--mp-session",
                "Dino Hunt",
                "--mp-name",
                "Alice",
                "--mp-password",
                "secret",
            ]
        );
    }

    #[test]
    fn host_tailscale_preset_emits_bind_allow_non_lan_and_password() {
        let ip = Ipv4Addr::new(100, 80, 10, 5);
        let preset = BindPreset {
            kind: classify_interface("tailscale0", ip),
            label: "tailscale0".into(),
            ip,
            lan_only: false,
        };
        assert_eq!(preset.kind, BindKind::Tailscale);
        assert_eq!(preset.default_auth_mode(), HostAuthMode::Password);

        let mp = MultiplayerLaunch {
            mode: MultiplayerLaunchMode::Host {
                port: DEFAULT_MP_PORT,
                session_name: String::new(),
                bind_ip: preset.ip,
                lan_only: preset.lan_only,
                auth_mode: preset.default_auth_mode(),
                pin: "654321".into(),
            },
            player_name: String::new(),
            password: "ts-pw".into(),
        };
        assert_eq!(
            mp.to_args(),
            vec![
                "--mp-host",
                "--mp-bind",
                "100.80.10.5",
                "--mp-allow-non-lan",
                "--mp-password",
                "ts-pw",
            ]
        );
    }

    #[test]
    fn host_localhost_yolo_omits_password() {
        let mp = MultiplayerLaunch {
            mode: MultiplayerLaunchMode::Host {
                port: DEFAULT_MP_PORT,
                session_name: String::new(),
                bind_ip: Ipv4Addr::LOCALHOST,
                lan_only: true,
                auth_mode: HostAuthMode::Yolo,
                pin: "999999".into(),
            },
            player_name: String::new(),
            password: "ignored".into(),
        };
        assert_eq!(mp.to_args(), vec!["--mp-host", "--mp-bind", "127.0.0.1"]);
    }

    #[test]
    fn host_explicit_override_uses_chosen_auth_mode_and_lan_only() {
        let mp = MultiplayerLaunch {
            mode: MultiplayerLaunchMode::Host {
                port: DEFAULT_MP_PORT,
                session_name: String::new(),
                bind_ip: Ipv4Addr::new(192, 168, 1, 20),
                lan_only: false,
                auth_mode: HostAuthMode::Yolo,
                pin: "111111".into(),
            },
            player_name: "Host".into(),
            password: "secret".into(),
        };
        assert_eq!(
            mp.to_args(),
            vec![
                "--mp-host",
                "--mp-bind",
                "192.168.1.20",
                "--mp-allow-non-lan",
                "--mp-name",
                "Host",
            ]
        );
    }

    #[test]
    fn join_and_observe_emit_target_address_and_name() {
        let join = MultiplayerLaunch {
            mode: MultiplayerLaunchMode::Join {
                addr: " 192.168.1.42:29170 ".into(),
            },
            player_name: "Bob".into(),
            password: String::new(),
        };
        assert_eq!(
            join.to_args(),
            vec!["--mp-join", "192.168.1.42:29170", "--mp-name", "Bob"]
        );

        let obs = MultiplayerLaunch {
            mode: MultiplayerLaunchMode::Observe {
                addr: "127.0.0.1:29170".into(),
            },
            player_name: String::new(),
            password: String::new(),
        };
        assert_eq!(obs.to_args(), vec!["--mp-observe", "127.0.0.1:29170"]);
    }
}
