//! Host bind interface detection and smart authentication mode defaults.

use std::fmt;
use std::net::Ipv4Addr;

/// Authentication mode for a hosted multiplayer session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HostAuthMode {
    /// Auto-generated 6-digit numeric PIN (default for LAN / All LAN).
    #[default]
    Pin,
    /// User-supplied password (default for Tailscale / VPN / non-LAN).
    Password,
    /// No password required (default for localhost only).
    Yolo,
}

impl HostAuthMode {
    /// Plain English display label for UI controls.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pin => "PIN",
            Self::Password => "Password",
            Self::Yolo => "YOLO (No Password)",
        }
    }
}

impl fmt::Display for HostAuthMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Classification of a host bind address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindKind {
    /// `0.0.0.0` (all interfaces, restricted to LAN by default).
    AllLan,
    /// Private LAN IPv4 address (not VPN/Tailscale).
    Lan,
    /// Tailscale CGNAT range (`100.64.0.0/10`) or interface named `tailscale*`.
    Tailscale,
    /// Non-LAN, VPN, tunnel, or virtual interface IPv4 address.
    Other,
    /// Loopback (`127.0.0.1`).
    Localhost,
}

/// A selectable bind address preset for hosting a multiplayer session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindPreset {
    pub kind: BindKind,
    pub label: String,
    pub ip: Ipv4Addr,
    pub lan_only: bool,
}

impl BindPreset {
    /// Recommended default auth mode for this bind interface.
    pub const fn default_auth_mode(&self) -> HostAuthMode {
        match self.kind {
            BindKind::AllLan | BindKind::Lan => HostAuthMode::Pin,
            BindKind::Tailscale | BindKind::Other => HostAuthMode::Password,
            BindKind::Localhost => HostAuthMode::Yolo,
        }
    }
}

/// Name prefixes of VPN, tunnel, and virtual machine interfaces.
const VIRTUAL_PREFIXES: [&str; 15] = [
    "tun", "tap", "wg", "ppp", "zt", "utun", "ipsec", "docker", "veth", "virbr", "vmnet",
    "vboxnet", "br-", "cni", "podman",
];

/// Substrings of VPN and virtual interface names across platforms.
const VIRTUAL_WORDS: [&str; 15] = [
    "wireguard",
    "wintun",
    "vpn",
    "zerotier",
    "hamachi",
    "tap-windows",
    "nordlynx",
    "mullvad",
    "wsl",
    "virtualbox",
    "vmware",
    "default switch",
    "loopback",
    "warp",
    "netbird",
];

/// Returns `true` if `ip` is in Tailscale's CGNAT range (`100.64.0.0/10`).
pub const fn is_tailscale_ip(ip: Ipv4Addr) -> bool {
    let octets = ip.octets();
    octets[0] == 100 && (octets[1] & 0b1100_0000) == 64
}

fn is_vpn_or_virtual_name(name_lower: &str) -> bool {
    VIRTUAL_PREFIXES.iter().any(|p| name_lower.starts_with(p))
        || VIRTUAL_WORDS.iter().any(|w| name_lower.contains(w))
}

/// Classifies an IPv4 interface by name and address.
pub fn classify_interface(name: &str, ip: Ipv4Addr) -> BindKind {
    if ip.is_loopback() {
        return BindKind::Localhost;
    }
    if ip.is_unspecified() {
        return BindKind::AllLan;
    }
    let lower = name.to_ascii_lowercase();
    if is_tailscale_ip(ip) || lower.contains("tailscale") {
        return BindKind::Tailscale;
    }
    if is_vpn_or_virtual_name(&lower) {
        return BindKind::Other;
    }
    if ip.is_private() {
        return BindKind::Lan;
    }
    BindKind::Other
}

fn kind_sort_rank(kind: BindKind) -> u8 {
    match kind {
        BindKind::AllLan => 0,
        BindKind::Lan => 1,
        BindKind::Tailscale => 2,
        BindKind::Other => 3,
        BindKind::Localhost => 4,
    }
}

