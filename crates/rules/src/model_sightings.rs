//! Every sighting of a device: a lease, an ARP record, a VPN peer. One device is often seen twice, and the builder joins them.

use super::Seen;
use super::builder::Builder;
use super::reading::{Age, Netmap, Peer};
use crate::snapshot::BadSnapshot;
use std::collections::{HashMap, HashSet};

/// One sighting: where an address was met, how sure the router is, and the names it came with.
pub(super) struct Sighting {
    pub(super) ip: String,
    pub(super) interface: String,
    pub(super) online: bool,
    pub(super) mac: String,
    pub(super) name: String,
    pub(super) seen: Seen,
    pub(super) sure: bool,
    pub(super) last: String,
    pub(super) calls: String,
}

impl Builder<'_> {
    /// How long after a handshake a peer still counts as connected. WireGuard speaks up every couple of minutes while it carries
    /// anything, so a longer silence is a tunnel standing open and idle — which is not the same as somebody being there.
    const QUIET: u64 = 180;
    const WIREGUARD: &'static str = "interface/wireguard/peers";
    const NAT: &'static str = "ip/firewall/nat";
    const WIFI: &'static str = "interface/wifi/registration-table";

    /// Whoever is connected over WireGuard right now. They have no lease and no ARP record, and that is not an oversight: a tunnel is
    /// not an Ethernet segment. The router knows them only as peers — without this a phone on the VPN stands on nobody's map at all.
    pub(super) fn peers(&self) -> Vec<Sighting> {
        if self.snapshot.why_missing(Self::WIREGUARD).is_some() {
            return Vec::new();
        }
        let mut found = Vec::new();
        for row in self.snapshot.rows_if_any(Self::WIREGUARD) {
            if row.text("disabled") == "true" {
                continue;
            }
            let interface = row.text("interface");
            let ip = Peer::address(row.text("allowed-address"));
            if ip.is_empty() {
                continue;
            }
            let quiet = Age::seconds(row.text("last-handshake"));
            found.push(Sighting {
                ip,
                interface: interface.to_string(),
                online: quiet.is_some_and(|quiet| quiet <= Self::QUIET),
                mac: String::new(),
                name: Peer::name(row.text("comment"), interface),
                seen: Seen::Peer,
                sure: true,
                last: Age::spell(quiet),
                calls: String::new(),
            });
        }
        found
    }

    /// The DHCP leases. The caption on a lease outweighs the name a device reports for itself: a human wrote the caption on purpose,
    /// while a phone changes its host-name when it likes.
    pub(super) fn leases(&self) -> Result<Vec<Sighting>, BadSnapshot> {
        let mut servers: HashMap<String, String> = HashMap::new();
        for row in self.snapshot.rows("ip/dhcp-server")? {
            servers.insert(row.field("name")?.to_string(), row.field("interface")?.to_string());
        }
        let by_ip = self.dns_names()?;
        let mut found = Vec::new();
        for row in self.snapshot.rows("ip/dhcp-server/lease")? {
            let ip = Self::first_of(&[row.text("active-address"), row.text("address")]);
            if ip.is_empty() {
                continue;
            }
            // absent-ok: an address with no name in the router's DNS has none to give.
            let named = by_ip.get(ip).map(String::as_str).unwrap_or("");
            let calls = Self::first_of(&[row.text("host-name"), named]);
            found.push(Sighting {
                ip: ip.to_string(),
                // absent-ok: a lease of a server the router does not list stands by its address alone.
                interface: servers.get(row.text("server")).cloned().unwrap_or_default(),
                online: row.text("status") == "bound",
                mac: Self::first_of(&[row.text("mac-address"), row.text("active-mac-address")]).to_uppercase(),
                name: Self::first_of(&[row.text("comment"), calls]).to_string(),
                seen: Seen::Lease,
                sure: true,
                last: row.text("last-seen").to_string(),
                calls: calls.to_string(),
            });
        }
        Ok(found)
    }

    /// The ARP table. A neighbour on the provider's side is no device of this house — unless the network out there is a private one:
    /// then it is the yard beyond the gate, and lives in it.
    pub(super) fn arp(&mut self) -> Result<Vec<Sighting>, BadSnapshot> {
        let online_macs: HashSet<String> = self.wifi()?.into_iter().collect();
        let by_ip = self.dns_names()?;
        let beyond = self.beyond.as_ref().map(|beyond| beyond.interface.clone());
        let mut found = Vec::new();
        for row in self.snapshot.rows("ip/arp")? {
            let (ip, mac, interface, status) =
                (row.text("address"), row.text("mac-address").to_uppercase(), row.text("interface"), row.text("status"));
            if ip.is_empty() || (self.wan.contains(interface) && beyond.as_deref() != Some(interface)) {
                continue;
            }
            if status == "failed" || status == "incomplete" {
                // The router asked and nobody answered: a record of a question, not a dweller.
                continue;
            }
            // "stale" means the router saw it once and has not asked again since. By itself that does not put the device here: either a
            // fresh answer or the Wi-Fi list must confirm it. Otherwise a guest who left goes on living in the castle as a memory.
            let fresh = status != "stale";
            // absent-ok: an address with no name in the router's DNS has none to give.
            let named = by_ip.get(ip).cloned().unwrap_or_default();
            found.push(Sighting {
                ip: ip.to_string(),
                interface: interface.to_string(),
                online: (row.text("complete") == "true" && fresh) || online_macs.contains(&mac),
                mac,
                name: named.clone(),
                seen: Seen::Arp,
                sure: fresh,
                last: String::new(),
                calls: named,
            });
        }
        Ok(found)
    }

    /// The MACs of the Wi-Fi clients. No table, no conclusion: we stay silent rather than say "nobody", and say why aloud.
    fn wifi(&mut self) -> Result<Vec<String>, BadSnapshot> {
        if let Some(why) = self.snapshot.why_missing(Self::WIFI) {
            let said = Self::no_wifi(why);
            self.puzzle(said);
            return Ok(Vec::new());
        }
        Ok(self.snapshot.rows(Self::WIFI)?.iter().map(|row| row.text("mac-address").to_uppercase()).collect())
    }

    /// The router's static names, by the address they lead to: the first name of an address wins.
    fn dns_names(&self) -> Result<HashMap<String, String>, BadSnapshot> {
        let mut names = HashMap::new();
        for row in self.snapshot.rows("ip/dns/static")? {
            let (address, name) = (row.text("address"), row.text("name"));
            if !address.is_empty() && !name.is_empty() && !names.contains_key(address) {
                names.insert(address.to_string(), name.to_string());
            }
        }
        Ok(names)
    }

    /// The addresses the router shows this one as to the rest of the network. A srcnat netmap rule maps a whole range onto another one
    /// one-to-one. Only a rule naming one interface is read: a rule that picks its traffic by a list, or by anything else, may or may
    /// not touch this address, and a map that guesses is worse than a map that keeps quiet.
    pub(super) fn netmapped(&self, ip: &str, segment: &str) -> Vec<String> {
        let mut shown: Vec<String> = Vec::new();
        for row in self.snapshot.rows_if_any(Self::NAT) {
            if row.text("action") != "netmap" || row.text("chain") != "srcnat" {
                continue;
            }
            if row.text("disabled") == "true" || row.text("in-interface") != segment {
                continue;
            }
            // absent-ok: a castle of this key always is: the sighting was just placed in it.
            let source = self.segments().iter().find(|one| one.key == segment).map(|one| one.network.as_str()).unwrap_or("");
            let mapped = Netmap::shift(ip, Self::first_of(&[row.text("src-address"), source]), row.text("to-addresses"));
            if !mapped.is_empty() && !shown.contains(&mapped) {
                shown.push(mapped);
            }
        }
        shown
    }

    /// The first text that is not empty, as Python's `a or b` reads it; "" when all are.
    fn first_of<'t>(texts: &[&'t str]) -> &'t str {
        texts.iter().copied().find(|text| !text.is_empty()).unwrap_or("")
    }
}
