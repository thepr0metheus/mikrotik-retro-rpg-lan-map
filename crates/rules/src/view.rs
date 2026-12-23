//! What the page sees: castles, houses, roads and the journal, in one lump of JSON.
//!
//! Nothing is decided here afresh. The facts have been worked out by the model and the reader of rules; here they are laid out so that the
//! page has only to draw. That is why the picture can be checked without a browser: this lump is checked whole by a test, against the one
//! the Python map sent.
//!
//! This is also where codes become words. Everything inside the map travels as a code, and only here does it turn into a phrase in the
//! language that was asked for. Three codes stay codes on purpose — a road's width, a finding's kind and a device's kind — because the page
//! draws differently for each, and it says them in words out of the very same dictionary.
//!
//! A picture is worked out whole when it is made, so that whatever the snapshot cannot give is a refusal then, and the lump, the roads, the
//! network and the walks are all read from it afterwards without a second reckoning. How a road, a rule and a finding are laid out is
//! `roads`.

#[path = "view_roads.rs"]
mod roads;

use crate::atlas::Atlas;
use crate::changes::Changes;
use crate::destinations::Destinations;
use crate::memory::Memory;
use crate::model::{Device, Network, Segment};
use crate::overseas::Overseas;
use crate::roads::{Opening, Roads, Table};
use crate::said::Said;
use crate::snapshot::{BadSnapshot, Snapshot};
use crate::spans::Space;
use crate::sprites::Sprites;
use crate::tongue::Tongue;
use crate::traffic::{Ride, Traffic, Trip};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// One picture of the world for the page.
#[derive(Debug, Clone)]
pub struct View<'a> {
    network: Network,
    roads: Roads,
    atlas: &'a Atlas,
    sprites: &'a Sprites,
    /// The language every phrase in this picture is said in.
    tongue: &'a Tongue,
    /// What changed since the snapshot before, when there is one.
    changes: Changes,
    traffic: Traffic<'a>,
    /// The walks of the map's own addresses, told: address → its walks, by address.
    trips: BTreeMap<String, Vec<Trip>>,
    /// The far ends of those walks: the signpost's planks and the page of services.
    destinations: Destinations,
    /// How many rules of a table share one caption: when it is the only one there, searching by it is safe.
    comments: BTreeMap<(Table, String), usize>,
}

impl<'a> View<'a> {
    /// Castle colours in order. The atlas may name its own.
    pub const COLOURS: [&'static str; 6] = ["#1d9e75", "#7f77dd", "#f0a020", "#3f6fb5", "#d4537e", "#639922"];
    /// The yard beyond the gate is grey stone: not ours, and the colours are for our own.
    pub const OUTSIDE_COLOUR: &'static str = "#8b9099";
    /// How many far ends the signpost by the pier names: one plank each.
    pub const SIGNPOST: usize = 3;
    /// The handful of codes that are not addresses or numbers, and the words they are said by.
    pub const PLAIN: [(&'static str, &'static str); 4] = [
        (Space::NOBODY, "space.nobody"),
        (Space::NO_PORTS, "space.no-ports"),
        (Space::ANY_PORT, "space.any-port"),
        (Opening::ANY_PROTOCOL, "space.any"),
    ];

    /// The picture of `snapshot` named by `atlas`, drawn with `sprites`, compared with `before` when there is one, said in `tongue`, its far
    /// ends read against `overseas` and named past the router's cache by `memory`. What the snapshot cannot give as the map knows it — this
    /// one or the one before — is a refusal, never a picture with a hole in it. Nothing of either snapshot is kept: the picture holds what
    /// it worked out of them.
    pub fn of(
        snapshot: &Snapshot,
        atlas: &'a Atlas,
        sprites: &'a Sprites,
        before: Option<&Snapshot>,
        tongue: &'a Tongue,
        overseas: &Overseas,
        memory: &'a Memory,
    ) -> Result<Self, BadSnapshot> {
        let network = Network::of(snapshot, atlas)?;
        let roads = Roads::of(snapshot, &network)?;
        let changes = Changes::between(before, snapshot, atlas)?;
        let traffic = Traffic::of(snapshot, &network, memory)?;
        let trips = Self::told(&traffic, &network, tongue, overseas);
        let destinations = Destinations::of(&trips);
        let comments = Self::counted(snapshot);
        Ok(Self { network, roads, atlas, sprites, tongue, changes, traffic, trips, destinations, comments })
    }

    /// The walks of every address the map knows, the most frequent first, each told: who usually lives behind its door and who is at its
    /// far end. An address the map does not know walks in the rows of the roads alone.
    fn told(traffic: &Traffic<'_>, network: &Network, tongue: &Tongue, overseas: &Overseas) -> BTreeMap<String, Vec<Trip>> {
        let ours: BTreeSet<&str> = network.devices.iter().flat_map(|device| &device.seats).map(|seat| seat.ip.as_str()).collect();
        ours.into_iter()
            .map(|ip| {
                (ip.to_string(), traffic.walks(ip).into_iter().map(|walk| Trip::of(walk, tongue, overseas)).collect::<Vec<_>>())
            })
            .filter(|(_, trips)| !trips.is_empty())
            .collect()
    }

    /// How many rules of each table share each caption.
    fn counted(snapshot: &Snapshot) -> BTreeMap<(Table, String), usize> {
        let mut seen: BTreeMap<(Table, String), usize> = BTreeMap::new();
        for table in Table::EVERY {
            for row in snapshot.rows_if_any(table.path()) {
                let comment = row.text("comment");
                if !comment.is_empty() {
                    *seen.entry((table, comment.to_string())).or_default() += 1;
                }
            }
        }
        seen
    }

    // --- what the server reads besides the lump -----------------------------------------------------------------------------------

    /// The network of the snapshot: the castles and the devices.
    pub fn network(&self) -> &Network {
        &self.network
    }

    /// The roads of the snapshot.
    pub fn roads(&self) -> &Roads {
        &self.roads
    }

    /// The live connections, read.
    pub fn traffic(&self) -> &Traffic<'a> {
        &self.traffic
    }

