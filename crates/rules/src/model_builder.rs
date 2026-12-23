//! One building of the picture: it holds the snapshot, the atlas, the castles, and the puzzles met on the way.

use super::sightings::Sighting;
use super::{Device, Network, Outpost, Seat, Seen, Segment};
use crate::addresses::Address;
use crate::atlas::Atlas;
use crate::said::{Part, Said};
use crate::snapshot::{BadSnapshot, Snapshot};
use std::collections::{BTreeSet, HashMap, HashSet};

/// The private network beyond the gate: its interface, its network and our address in it.
pub(super) struct Beyond {
    pub(super) interface: String,
    pub(super) network: String,
    pub(super) ours: String,
}

/// The builder of one picture.
pub(super) struct Builder<'a> {
    pub(super) snapshot: &'a Snapshot,
    pub(super) atlas: &'a Atlas,
    segments: Vec<Segment>,
    pub(super) wan: HashSet<String>,
    pub(super) beyond: Option<Beyond>,
    puzzles: Vec<Said>,
}

/// Each device's seats so far, with how sure each sighting was, in the order devices were first met.
#[derive(Default)]
pub(super) struct Places {
    order: Vec<(String, Vec<(Seat, bool)>)>,
    names: HashMap<String, String>,
    calls: HashMap<String, String>,
}

impl<'a> Builder<'a> {
    /// The builder of this snapshot, its castles read first: everything else is placed in them.
    pub(super) fn new(snapshot: &'a Snapshot, atlas: &'a Atlas) -> Result<Self, BadSnapshot> {
        let wan = Self::wan_interfaces(snapshot)?;
        let mut builder = Self { snapshot, atlas, segments: Vec::new(), wan, beyond: None, puzzles: Vec::new() };
        builder.beyond = builder.find_beyond()?;
        builder.segments = builder.read_segments()?;
        Ok(builder)
    }

    /// The castles.
    pub(super) fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// What stayed unclear, in the order it was met.
    pub(super) fn puzzles(&self) -> Vec<Said> {
        self.puzzles.clone()
    }

    fn read_segments(&self) -> Result<Vec<Segment>, BadSnapshot> {
        let mut vlans: HashMap<String, i64> = HashMap::new();
        for row in self.snapshot.rows("interface/vlan")? {
            let id = row.field("vlan-id")?;
            let number = id.parse::<i64>().map_err(|_| BadSnapshot(format!("interface/vlan: «{id}» is no VLAN number")))?;
            vlans.insert(row.field("name")?.to_string(), number);
        }
        let lists = self.lists()?;
        let mut found = Vec::new();
        for row in self.snapshot.rows("ip/address")? {
            let interface = Self::interface(&row)?;
            // absent-ok: an interface in no list is in none, and the rules that look at lists pass it by.
            let in_lists = lists.get(interface).cloned().unwrap_or_default();
            if row.text("disabled") == "true" || in_lists.iter().any(|list| list == Network::WAN_LIST) {
                continue;
            }
            let (address, prefix) = Self::split(row.field("address")?);
            found.push(Segment {
                key: interface.to_string(),
                title: self.atlas.title(interface),
                network: format!("{}/{prefix}", row.field("network")?),
                gateway: address.to_string(),
                vlan: vlans.get(interface).copied(),
                trusted: self.atlas.trusted(interface),
                temporary: row.text("dynamic") == "true",
                lists: in_lists,
                outside: false,
            });
        }
        if let Some(beyond) = &self.beyond {
            found.push(Segment {
                key: beyond.interface.clone(),
                title: self.atlas.title(&beyond.interface),
                network: beyond.network.clone(),
                gateway: beyond.ours.clone(),
                vlan: None,
                trusted: false,
                temporary: false,
                // absent-ok: an interface in no list is in none, and the rules that look at lists pass it by.
                lists: lists.get(&beyond.interface).cloned().unwrap_or_default(),
                outside: true,
            });
        }
        Ok(found)
    }

    /// Each interface's lists, in the order the router gives them.
    fn lists(&self) -> Result<HashMap<String, Vec<String>>, BadSnapshot> {
        let mut lists: HashMap<String, Vec<String>> = HashMap::new();
        for row in self.snapshot.rows("interface/list/member")? {
            lists.entry(row.field("interface")?.to_string()).or_default().push(row.field("list")?.to_string());
        }
        Ok(lists)
    }

