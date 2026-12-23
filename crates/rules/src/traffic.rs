//! Who is walking right now: the live connections the router holds in memory.
//!
//! Roads answer the question "who may call". This is about who is calling: carts will roll along the roads, and it will be plain which of
//! them are used and which stand empty.
//!
//! Held in memory is not the same as walking, though. The router forgets an established TCP connection only a whole day after its last
//! packet, so the table is full of journeys whose traveller went home long ago. Whether somebody is here the map decides once, by the seats;
//! a connection of a device that is known to have left is not a walk, whatever the table keeps.
//!
//! A connection inside one castle the router does not see at all — it goes past him. So it is not here either: the map shows what the
//! router knows and keeps quiet about what he cannot.
//!
//! Here is the reading of the table; what one walk is and how the picture tells it is `walk`.

#[path = "traffic_walk.rs"]
mod walk;

use crate::letters::Letters;
use crate::memory::Memory;
use crate::model::{Device, Network};
use crate::roads::Roads;
use crate::said::{Part, Said};
use crate::snapshot::{BadSnapshot, Row, Snapshot};
use crate::spans::Space;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;

pub use walk::{Called, Ride, Rider, Trip, Walk};

/// Whose an address is: the castles' ranges in their order, and the router's own addresses.
#[derive(Debug, Clone, PartialEq)]
pub struct Homes {
    castles: Vec<(String, Space)>,
    gates: BTreeSet<String>,
}

impl Homes {
    /// The castles of a network. One whose network cannot be read is a snapshot the map cannot read, as it is for the roads.
    pub fn of(network: &Network) -> Result<Self, BadSnapshot> {
        let castles = network
            .segments
            .iter()
            .map(|segment| match Space::addresses(&segment.network) {
                Ok(space) => Ok((segment.key.clone(), space)),
                Err(error) => {
                    Err(BadSnapshot(format!("ip/address: «{}» of {} cannot be read: {error}", segment.network, segment.key)))
                }
            })
            .collect::<Result<_, _>>()?;
        // The router's own addresses, so that talking to him is not mistaken for walking into the network he stands in. Every one of them
        // lives inside a castle's range.
        let gates = network
            .segments
            .iter()
            .filter(|segment| !segment.gateway.is_empty())
            .map(|segment| segment.gateway.clone())
            .collect();
        Ok(Self { castles, gates })
    }

    /// Whose address this is: nobody's (`Roads::SHOUT`), the router's own, a castle's, or the world's. `None` means the address could not
    /// be read. Python's `Traffic.where`, a word Rust keeps for itself.
    ///
    /// A shout comes first: 224.0.0.251 is no more a place in the sea than 255.255.255.255 is, and taken for one it would send a cart out
    /// over the water to meet nobody.
    ///
    /// Then the router. His address lies inside a castle's range — 192.168.88.1 is part of 192.168.88.0/24 — so by range alone he would pass
    /// for one of that castle's dwellers, and a conversation with him would be drawn as a journey into that castle.
    pub fn end(&self, address: &str) -> Option<&str> {
        if address.is_empty() {
            return None;
        }
        if Traffic::shouted(address) {
            return Some(Roads::SHOUT);
        }
        if self.gates.contains(address) {
            return Some(Roads::ROUTER);
        }
        let one = Space::addresses(address).ok()?;
        match self.castles.iter().find(|(_, space)| one.overlaps(space)) {
            Some((key, _)) => Some(key),
            None => Some(Roads::INTERNET),
        }
    }
}

/// One far end of an address's walks: to where, which end of which road that is, on which port and by which protocol. Ordered field by
/// field, as Python's tuple was: the walks of an address that are equally busy stand in this order.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Leg {
    to: String,
    road: String,
    port: String,
    protocol: String,
}

/// The live connections of one snapshot, read against its castles.
#[derive(Debug, Clone, PartialEq)]
pub struct Traffic<'a> {
    /// (from, to) → how many connections, in the order the roads were first met: of two equally busy roads, the one met first comes first,
    /// as Python's counter kept them.
    counts: Vec<((String, String), usize)>,
    /// (from, to) → address → how many connections. Who exactly rides this road.
    travellers: BTreeMap<(String, String), BTreeMap<String, usize>>,
    /// address → where it walks → how many connections, and which end of which road that address turned out to be.
    trips: BTreeMap<String, BTreeMap<Leg, usize>>,
    /// address → the name the router himself last resolved to it.
    names: BTreeMap<String, String>,
    /// Why there is no connection table; `None` when there is one.
    missing: Option<Said>,
    /// The names he gave before and his cache has since let go of.
    memory: &'a Memory,
}

