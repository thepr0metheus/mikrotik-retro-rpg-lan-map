//! How the router's words are read where the model meets them: a span of time, a netmap rule's ranges, a VPN peer's address and name.

use crate::addresses::{Address, Network};
use crate::letters::Letters;
use crate::pattern::Pattern;
use regex::Regex;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::LazyLock;

/// The router writes a span as 1w2d03:04:05, as 1w2d3h4m5s, or as plain 00:00:16 — the menu decides, not the value. Both ways are read,
/// and only one of them is ever written back.
static SPAN: LazyLock<Regex> = LazyLock::new(|| Pattern::of(r"([0-9]+)([wdhms])"));
static CLOCK: LazyLock<Regex> = LazyLock::new(|| Pattern::of(r"([0-9]+):([0-9]+):([0-9]+)"));

/// How long ago, as the router says it and as the map writes it.
pub struct Age;

impl Age {
    /// The units, largest first, with their seconds.
    const UNITS: [(char, u64); 5] = [('w', 604_800), ('d', 86_400), ('h', 3_600), ('m', 60), ('s', 1)];

    /// How long ago the router says that was, in seconds; `None` when it does not say at all.
    pub fn seconds(span: &str) -> Option<u64> {
        let mut text = Letters::strip(span);
        if text.is_empty() {
            return None;
        }
        let mut count = 0u64;
        if let Some(clock) = CLOCK.captures(text) {
            // absent-ok: the pattern takes digits only, so a part that is not a number cannot be.
            let number = |at: usize| clock.get(at).and_then(|part| part.as_str().parse::<u64>().ok()).unwrap_or(0);
            count = number(1) * 3_600 + number(2) * 60 + number(3);
            text = clock.get(0).map_or(text, |whole| text.get(..whole.start()).unwrap_or(text));
        }
        let rest: u64 = SPAN
            .captures_iter(text)
            .filter_map(|part| {
                let number = part.get(1)?.as_str().parse::<u64>().ok()?;
                let unit = part.get(2)?.as_str().chars().next()?;
                Self::UNITS.iter().find(|(name, _)| *name == unit).map(|(_, size)| number * size)
            })
            .sum();
        Some(count + rest)
    }

    /// A span written the one way the map writes them: the two largest units, no more. Nothing for no span.
    pub fn spell(count: Option<u64>) -> String {
        let Some(mut left) = count else {
            return String::new();
        };
        let mut said: Vec<String> = Vec::new();
        for (unit, size) in Self::UNITS {
            if left >= size {
                said.push(format!("{}{unit}", left / size));
                left %= size;
            }
        }
        let two: String = said.into_iter().take(2).collect();
        if two.is_empty() { "0s".to_string() } else { two }
    }
}

/// A srcnat netmap rule: one range shown to the rest of the network as another.
pub struct Netmap;

impl Netmap {
    /// The same host in another range: netmap keeps the host part and changes the network. Only between ranges of the same size —
    /// 192.168.216.3 out of a /24 into a /24 is 192.168.100.3, and there is nothing to guess. Netmap between ranges of different sizes
    /// means something else, and the map says nothing rather than something made up.
    pub fn shift(ip: &str, source: &str, target: &str) -> String {
        let (Some(one), Ok(from), Ok(to)) = (Self::exact(ip), Network::parse(source), Network::parse(target)) else {
            return String::new();
        };
        if !from.contains(&Address::from(one)) || from.first().is_ipv4() != to.first().is_ipv4() || from.prefix() != to.prefix() {
            return String::new();
        }
        match (one, from.first(), to.first()) {
            (IpAddr::V4(one), IpAddr::V4(from), IpAddr::V4(to)) => {
                Ipv4Addr::from(u32::from(to).wrapping_add(u32::from(one).wrapping_sub(u32::from(from)))).to_string()
            }
            (IpAddr::V6(one), IpAddr::V6(from), IpAddr::V6(to)) => {
                Ipv6Addr::from(u128::from(to).wrapping_add(u128::from(one).wrapping_sub(u128::from(from)))).to_string()
            }
            _ => String::new(),
        }
    }

    /// An address exactly as written: no spaces around it, no v4 inside a v6.
    fn exact(text: &str) -> Option<IpAddr> {
        text.parse::<IpAddr>().ok()
    }
}

/// A WireGuard peer, as the router lists it.
pub struct Peer;

impl Peer {
    /// The one address a peer answers to. A peer may be allowed a whole range — that is a road to a network behind it, not a device. Then
    /// it is nobody in particular, and the map keeps quiet rather than draw a house for it.
    pub fn address(allowed: &str) -> String {
        for part in allowed.split(',') {
            let part = Letters::strip(part);
            let (address, bits) = part.split_once('/').unwrap_or((part, ""));
            if bits != "32" && !bits.is_empty() {
                continue;
            }
            if let Ok(IpAddr::V4(one)) = address.parse::<IpAddr>() {
                return one.to_string();
            }
        }
        String::new()
    }

    /// The name a human wrote on a peer, without the interface RouterOS puts in front of it. Back to Home names its peers
    /// "<interface> iPhone", and the interface is written across the map already — saying it twice in one caption tells nobody anything.
    pub fn name(comment: &str, interface: &str) -> String {
        let text = Letters::strip(comment);
        if interface.is_empty() {
            return text.to_string();
        }
        let (lower, prefix) = (text.to_lowercase(), interface.to_lowercase());
        if lower == prefix {
            // The whole comment is the interface: this peer was never given a name.
            return String::new();
        }
        if lower.starts_with(&format!("{prefix} ")) {
            let skip = interface.chars().count() + 1;
            return Letters::strip(&text.chars().skip(skip).collect::<String>()).to_string();
        }
        text.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_router_writes_a_span_two_ways_and_both_are_read() {
        assert_eq!(Age::seconds("00:00:16"), Some(16));
        assert_eq!(Age::seconds("1w2d03:04:05"), Some(788_645));
        assert_eq!(Age::seconds("22w20h31m31s"), Some(13_379_491));
        assert_eq!(Age::seconds(""), None);
    }

    #[test]
    fn a_span_is_written_back_the_one_way_the_map_writes_them() {
        assert_eq!(Age::spell(Some(16)), "16s");
        assert_eq!(Age::spell(Some(3661)), "1h1m");
        assert_eq!(Age::spell(Some(0)), "0s");
        assert_eq!(Age::spell(None), "");
    }

    #[test]
    fn netmap_keeps_the_host_and_never_guesses_between_sizes() {
        assert_eq!(Netmap::shift("192.168.216.3", "192.168.216.0/24", "192.168.100.0/24"), "192.168.100.3");
        assert_eq!(Netmap::shift("192.168.216.3", "192.168.216.0/24", "192.168.100.0/25"), "");
        assert_eq!(Netmap::shift("192.168.217.3", "192.168.216.0/24", "192.168.100.0/24"), "");
        assert_eq!(Netmap::shift("x", "192.168.216.0/24", "192.168.100.0/24"), "");
    }

    #[test]
    fn a_peer_is_one_v4_address_and_a_name_without_its_tunnel() {
        assert_eq!(Peer::address("192.168.216.3/32"), "192.168.216.3");
        assert_eq!(Peer::address("192.168.220.0/24"), "");
        assert_eq!(Peer::address("fd00::2/128, 192.168.216.4"), "192.168.216.4");
        assert_eq!(Peer::name("wg iPhone", "wg"), "iPhone");
        assert_eq!(Peer::name("WG", "wg"), "");
        assert_eq!(Peer::name("  laptop ", ""), "laptop");
    }
}
