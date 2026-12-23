//! Who is shown the map, and who may drag things on it.
//!
//! A device is known by its address, so everything rests on one thing: how to learn the real address behind a request. Behind DSM's reverse
//! proxy, nginx appends it as the last item of `X-Forwarded-For`. Everything to the left of that was sent by the client and can be forged.
//!
//! Lab reaches the NAS through the router's masquerade, that is from 192.168.88.1. So it may look at the map but not move things: that address
//! is on the list of exceptions.
//!
//! Who is shown the map changes by tick box (`audience`), so the doorman keeps no list of watchers: whoever asks hands him the one that
//! stands now.

use crate::addresses::{Address, Network};
use crate::letters::Letters;
use crate::said::{Part, Said};
use crate::tongue::Tongue;
use serde_json::{Value, json};
use std::net::Ipv6Addr;

/// What the doorman says to one request: yes or no, the device's address as far as it could be learnt, and why not.
#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    address: Option<Address>,
    reason: Option<Said>,
}

impl Verdict {
    /// Yes, to the device at this address.
    fn yes(address: Address) -> Self {
        Self { address: Some(address), reason: None }
    }

    /// No, and why: a phrase waiting for a language.
    fn no(address: Option<Address>, reason: Said) -> Self {
        Self { address, reason: Some(reason) }
    }

    /// Whether the answer is yes.
    pub fn allowed(&self) -> bool {
        self.reason.is_none()
    }

    /// The device's address as far as it could be learnt; `None` when it could not, and then the answer is no.
    pub fn address(&self) -> Option<Address> {
        self.address
    }

    /// Why not, as a phrase waiting for a language; `None` when the answer is yes.
    pub fn reason(&self) -> Option<&Said> {
        self.reason.as_ref()
    }

    /// The verdict for the page, in the reader's language: `{"allowed", "address", "reason"}`. A yes has no reason, and the page has always been
    /// told an empty one.
    pub fn payload(&self, tongue: &Tongue) -> Value {
        let reason = self.reason.as_ref().map_or_else(String::new, |said| tongue.tell(said));
        json!({"allowed": self.allowed(), "address": self.address.map(|address| address.to_string()), "reason": reason})
    }
}

/// Who may see the map and who may move things on it, by the real address behind a request.
#[derive(Debug, Clone, PartialEq)]
pub struct Doorman {
    move_networks: Vec<Network>,
    deny: Vec<Network>,
    trusted_proxies: Vec<Network>,
}

impl Doorman {
    /// The networks that may move things (`move` in Python, a word Rust keeps for itself), the addresses that may not all the same, and the
    /// proxies whose `X-Forwarded-For` is believed.
    pub fn new(move_networks: Vec<Network>, deny: Vec<Network>, trusted_proxies: Vec<Network>) -> Self {
        Self { move_networks, deny, trusted_proxies }
    }

    /// Whether the device behind a request may look at the map. `show`: the networks the map is shown to now — the list changes by tick box,
    /// so it is asked for every time.
    pub fn may_see(&self, peer: &str, forwarded_for: Option<&str>, show: &[Network]) -> Verdict {
        self.decide(peer, forwarded_for, show, &[], Said::of("door.look"))
    }

    /// Whether the device behind a request may move things on the map.
    pub fn may_move(&self, peer: &str, forwarded_for: Option<&str>) -> Verdict {
        self.decide(peer, forwarded_for, &self.move_networks, &self.deny, Said::of("door.move"))
    }

    /// No address, no; an address denied, no, whatever lets it in; one outside the networks, no, with the list it is not on.
    fn decide(&self, peer: &str, forwarded_for: Option<&str>, allowed: &[Network], denied: &[Network], what: Said) -> Verdict {
        let Some(address) = self.address(peer, forwarded_for) else {
            return Verdict::no(None, Said::of("door.no-address"));
        };
        if Self::inside(&address, denied) {
            let reason = Said::of("door.not-from-here").with("address", address.to_string()).with("what", what);
            return Verdict::no(Some(address), reason);
        }
        if !Self::inside(&address, allowed) {
            let listed: Vec<String> = allowed.iter().map(Network::to_string).collect();
            let place = if listed.is_empty() { Part::Phrase(Said::of("door.empty-list")) } else { Part::Text(listed.join(", ")) };
            let reason =
                Said::of("door.wrong-network").with("address", address.to_string()).with("what", what).with("where", place);
            return Verdict::no(Some(address), reason);
        }
        Verdict::yes(address)
    }

    /// The device behind a request: the peer itself, or — when the peer is a trusted proxy and names someone — the last entry of
    /// `X-Forwarded-For`, the one the proxy appended. An empty header names nobody. `None` when the address cannot be told.
    pub fn address(&self, peer: &str, forwarded_for: Option<&str>) -> Option<Address> {
        let peer = Self::parse(peer)?;
        match forwarded_for {
            Some(forwarded) if !forwarded.is_empty() && Self::inside(&peer, &self.trusted_proxies) => {
                Self::parse(forwarded.rsplit(',').next()?)
            }
            _ => Some(peer),
        }
    }

    /// The address a text names, spaces around it left out; an IPv4 address in IPv6 disguise is the IPv4 one. An IPv6 scope (`fe80::1%eth0`)
    /// is what `Address` does not read and `ipaddress` does: it is read here and dropped, since no network looks at it.
    fn parse(text: &str) -> Option<Address> {
        let text = Letters::strip(text);
        match text.split_once('%') {
            None => Address::parse(text),
            Some((bare, scope)) if !scope.is_empty() && !scope.contains('%') && bare.parse::<Ipv6Addr>().is_ok() => {
                Address::parse(bare)
            }
            Some(_) => None,
        }
    }

    /// Whether the address lies in one of the networks: never in one of the other version.
    fn inside(address: &Address, networks: &[Network]) -> bool {
        networks.iter().any(|network| network.contains(address))
    }
}

#[cfg(test)]
#[path = "access_tests.rs"]
mod tests;