impl<'a> Traffic<'a> {
    /// The router's table of live connections.
    pub const TABLE: &'static str = "ip/firewall/connection";
    /// The shout that belongs to no network at all. Multicast is asked about by its range.
    pub const EVERYBODY: &'static str = "255.255.255.255";
    /// How many riders we name: two or three carts ride a road anyway.
    pub const MOST: usize = 3;
    /// How many walks we name per address: the details must not turn into a bedsheet.
    pub const WALKS: usize = 12;

    /// The walks of one snapshot over its network, named by the router's cache and, past it, by `memory`. No table is said out loud, never
    /// drawn as nobody walking; a castle whose range cannot be read is a refusal.
    pub fn of(snapshot: &Snapshot, network: &Network, memory: &'a Memory) -> Result<Self, BadSnapshot> {
        let mut traffic = Self {
            counts: Vec::new(),
            travellers: BTreeMap::new(),
            trips: BTreeMap::new(),
            names: BTreeMap::new(),
            missing: None,
            memory,
        };
        if let Some(why) = snapshot.why_missing(Self::TABLE) {
            traffic.missing = Some(Said::of("traffic.no-table").with("why", Part::of_value(why)));
            return Ok(traffic);
        }
        if snapshot.table(Self::TABLE).is_none() {
            traffic.missing = Some(Said::of("traffic.not-taken"));
            return Ok(traffic);
        }
        let homes = Homes::of(network)?;
        let gone = Self::gone(&network.devices);
        for row in snapshot.rows(Self::TABLE)? {
            traffic.count(&row, &homes, &gone);
        }
        traffic.names = Self::named(snapshot);
        Ok(traffic)
    }

    /// One connection, counted where it belongs.
    fn count(&mut self, row: &Row<'_>, homes: &Homes, gone: &BTreeSet<String>) {
        let (from, to) = (Self::address(row, "src"), Self::address(row, "dst"));
        // A phone that dropped off the VPN an hour ago leaves its Telegram connections behind in the table for another day. Drawn, they
        // ride to the sea while the phone's own castle, rightly, stands empty — and the map argues with itself.
        if gone.contains(&from) || gone.contains(&to) {
            return;
        }
        let (Some(source), Some(target)) = (homes.end(&from), homes.end(&to)) else {
            return;
        };
        // A walk inside one's own castle the router does not see; when he does, it counts.
        let leg = Leg { to, road: target.to_string(), port: Self::port(row), protocol: row.text("protocol").to_string() };
        *self.trips.entry(from.clone()).or_default().entry(leg).or_default() += 1;
        // A walk with nobody at the far end is no journey: a shout is still a walk, and still worth showing next to the one who shouts, but
        // there is no road to draw.
        if source == target || source == Roads::SHOUT || target == Roads::SHOUT {
            return;
        }
        let pair = (source.to_string(), target.to_string());
        match self.counts.iter_mut().find(|(have, _)| *have == pair) {
            Some((_, count)) => *count += 1,
            None => self.counts.push((pair.clone(), 1)),
        }
        *self.travellers.entry(pair).or_default().entry(from).or_default() += 1;
    }

    /// The addresses the map knows, and knows to stand empty now.
    ///
    /// An address the map has never seen is not gone: it is unknown, and a connection from it is shown as the router reports it. Only a
    /// known absence silences a connection.
    pub fn gone(devices: &[Device]) -> BTreeSet<String> {
        let mut present: BTreeMap<&str, bool> = BTreeMap::new();
        for seat in devices.iter().flat_map(|device| &device.seats) {
            *present.entry(&seat.ip).or_insert(false) |= seat.online;
        }
        present.into_iter().filter(|(_, here)| !here).map(|(ip, _)| ip.to_string()).collect()
    }

    /// Who lives at each address, by the names the router resolved for us himself.
    ///
    /// He keeps a cache of every name the network asked him about, so a walk to 17.248.213.65 can be read as a walk to Apple without the map
    /// asking anybody anything. Nothing is looked up here: what the router never resolved stays a bare number, and a device that does its
    /// own resolving is invisible to this on purpose. A router that keeps no cache, or a cache not taken, names nobody.
    pub fn named(snapshot: &Snapshot) -> BTreeMap<String, String> {
        if snapshot.why_missing(Memory::CACHE).is_some() || snapshot.table(Memory::CACHE).is_none() {
            return BTreeMap::new();
        }
        Memory::resolved(snapshot.rows_if_any(Memory::CACHE).iter().map(Row::value))
    }

    /// An address's name: the router's answer now, or else the one he gave it before.
    ///
    /// The two are not equally sure, and the walk says which it carries: a name in his cache is a fact about this moment, a remembered one is
    /// what stood at that address lately.
    pub fn called(&self, address: &str) -> Called {
        if let Some(name) = self.names.get(address) {
            return Called::Now(name.clone());
        }
        match self.memory.name(address) {
            Some(name) => Called::Remembered(name.to_string()),
            None => Called::Unnamed,
        }
    }