fn kind_tag(kind: BindKind) -> &'static str {
    match kind {
        BindKind::AllLan => "All LAN",
        BindKind::Lan => "LAN",
        BindKind::Tailscale => "Tailscale",
        BindKind::Other => "Other",
        BindKind::Localhost => "Localhost",
    }
}

/// Detects available IPv4 bind presets on this machine.
///
/// Always starts with `0.0.0.0` (`AllLan`, `lan_only: true`), followed by
/// detected non-loopback IPv4 interfaces classified as `Lan`, `Tailscale`, or
/// `Other`, and always ends with `127.0.0.1` (`Localhost`, `lan_only: true`).
pub fn detect_bind_presets() -> Vec<BindPreset> {
    let mut presets = vec![BindPreset {
        kind: BindKind::AllLan,
        label: "All LAN interfaces (0.0.0.0)".to_owned(),
        ip: Ipv4Addr::UNSPECIFIED,
        lan_only: true,
    }];

    push_interfaces(&mut presets);

    presets.push(BindPreset {
        kind: BindKind::Localhost,
        label: "Localhost only (127.0.0.1)".to_owned(),
        ip: Ipv4Addr::LOCALHOST,
        lan_only: true,
    });

    presets
}

/// One preset for each IPv4 interface that is up, sorted by kind and name.
#[cfg(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_vendor = "apple"
))]
fn push_interfaces(presets: &mut Vec<BindPreset>) {
    use if_addrs::{IfAddr, IfOperStatus};

    let mut detected: Vec<(u8, String, Ipv4Addr, BindPreset)> = Vec::new();
    for iface in if_addrs::get_if_addrs().unwrap_or_default() {
        if matches!(
            iface.oper_status,
            IfOperStatus::Down | IfOperStatus::NotPresent | IfOperStatus::LowerLayerDown
        ) {
            continue;
        }
        let IfAddr::V4(v4) = iface.addr else {
            continue;
        };
        let ip = v4.ip;
        if ip.is_loopback() || ip.is_unspecified() || ip.is_link_local() {
            continue;
        }
        let kind = classify_interface(&iface.name, ip);
        let lan_only = matches!(kind, BindKind::Lan);
        let label = format!("{} — {} ({})", iface.name, ip, kind_tag(kind));
        detected.push((
            kind_sort_rank(kind),
            iface.name.to_ascii_lowercase(),
            ip,
            BindPreset {
                kind,
                label,
                ip,
                lan_only,
            },
        ));
    }

    detected.sort_by(|a, b| (a.0, &a.1, a.2).cmp(&(b.0, &b.1, b.2)));
    let mut seen_ips = vec![Ipv4Addr::UNSPECIFIED, Ipv4Addr::LOCALHOST];
    for (_, _, ip, preset) in detected {
        if !seen_ips.contains(&ip) {
            seen_ips.push(ip);
            presets.push(preset);
        }
    }
}

/// Consoles do not list interfaces.
#[cfg(not(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_vendor = "apple"
)))]
fn push_interfaces(_presets: &mut Vec<BindPreset>) {}

