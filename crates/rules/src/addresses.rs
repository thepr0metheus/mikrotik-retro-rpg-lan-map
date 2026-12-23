//! Addresses and networks, written and compared as the map always wrote and compared them.
//!
//! A network is an address and a prefix with the host's bits off: `192.168.88.5/24` is `192.168.88.0/24`. A network of one version
//! never holds an address of the other.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::str::FromStr;

/// An address as whoever asks gave it: one written as IPv6 that is an IPv4 address in disguise (`::ffff:192.168.1.5`) is that IPv4 one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Address(IpAddr);

impl Address {
    /// The address in `text`, spaces around it left out; `None` for anything else.
    pub fn parse(text: &str) -> Option<Self> {
        let ip = IpAddr::from_str(text.trim()).ok()?;
        Some(Self(match ip {
            IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
            IpAddr::V4(_) => ip,
        }))
    }

    /// The address itself.
    pub fn ip(&self) -> IpAddr {
        self.0
    }

    /// The blocks IANA sets aside from the internet, as Python's `ipaddress` lists them: an address in one of them, and in none of
    /// the exceptions, is private.
    const PRIVATE: [&'static str; 25] = [
        "0.0.0.0/8",
        "10.0.0.0/8",
        "127.0.0.0/8",
        "169.254.0.0/16",
        "172.16.0.0/12",
        "192.0.0.0/24",
        "192.0.0.170/31",
        "192.0.2.0/24",
        "192.168.0.0/16",
        "198.18.0.0/15",
        "198.51.100.0/24",
        "203.0.113.0/24",
        "240.0.0.0/4",
        "255.255.255.255/32",
        "::1/128",
        "::/128",
        "::ffff:0:0/96",
        "64:ff9b:1::/48",
        "100::/64",
        "2001::/23",
        "2001:db8::/32",
        "2002::/16",
        "3fff::/20",
        "fc00::/7",
        "fe80::/10",
    ];
    const NOT_PRIVATE: [&'static str; 8] = [
        "192.0.0.9/32",
        "192.0.0.10/32",
        "2001:1::1/128",
        "2001:1::2/128",
        "2001:3::/32",
        "2001:4:112::/48",
        "2001:20::/28",
        "2001:30::/28",
    ];

    /// Whether the address lies in a block set aside from the internet: the network behind a gate is drawn only when it is such.
    pub fn is_private(&self) -> bool {
        let within =
            |blocks: &[&str]| blocks.iter().filter_map(|block| Network::parse(block).ok()).any(|block| block.contains(self));
        within(&Self::PRIVATE) && !within(&Self::NOT_PRIVATE)
    }
}

impl From<IpAddr> for Address {
    fn from(ip: IpAddr) -> Self {
        Self(ip)
    }
}

impl fmt::Display for Address {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}", self.0)
    }
}

/// Why a text is no network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotANetwork(pub String);

/// A network: its first address and its prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Network {
    first: IpAddr,
    prefix: u8,
}

impl Network {
    /// `192.168.88.0/24`, `192.168.88.5/24` (the host's bits go), `192.168.88.0/255.255.255.0`, `192.168.88.5` (one address), `fd00::/8`.
    pub fn parse(text: &str) -> Result<Self, NotANetwork> {
        let refused = || NotANetwork(text.to_string());
        let (address, prefix) = text.split_once('/').map_or((text, None), |(address, prefix)| (address, Some(prefix)));
        let ip = IpAddr::from_str(address).map_err(|_| refused())?;
        let most = if ip.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            None => most,
            Some(digits) if !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) => {
                digits.parse::<u8>().ok().filter(|prefix| *prefix <= most).ok_or_else(refused)?
            }
            Some(mask) if ip.is_ipv4() => Self::mask_prefix(mask).ok_or_else(refused)?,
            Some(_) => return Err(refused()),
        };
        Ok(Self { first: Self::masked(ip, prefix), prefix })
    }

    /// A dotted mask's length: `255.255.255.0` is 24, a host mask `0.0.0.255` too; `None` for a mask with a hole in it.
    fn mask_prefix(mask: &str) -> Option<u8> {
        let bits = u32::from(Ipv4Addr::from_str(mask).ok()?);
        // A net mask first, as `ipaddress` tries it: `0.0.0.0` is the whole space, not one address.
        if bits.leading_ones() + bits.trailing_zeros() == 32 {
            return u8::try_from(bits.leading_ones()).ok();
        }
        (bits.leading_zeros() + bits.trailing_ones() == 32).then(|| u8::try_from(bits.leading_zeros()).ok()).flatten()
    }

    fn masked(ip: IpAddr, prefix: u8) -> IpAddr {
        match ip {
            IpAddr::V4(v4) => {
                // absent-ok: a shift by the whole width is the prefix 0, whose mask keeps nothing.
                let keep = u32::MAX.checked_shl(32 - u32::from(prefix)).unwrap_or(0);
                IpAddr::V4(Ipv4Addr::from(u32::from(v4) & keep))
            }
            IpAddr::V6(v6) => {
                // absent-ok: a shift by the whole width is the prefix 0, whose mask keeps nothing.
                let keep = u128::MAX.checked_shl(128 - u32::from(prefix)).unwrap_or(0);
                IpAddr::V6(Ipv6Addr::from(u128::from(v6) & keep))
            }
        }
    }

    /// Whether `address` lies in it: never an address of the other version.
    pub fn contains(&self, address: &Address) -> bool {
        address.0.is_ipv4() == self.first.is_ipv4() && Self::masked(address.0, self.prefix) == self.first
    }

    /// Its first address.
    pub fn first(&self) -> IpAddr {
        self.first
    }

    /// Its prefix.
    pub fn prefix(&self) -> u8 {
        self.prefix
    }
}

impl fmt::Display for Network {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}/{}", self.first, self.prefix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn net(text: &str) -> Network {
        Network::parse(text).unwrap()
    }

    #[test]
    fn a_network_is_written_with_the_hosts_bits_off() {
        for (text, shown) in [
            ("192.168.88.0/24", "192.168.88.0/24"),
            ("192.168.88.5/24", "192.168.88.0/24"),
            ("192.168.88.1", "192.168.88.1/32"),
            ("192.168.88.0/255.255.255.0", "192.168.88.0/24"),
            ("10.0.0.0/0.0.0.255", "10.0.0.0/24"),
            ("0.0.0.0/0", "0.0.0.0/0"),
            ("fd00::1/8", "fd00::/8"),
            ("::1", "::1/128"),
        ] {
            assert_eq!(net(text).to_string(), shown, "{text}");
        }
    }

    #[test]
    fn what_is_no_network_is_refused() {
        for text in ["", "192.168.88.0/33", "192.168.1.300", "nas", "192.168.88.0/255.0.255.0", "fd00::/x", "192.168.0.0/"] {
            assert!(Network::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn every_block_of_the_registries_reads_as_it_is_written() {
        for text in Address::PRIVATE.iter().chain(&Address::NOT_PRIVATE) {
            assert!(Network::parse(text).is_ok(), "{text}");
        }
    }

    #[test]
    fn a_network_holds_its_own_version_only_and_a_disguised_v4_is_v4() {
        let home = net("192.168.88.0/24");
        assert!(home.contains(&Address::parse(" 192.168.88.7 ").unwrap()));
        assert!(home.contains(&Address::parse("::ffff:192.168.88.7").unwrap()));
        assert!(!home.contains(&Address::parse("192.168.89.7").unwrap()));
        assert!(!net("::/0").contains(&Address::parse("192.168.88.7").unwrap()));
        assert!(Address::parse("not an address").is_none());
    }
}