    /// The walks of the map's own addresses, told, as `traffic.trips` holds them in the lump.
    pub fn trips(&self) -> &BTreeMap<String, Vec<Trip>> {
        &self.trips
    }

    /// The far ends of those walks, by the same reckoning as the signpost.
    pub fn destinations(&self) -> &Destinations {
        &self.destinations
    }

    /// The page of services from this picture: who the house goes to, when the snapshot was taken, and why there are no walks to read when
    /// there are none.
    pub fn houses(&self) -> Value {
        self.destinations.houses(&self.network.taken, &self.missing())
    }

    /// The language the picture is said in.
    pub fn tongue(&self) -> &Tongue {
        self.tongue
    }

    // --- the lump --------------------------------------------------------------------------------------------------------------------

    /// A code that stands for a word becomes one; an address or a port stays itself.
    pub fn word(&self, text: &str) -> String {
        match Self::PLAIN.iter().find(|(code, _)| *code == text) {
            Some((_, key)) => self.tongue.say(key, &[]),
            None => text.to_string(),
        }
    }

    /// The whole lump, as the page reads it.
    pub fn payload(&self) -> Value {
        let mut lump = Map::new();
        lump.insert("lang".into(), json!(self.tongue.code()));
        lump.insert("taken".into(), json!(self.network.taken));
        let segments = self.network.segments.iter().enumerate().map(|(order, segment)| self.segment(segment, order));
        lump.insert("segments".into(), segments.collect());
        lump.insert("devices".into(), self.network.devices.iter().map(|device| self.device(device)).collect());
        // What the owner wrote down about ports: what sits there and why it is open.
        lump.insert("ports".into(), Value::Object(self.atlas.ports().clone()));
        lump.insert("roads".into(), self.roads.roads.iter().map(|road| self.road(road)).collect());
        lump.insert("findings".into(), self.roads.findings.iter().map(|finding| self.finding(finding)).collect());
        let kinds = self.about_kinds();
        let notes = self.roads.notes.iter().chain(&self.network.puzzles).chain(&kinds);
        lump.insert("notes".into(), notes.map(|note| self.tongue.tell(note)).collect());
        lump.insert("ends".into(), json!({"internet": Roads::INTERNET, "router": Roads::ROUTER}));
        lump.insert("outpost".into(), self.outpost());
        lump.insert("changes".into(), self.what_changed());
        lump.insert("traffic".into(), self.who_walks());
        // The busiest far ends out in the world, by the same reckoning as the page of services: the signpost by the pier names them, and
        // leads to that page.
        let signpost = self.destinations.known.iter().take(Self::SIGNPOST).map(|one| one.who.as_str());
        lump.insert("signpost".into(), signpost.collect());
        Value::Object(lump)
    }

