//! Where the map may knock: an address as Python's `ipaddress.ip_address` reads and writes it, and whether it lies at home, as its
//! `is_private`, `is_loopback` and `is_unspecified` judge — the registries of special addresses are `Address`'s.
//!
//! `rules::Address` reads an address the way a request names one, spaces forgiven and a disguised IPv4 address taken for the IPv4 one; a
//! knock is answered with the address exactly as the asker wrote it, or refused, so this reading is its own.

use crate::addresses::Address;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::str::FromStr;

/// An address as `ip_address` takes it: the text exactly, no spaces around it; an IPv6 one may name its zone (`fe80::1%eth0`). One that is
/// an IPv4 address in disguise (`::ffff:192.168.88.5`) is judged as that IPv4 address and written as it came.
pub(super) struct Spot {
    ip: IpAddr,
    zone: Option<String>,
}

impl Spot {
    /// The address in `text`, or `None` where `ip_address(text)` raises: IPv4 first, then IPv6 with a zone after `%`, if any — one zone,
    /// not empty.
    pub(super) fn read(text: &str) -> Option<Self> {
        if let Ok(v4) = Ipv4Addr::from_str(text) {
            return Some(Self { ip: IpAddr::V4(v4), zone: None });
        }
        let (address, zone) = match text.split_once('%') {
            Some((address, zone)) if !zone.is_empty() && !zone.contains('%') => (address, Some(zone.to_string())),
            Some(_) => return None,
            None => (text, None),
        };
        Some(Self { ip: IpAddr::V6(Ipv6Addr::from_str(address).ok()?), zone })
    }

    /// The address judged: an IPv4 address in disguise is that IPv4 address.
    fn judged(&self) -> IpAddr {
        match self.ip {
            IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(self.ip, IpAddr::V4),
            v4 => v4,
        }
    }

    /// Python's `is_private`, judged where every rule of addresses lives: `Address`.
    pub(super) fn is_private(&self) -> bool {
        Address::from(self.judged()).is_private()
    }

    /// Python's `is_loopback`: 127.0.0.0/8, or `::1`.
    pub(super) fn is_loopback(&self) -> bool {
        self.judged().is_loopback()
    }

    /// Python's `is_unspecified`: 0.0.0.0, or `::`.
    pub(super) fn is_unspecified(&self) -> bool {
        self.judged().is_unspecified()
    }
}

/// As Python's `str` writes it: an IPv6 address compressed, a disguised IPv4 one as `::ffff:a.b.c.d`, the zone after `%`.
impl fmt::Display for Spot {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.zone {
            Some(zone) => write!(out, "{}%{zone}", self.ip),
            None => write!(out, "{}", self.ip),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_written_as_python_writes_it() {
        // Each as python3.14 gives `str(ip_address(text))`.
        for (text, written) in [
            ("192.168.88.5", "192.168.88.5"),
            ("::ffff:c0a8:5805", "::ffff:192.168.88.5"),
            ("1:2:3:4:5:6:7::", "1:2:3:4:5:6:7:0"),
            ("::0.0.0.1", "::1"),
            ("0:0:0:0:0:0:0:0", "::"),
            ("2001:db8:0:0:1:0:0:1", "2001:db8::1:0:0:1"),
            ("2001:0:0:1::1", "2001:0:0:1::1"),
            ("FE80::A", "fe80::a"),
            ("fe80::1%eth0", "fe80::1%eth0"),
            ("::1.2.3.4", "::102:304"),
        ] {
            assert_eq!(Spot::read(text).unwrap().to_string(), written, "{text}");
        }
        for text in [
            " 192.168.88.5",
            "192.168.88.5 ",
            "fe80::1%",
            "fe80::1%a%b",
            "192.168.088.5",
            "::ffff:192.168.088.5",
            "",
            "192.168.88.5/32",
        ] {
            assert!(Spot::read(text).is_none(), "{text:?}");
        }
    }

    #[test]
    fn a_disguised_address_is_judged_as_the_ipv4_one() {
        // Each as python3.14 gives (is_private, is_loopback, is_unspecified).
        for (text, judged) in [
            ("::ffff:192.168.88.5", (true, false, false)),
            ("::ffff:127.0.0.1", (true, true, false)),
            ("::ffff:0.0.0.0", (true, false, true)),
            ("::ffff:8.8.8.8", (false, false, false)),
            ("::0.0.0.1", (true, true, false)),
            ("::", (true, false, true)),
            ("1:2:3:4:5:6:7::", (false, false, false)),
            ("100.64.0.1", (false, false, false)),
            ("192.0.0.9", (false, false, false)),
            ("192.0.0.8", (true, false, false)),
        ] {
            let spot = Spot::read(text).unwrap();
            assert_eq!((spot.is_private(), spot.is_loopback(), spot.is_unspecified()), judged, "{text}");
        }
    }
}
