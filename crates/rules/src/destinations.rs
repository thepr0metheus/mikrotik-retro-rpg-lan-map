//! Where the house goes: the far ends of the live walks, named wherever that can be done.
//!
//! The services page shows this and nothing else: who is known and how, who is not known at all, and who of the house goes to each. Nothing
//! on it is typed by hand — every name comes from the router's own answers, now or remembered, or from the map's table of houses. What none
//! of them can name is listed as exactly that, and never passed over.

use crate::overseas::{By, Overseas};
use crate::roads::Roads;
use crate::traffic::Trip;
use serde_json::{Map, Value, json};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// Who of the house goes to a far end: a source address → how many connections are its own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Visitors(BTreeMap<String, usize>);

impl Visitors {
    fn add(&mut self, ip: &str, many: usize) {
        *self.0.entry(ip.to_string()).or_default() += many;
    }

    /// How many connections go there, everybody's together.
    pub fn connections(&self) -> usize {
        self.0.values().sum()
    }

    /// As the page reads them, the busiest first: `[{"ip", "count"}]`.
    pub fn payload(&self) -> Value {
        let mut ranked: Vec<(&String, &usize)> = self.0.iter().collect();
        ranked.sort_by_key(|(_, count)| Reverse(**count));
        ranked.into_iter().map(|(ip, count)| json!({"ip": ip, "count": count})).collect()
    }
}

/// A far end something can name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    /// Who: a house, or the domain somebody registered.
    pub who: String,
    /// The surest way any of its walks was known.
    pub by: By,
    /// How many distinct addresses it answered at.
    pub addresses: usize,
    /// Who goes there.
    pub visitors: Visitors,
}

impl Known {
    /// As the page reads it: `{"who", "by", "count", "addresses", "visitors"}`.
    pub fn payload(&self) -> Value {
        json!({
            "who": self.who, "by": self.by.code(), "count": self.visitors.connections(), "addresses": self.addresses,
            "visitors": self.visitors.payload(),
        })
    }
}

/// A far end nothing can name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unknown {
    /// Its address.
    pub ip: String,
    /// Who goes there.
    pub visitors: Visitors,
}

impl Unknown {
    /// As the page reads it: `{"ip", "count", "visitors"}`.
    pub fn payload(&self) -> Value {
        json!({"ip": self.ip, "count": self.visitors.connections(), "visitors": self.visitors.payload()})
    }
}

/// One far end being gathered: who, how surely, at which addresses, and who goes there.
struct Gathered {
    who: String,
    by: By,
    addresses: BTreeSet<String>,
    visitors: Visitors,
}

impl Gathered {
    fn new(who: String, by: By) -> Self {
        Self { who, by, addresses: BTreeSet::new(), visitors: Visitors::default() }
    }

    /// One more walk here, from this address of the house, and how its far end is known.
    fn walked(&mut self, ip: &str, trip: &Trip, by: By) {
        self.by = Destinations::surer(self.by, by);
        self.addresses.insert(trip.walk.to.clone());
        self.visitors.add(ip, trip.walk.count);
    }
}

/// Who the house goes to, the busiest first, and whom nothing can name. The default is Python's empty one: nothing to list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Destinations {
    /// The far ends something names, the busiest first.
    pub known: Vec<Known>,
    /// The far ends nothing names, the busiest first, `UNKNOWN_MOST` of them at most.
    pub unknown: Vec<Unknown>,
}

impl Destinations {
    /// The ways of knowing, the surest first. A line says the surest one among its walks.
    pub const SURE: [By; 3] = [By::Name, By::Memory, By::Block];
    /// How many unknown addresses the page is handed. Beyond that it is a log, not a list.
    pub const UNKNOWN_MOST: usize = 40;