    /// The network beyond the gate; `null` when there is none. It is kept out of the castles on purpose: not ours.
    pub fn outpost(&self) -> Value {
        let Some(post) = &self.network.outpost else {
            return Value::Null;
        };
        let neighbours: Vec<Value> = post.neighbours.iter().map(|(ip, mac)| json!({"ip": ip, "mac": mac})).collect();
        json!({"interface": post.interface, "network": post.network, "ours": post.ours, "gate": post.gate, "neighbours": neighbours})
    }

    /// Who walks where: the roads walked, why there is nothing to read when there is not, and the walks of the map's own addresses.
    pub fn who_walks(&self) -> Value {
        let trips: Map<String, Value> =
            self.trips.iter().map(|(ip, trips)| (ip.clone(), trips.iter().map(Trip::payload).collect())).collect();
        json!({"rows": self.traffic.rows().iter().map(Ride::payload).collect::<Vec<_>>(), "missing": self.missing(), "trips": trips})
    }

    /// Why there are no walks to read, in words; empty when there is a table of them, which is how the page tells the two apart.
    fn missing(&self) -> String {
        match self.traffic.missing() {
            Some(why) => self.tongue.tell(why),
            None => String::new(),
        }
    }

    /// What changed since the snapshot before: when that one was taken, empty when there was none; each change as a sentence; and the same
    /// changes as the journal gathers them: what kind each is, what it happened to, and the device's key when that is a device.
    pub fn what_changed(&self) -> Value {
        let list = &self.changes.list;
        let lines: Vec<String> = list.iter().map(|change| self.tongue.tell(&change.said())).collect();
        let news: Vec<Value> = list
            .iter()
            .map(|change| json!({"kind": change.kind.code(), "what": self.tongue.tell_part(&change.what), "device": change.device}))
            .collect();
        json!({"before": self.changes.before, "lines": lines, "news": news})
    }

    /// A castle as the page draws it: its colour by its place among the castles, unless the atlas names one.
    pub fn segment(&self, segment: &Segment, order: usize) -> Value {
        // The yard beyond the gate is called so until the atlas names it: its interface name says nothing to a reader.
        let title = if segment.outside && segment.title == segment.key {
            self.tongue.say("outpost.title", &[])
        } else {
            segment.title.clone()
        };
        let colour = if segment.outside {
            Self::OUTSIDE_COLOUR
        } else {
            // absent-ok: the place is taken modulo the number of colours, so there is always one.
            Self::COLOURS.get(order % Self::COLOURS.len()).copied().unwrap_or(Self::OUTSIDE_COLOUR)
        };
        let named = self.atlas.segment(&segment.key).and_then(|named| named.get("colour")).cloned();
        json!({
            "key": segment.key, "title": title, "network": segment.network, "gateway": segment.gateway, "vlan": segment.vlan,
            "trusted": segment.trusted, "temporary": segment.temporary, "outside": segment.outside,
            "colour": named.unwrap_or_else(|| json!(colour)),
        })
    }

    /// A house as the page draws it, with what the atlas says of it and each of its seats.
    pub fn device(&self, device: &Device) -> Value {
        let keys: Vec<&str> =
            std::iter::once(device.key.as_str()).chain(device.seats.iter().map(|seat| seat.ip.as_str())).collect();
        let known = self.atlas.device(&keys);
        let seats: Vec<Value> = device
            .seats
            .iter()
            .map(|seat| {
                let seen: Vec<&str> = seat.seen.iter().map(|seen| seen.code()).collect();
                json!({"ip": seat.ip, "segment": seat.segment, "online": seat.online, "seen": seen, "last": seat.last})
            })
            .collect();
        json!({
            "key": device.key, "name": device.name, "kind": device.kind,
            "hidden": known.flag("hidden"), "pinned": known.flag("pinned"),
            // No kind at all is an ordinary house, which there is always a picture of.
            "known": device.kind.is_empty() || self.sprites.has(&device.kind),
            "online": device.online(), "homes": device.homes(), "twin": device.in_two_castles(), "seats": seats,
        })
    }

    /// A kind with no picture: we draw a house and say so out loud.
    pub fn about_kinds(&self) -> Vec<Said> {
        let kinds = self.sprites.unknown(self.network.devices.iter().map(|device| device.kind.as_str()));
        kinds.into_iter().map(|kind| Said::of("note.unknown-kind").with("kind", kind)).collect()
    }

    /// How many rules of a table share each caption: when it is the only one there, searching by it is safe.
    pub fn comments(&self) -> &BTreeMap<(Table, String), usize> {
        &self.comments
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "view_golden_tests.rs"]
mod golden;