/// Generates a 6-digit numeric PIN (`100000..=999999`) using `getrandom`.
#[cfg(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_vendor = "apple"
))]
pub fn generate_pin() -> String {
    let mut bytes = [0u8; 4];
    if getrandom::fill(&mut bytes).is_err() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0u128, |d| d.as_nanos());
        bytes = (nanos as u32).to_le_bytes();
    }
    let value = 100_000 + (u32::from_le_bytes(bytes) % 900_000);
    format!("{value:06}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tailscale_ip_range_detection() {
        assert!(is_tailscale_ip(Ipv4Addr::new(100, 64, 0, 1)));
        assert!(is_tailscale_ip(Ipv4Addr::new(100, 100, 100, 100)));
        assert!(is_tailscale_ip(Ipv4Addr::new(100, 127, 255, 254)));
        assert!(!is_tailscale_ip(Ipv4Addr::new(100, 63, 255, 255)));
        assert!(!is_tailscale_ip(Ipv4Addr::new(100, 128, 0, 0)));
        assert!(!is_tailscale_ip(Ipv4Addr::new(192, 168, 1, 10)));
    }

    #[test]
    fn classify_interface_handles_lan_tailscale_vpn_and_localhost() {
        assert_eq!(
            classify_interface("eth0", Ipv4Addr::new(192, 168, 1, 42)),
            BindKind::Lan
        );
        assert_eq!(
            classify_interface("wlan0", Ipv4Addr::new(10, 0, 0, 5)),
            BindKind::Lan
        );
        assert_eq!(
            classify_interface("utun3", Ipv4Addr::new(100, 99, 12, 34)),
            BindKind::Tailscale
        );
        assert_eq!(
            classify_interface("Tailscale0", Ipv4Addr::new(192, 168, 50, 1)),
            BindKind::Tailscale
        );
        assert_eq!(
            classify_interface("wg0", Ipv4Addr::new(10, 8, 0, 2)),
            BindKind::Other
        );
        assert_eq!(
            classify_interface("eth0", Ipv4Addr::new(203, 0, 113, 10)),
            BindKind::Other
        );
        assert_eq!(
            classify_interface("lo", Ipv4Addr::LOCALHOST),
            BindKind::Localhost
        );
        assert_eq!(
            classify_interface("any", Ipv4Addr::UNSPECIFIED),
            BindKind::AllLan
        );
    }

    #[test]
    fn preset_default_auth_mode_mapping() {
        let mk = |kind, ip, lan_only| BindPreset {
            kind,
            label: String::new(),
            ip,
            lan_only,
        };
        assert_eq!(
            mk(BindKind::AllLan, Ipv4Addr::UNSPECIFIED, true).default_auth_mode(),
            HostAuthMode::Pin
        );
        assert_eq!(
            mk(BindKind::Lan, Ipv4Addr::new(192, 168, 1, 2), true).default_auth_mode(),
            HostAuthMode::Pin
        );
        assert_eq!(
            mk(BindKind::Tailscale, Ipv4Addr::new(100, 80, 1, 2), false).default_auth_mode(),
            HostAuthMode::Password
        );
        assert_eq!(
            mk(BindKind::Other, Ipv4Addr::new(203, 0, 113, 5), false).default_auth_mode(),
            HostAuthMode::Password
        );
        assert_eq!(
            mk(BindKind::Localhost, Ipv4Addr::LOCALHOST, true).default_auth_mode(),
            HostAuthMode::Yolo
        );
    }

    #[test]
    fn detect_bind_presets_invariants() {
        let presets = detect_bind_presets();
        assert!(presets.len() >= 2);
        let first = &presets[0];
        assert_eq!(first.kind, BindKind::AllLan);
        assert_eq!(first.ip, Ipv4Addr::UNSPECIFIED);
        assert!(first.lan_only);
        assert_eq!(first.default_auth_mode(), HostAuthMode::Pin);

        let last = &presets[presets.len() - 1];
        assert_eq!(last.kind, BindKind::Localhost);
        assert_eq!(last.ip, Ipv4Addr::LOCALHOST);
        assert!(last.lan_only);
        assert_eq!(last.default_auth_mode(), HostAuthMode::Yolo);
    }

    #[cfg(any(
        windows,
        target_os = "linux",
        target_os = "android",
        target_vendor = "apple"
    ))]
    #[test]
    fn generate_pin_returns_six_ascii_digits() {
        for _ in 0..8 {
            let pin = generate_pin();
            assert_eq!(pin.len(), 6, "pin={pin:?}");
            assert!(pin.bytes().all(|b| b.is_ascii_digit()), "pin={pin:?}");
        }
    }
}