    /// The destination port. The router writes it as its own field, or inside the address; "" when it is in neither.
    pub fn port(row: &Row<'_>) -> String {
        let named = Self::either(row, "dst-port", "orig-dst-port");
        if !named.is_empty() {
            return named.to_string();
        }
        let text = Self::either(row, "dst-address", "orig-dst-address");
        text.split_once(':').map_or_else(String::new, |(_, port)| Letters::strip(port).to_string())
    }

    /// The router writes the address with its port: 192.168.88.10:54321. We want the address. `side` is his word for the end: `src` or
    /// `dst`.
    pub fn address(row: &Row<'_>, side: &str) -> String {
        let text = Self::either(row, &format!("{side}-address"), &format!("orig-{side}-address"));
        Letters::strip(text.split(':').next().unwrap_or(text)).to_string()
    }

    /// The first of two fields that says something, as Python's `or` read them; "" when neither does.
    fn either<'r>(row: &Row<'r>, first: &str, second: &str) -> &'r str {
        let first = row.text(first);
        if first.is_empty() { row.text(second) } else { first }
    }

    /// Is this a shout to everybody at once — mdns, ssdp, a router calling for neighbours?
    ///
    /// A castle's own broadcast address is left to that castle on purpose: that is exactly where such a shout is heard, and the router sees
    /// it as a walk inside one yard. An address in IPv6's clothes is asked as the IPv4 one it wears, as Python asks it.
    pub fn shouted(address: &str) -> bool {
        if address == Self::EVERYBODY {
            return true;
        }
        match address.parse::<IpAddr>() {
            Ok(IpAddr::V4(one)) => one.is_multicast(),
            Ok(IpAddr::V6(one)) => one.to_ipv4_mapped().map_or_else(|| one.is_multicast(), |inside| inside.is_multicast()),
            Err(_) => false,
        }
    }

    /// Every road walked, the busiest first; of two equally busy, the one met first.
    pub fn rows(&self) -> Vec<Ride> {
        let mut busiest: Vec<&((String, String), usize)> = self.counts.iter().collect();
        busiest.sort_by_key(|(_, count)| Reverse(*count));
        busiest
            .into_iter()
            .map(|((source, target), count)| Ride {
                source: source.clone(),
                target: target.clone(),
                count: *count,
                who: self.who(source, target),
            })
            .collect()
    }

    /// Where this address walks right now, the most frequent first.
    ///
    /// Each walk carries the end of the road it belongs to, the same key the carts ride between. Whoever asks "what does this cart carry"
    /// has already been told the road; working the castle out again from the address would be the same answer twice, and the page has no
    /// business guessing at ranges.
    pub fn walks(&self, ip: &str) -> Vec<Walk> {
        let Some(found) = self.trips.get(ip) else {
            return Vec::new();
        };
        // In the order of the legs first, so that the stable sort leaves equally busy walks in it.
        let mut best: Vec<(&Leg, &usize)> = found.iter().collect();
        best.sort_by_key(|(_, count)| Reverse(**count));
        best.into_iter()
            .take(Self::WALKS)
            .map(|(leg, count)| Walk {
                to: leg.to.clone(),
                called: self.called(&leg.to),
                road: leg.road.clone(),
                port: leg.port.clone(),
                protocol: leg.protocol.clone(),
                count: *count,
            })
            .collect()
    }

    /// Who rides this road, the most talkative first. A cart takes its name from this list.
    pub fn who(&self, source: &str, target: &str) -> Vec<Rider> {
        let Some(found) = self.travellers.get(&(source.to_string(), target.to_string())) else {
            return Vec::new();
        };
        let mut best: Vec<(&String, &usize)> = found.iter().collect();
        best.sort_by_key(|(_, count)| Reverse(**count));
        best.into_iter().take(Self::MOST).map(|(ip, count)| Rider { ip: ip.clone(), count: *count }).collect()
    }

    /// (from, to) → how many connections, in the order the roads were first met.
    pub fn counts(&self) -> &[((String, String), usize)] {
        &self.counts
    }

    /// The addresses that walk anywhere, sorted.
    pub fn walkers(&self) -> Vec<&str> {
        self.trips.keys().map(String::as_str).collect()
    }

    /// address → the name the router himself last resolved to it.
    pub fn names(&self) -> &BTreeMap<String, String> {
        &self.names
    }

    /// Why there is no connection table; `None` when there is one.
    pub fn missing(&self) -> Option<&Said> {
        self.missing.as_ref()
    }
}

#[cfg(test)]
#[path = "traffic_tests.rs"]
mod tests;