    /// From the picture's walks: a source address → the walks it makes, as the view lays them out.
    pub fn of(trips: &BTreeMap<String, Vec<Trip>>) -> Self {
        // In the order first met: of two equally busy whose names differ only in case, the one met first stays first, as Python kept them.
        let mut known: Vec<Gathered> = Vec::new();
        let mut unknown: BTreeMap<&str, Visitors> = BTreeMap::new();
        for (ip, trip) in trips.iter().flat_map(|(ip, walks)| walks.iter().map(move |trip| (ip, trip))) {
            if trip.walk.road != Roads::INTERNET {
                continue; // an address at home is named by whoever lives at it
            }
            let Some((who, by)) = Self::called(trip) else {
                unknown.entry(&trip.walk.to).or_default().add(ip, trip.walk.count);
                continue;
            };
            if let Some(one) = known.iter_mut().find(|one| one.who == who) {
                one.walked(ip, trip, by);
            } else {
                let mut one = Gathered::new(who, by);
                one.walked(ip, trip, by);
                known.push(one);
            }
        }
        known.sort_by_cached_key(|one| (Reverse(one.visitors.connections()), one.who.to_lowercase()));
        let mut unknown: Vec<(&str, Visitors)> = unknown.into_iter().collect();
        unknown.sort_by_key(|(_, visitors)| Reverse(visitors.connections()));
        Self {
            known: known
                .into_iter()
                .map(|one| Known { who: one.who, by: one.by, addresses: one.addresses.len(), visitors: one.visitors })
                .collect(),
            unknown: unknown
                .into_iter()
                .take(Self::UNKNOWN_MOST)
                .map(|(ip, visitors)| Unknown { ip: ip.to_string(), visitors })
                .collect(),
        }
    }

    /// The surer of two ways of knowing, by `SURE`; the first when they are equally sure.
    fn surer(one: By, other: By) -> By {
        let rank = |by: By| Self::SURE.iter().position(|sure| *sure == by);
        if rank(other) < rank(one) { other } else { one }
    }

    /// Who a walk goes to and how that is known; `None` when nothing knows.
    ///
    /// In the order the map itself signs a walk. A house named by a name, now or remembered, comes first: "YouTube" rather than a CDN's
    /// hostname. Then the name alone, grouped by the domain somebody registered, so that a hundred hostnames of one service make one line.
    /// The house guessed from the block comes last: a name was given to this very address, the block only to the street it stands in.
    pub fn called(trip: &Trip) -> Option<(String, By)> {
        if let (Some(house), Some(by @ (By::Name | By::Memory))) = (trip.whose.house, trip.whose.by) {
            return Some((house.to_string(), by));
        }
        if let Some(name) = trip.walk.called.name() {
            let by = if trip.walk.called.remembered() { By::Memory } else { By::Name };
            // A name of dots alone leaves no domain: nothing knows the far end, and the block is not asked after a name, as it never was.
            return Some((Overseas::domain(name), by)).filter(|(who, _)| !who.is_empty());
        }
        trip.whose.house.map(|house| (house.to_string(), By::Block))
    }

    /// As the page reads it: `{"known": [...], "unknown": [...]}`.
    pub fn payload(&self) -> Value {
        Value::Object(self.fields())
    }

    fn fields(&self) -> Map<String, Value> {
        let mut fields = Map::new();
        fields.insert("known".into(), self.known.iter().map(Known::payload).collect());
        fields.insert("unknown".into(), self.unknown.iter().map(Unknown::payload).collect());
        fields
    }

    /// The page of services: these lists, when the snapshot they come from was taken, and why there was nothing to look at — empty only
    /// when the lists are the truth. Two empty lists may mean nobody is out there, or that there is nothing to look at, and `missing` tells
    /// the two apart.
    pub fn houses(&self, taken: &str, missing: &str) -> Value {
        let mut fields = self.fields();
        fields.insert("taken".into(), json!(taken));
        fields.insert("missing".into(), json!(missing));
        Value::Object(fields)
    }
}

#[cfg(test)]
#[path = "destinations_tests.rs"]
mod tests;