    /// The interface an address stands on: the actual one when the router names it.
    pub(super) fn interface<'r>(row: &crate::snapshot::Row<'r>) -> Result<&'r str, BadSnapshot> {
        match row.text("actual-interface") {
            "" => row.field("interface"),
            actual => Ok(actual),
        }
    }

    /// `192.168.88.1/24` → (`192.168.88.1`, `24`).
    fn split(address: &str) -> (&str, &str) {
        address.split_once('/').unwrap_or((address, ""))
    }

    /// The interfaces facing out: whatever is behind them is no longer our network.
    fn wan_interfaces(snapshot: &Snapshot) -> Result<HashSet<String>, BadSnapshot> {
        let mut wan = HashSet::new();
        for row in snapshot.rows("interface/list/member")? {
            if row.field("list")? == Network::WAN_LIST {
                wan.insert(row.field("interface")?.to_string());
            }
        }
        Ok(wan)
    }

    /// The network the house goes out through, when that one is private too; `None` when the real internet starts at the gate.
    fn find_beyond(&self) -> Result<Option<Beyond>, BadSnapshot> {
        for row in self.snapshot.rows("ip/address")? {
            let interface = Self::interface(&row)?;
            if !self.wan.contains(interface) || row.text("disabled") == "true" {
                continue;
            }
            let (address, prefix) = Self::split(row.field("address")?);
            if !Address::parse(address).is_some_and(|one| one.is_private()) {
                // The real internet is out there, or no address at all: nothing to show.
                continue;
            }
            let network = format!("{}/{prefix}", row.field("network")?);
            return Ok(Some(Beyond { interface: interface.to_string(), network, ours: address.to_string() }));
        }
        Ok(None)
    }

    /// A device's castle: by interface when it is known, otherwise by address. An address in no castle is a puzzle, said aloud.
    pub(super) fn segment_of(&mut self, ip: &str, interface: &str) -> String {
        let by_interface =
            self.segments.iter().find(|segment| segment.key == interface || (interface.is_empty() && segment.holds(ip)));
        // The interface may belong elsewhere: the address decides.
        let found = by_interface.or_else(|| self.segments.iter().find(|segment| segment.holds(ip)));
        match found {
            Some(segment) => segment.key.clone(),
            None => {
                self.puzzles.push(Said::of("puzzle.stray-address").with("ip", ip));
                String::new()
            }
        }
    }

    /// A puzzle met on the way.
    pub(super) fn puzzle(&mut self, said: Said) {
        self.puzzles.push(said);
    }

    /// The devices of every sighting, joined where they are plainly one, sorted by their castles and keys.
    pub(super) fn devices(&mut self) -> Result<Vec<Device>, BadSnapshot> {
        let mut places = Places::default();
        for sighting in self.peers() {
            self.place(&sighting, &mut places);
        }
        for sighting in self.leases()? {
            self.place(&sighting, &mut places);
        }
        for sighting in self.arp()? {
            self.place(&sighting, &mut places);
        }
        let devices: Vec<Device> = places
            .order
            .iter()
            .map(|(key, seats)| {
                // absent-ok: a device nobody named and that names itself nothing has no name, and says so.
                let name = places.names.get(key).cloned().unwrap_or_default();
                // absent-ok: as above, for the name it gives itself.
                let calls = places.calls.get(key).cloned().unwrap_or_default();
                self.device(key, &name, Self::settled(seats), &calls)
            })
            .collect();
        let mut joined = self.join(devices);
        joined.sort_by(|one, other| (one.segments(), &one.key).cmp(&(other.segments(), &other.key)));
        Ok(joined)
    }

    /// One sighting in its castle, and in the castle a netmap rule shows it in.
    fn place(&mut self, sighting: &Sighting, places: &mut Places) {
        let segment = self.segment_of(&sighting.ip, &sighting.interface);
        if segment.is_empty() {
            return;
        }
        let key = if sighting.mac.is_empty() { sighting.ip.clone() } else { sighting.mac.clone() };
        let at = match places.order.iter().position(|(have, _)| *have == key) {
            Some(at) => at,
            None => {
                places.order.push((key.clone(), Vec::new()));
                places.order.len() - 1
            }
        };
        let seat = Seat {
            ip: sighting.ip.clone(),
            segment: segment.clone(),
            online: sighting.online,
            seen: vec![sighting.seen],
            last: sighting.last.clone(),
        };
        let mut seats = vec![(seat, sighting.sure)];
        // The router may show this address to the rest of the network as another one. Then the device stands in two networks at once —
        // where it lives, and where it is seen — and the map draws both and says which is which.
        for shown in self.netmapped(&sighting.ip, &segment) {
            let place = self.segment_of(&shown, "");
            if !place.is_empty() {
                let seat = Seat {
                    ip: shown,
                    segment: place,
                    online: sighting.online,
                    seen: vec![Seen::Netmap],
                    last: sighting.last.clone(),
                };
                seats.push((seat, sighting.sure));
            }
        }
        if let Some((_, have)) = places.order.get_mut(at) {
            have.extend(seats);
        }
        if !sighting.name.is_empty() && places.names.get(&key).is_none_or(String::is_empty) {
            places.names.insert(key.clone(), sighting.name.clone());
        }
        if !sighting.calls.is_empty() && places.calls.get(&key).is_none_or(String::is_empty) {
            places.calls.insert(key, sighting.calls.clone());
        }
    }

    /// A trace of a move is not yet a second home. An ARP record marked "stale" the router itself counts as not fresh: seen once, unsure
    /// now. While there is no other home we believe it — the device may simply be quiet. But if the same device is confirmed in another
    /// castle, the stale record is a memory of a former address, and it no longer counts as living there.
    pub(super) fn settled(places: &[(Seat, bool)]) -> Vec<Seat> {
        let firm: HashSet<&str> =
            places.iter().filter(|(seat, sure)| seat.online && *sure).map(|(seat, _)| seat.segment.as_str()).collect();
        places
            .iter()
            .map(|(seat, sure)| {
                if firm.is_empty() || *sure || firm.contains(seat.segment.as_str()) {
                    seat.clone()
                } else {
                    Seat { online: false, ..seat.clone() }
                }
            })
            .collect()
    }

    /// The device of one key: its seats merged by address, its name and kind from the atlas when the atlas has them.
    fn device(&self, key: &str, name: &str, seats: Vec<Seat>, calls: &str) -> Device {
        let mut keys: Vec<&str> = vec![key];
        keys.extend(seats.iter().map(|seat| seat.ip.as_str()));
        let known = self.atlas.device(&keys);
        let mut merged: Vec<Seat> = Vec::new();
        for seat in seats {
            match merged.iter_mut().find(|have| have.ip == seat.ip) {
                Some(same) => {
                    same.segment = seat.segment;
                    same.online = seat.online || same.online;
                    for seen in seat.seen {
                        if !same.seen.contains(&seen) {
                            same.seen.push(seen);
                        }
                    }
                    if !seat.last.is_empty() {
                        same.last = seat.last;
                    }
                }
                None => merged.push(seat),
            }
        }
        let name = if known.entry().is_some_and(|entry| entry.contains_key("name")) {
            Self::text_of(known.entry(), "name")
        } else {
            name.to_string()
        };
        Device { key: key.to_string(), name, kind: Self::text_of(known.entry(), "kind"), seats: merged, calls: calls.to_string() }
    }

    /// A field of an atlas record as text: "" when it is not there.
    fn text_of(entry: Option<&serde_json::Map<String, serde_json::Value>>, field: &str) -> String {
        match entry.and_then(|entry| entry.get(field)) {
            None => String::new(),
            Some(value) => match Part::of_value(value) {
                Part::Text(text) => text,
                Part::Phrase(said) => said.key().to_string(),
            },
        }
    }

    /// The network beyond the gate, when it is private; `None` when the internet starts there.
    pub(super) fn outpost(&self) -> Result<Option<Outpost>, BadSnapshot> {
        let Some(beyond) = &self.beyond else {
            return Ok(None);
        };
        let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
        for row in self.snapshot.rows("ip/arp")? {
            let address = row.text("address");
            if self.wan.contains(row.text("interface")) && !address.is_empty() && address != beyond.ours {
                seen.insert((address.to_string(), row.text("mac-address").to_uppercase()));
            }
        }
        Ok(Some(Outpost {
            interface: beyond.interface.clone(),
            network: beyond.network.clone(),
            ours: beyond.ours.clone(),
            gate: self.gate(),
            neighbours: seen.into_iter().collect(),
        }))
    }

    /// Who is in charge beyond the gate. There may be no route table — then we keep quiet.
    fn gate(&self) -> String {
        self.snapshot
            .rows_if_any("ip/route")
            .iter()
            .find(|row| row.text("dst-address") == "0.0.0.0/0" && !row.text("gateway").is_empty())
            .map(|row| row.text("gateway").split('%').next().unwrap_or_default().trim().to_string())
            // absent-ok: no route out is no gate to name, and the map keeps quiet.
            .unwrap_or_default()
    }

    /// A phrase of the wifi table's absence, as the snapshot gave its reason.
    pub(super) fn no_wifi(why: &serde_json::Value) -> Said {
        Said::of("puzzle.no-wifi").with("why", Part::of_value(why))
    }
}
