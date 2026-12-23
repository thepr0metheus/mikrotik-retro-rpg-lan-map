//! The names the router answers itself: its static DNS records, and where each of them leads.
//!
//! Every network's DHCP hands its devices a DNS server. Where that server is the router, the devices ask it for every name, and a static
//! record is what makes a name such as git.lan.example mean something at home. No other box in the network answers names, so the router's
//! list is the whole list.
//!
//! The page of names shows those records as the router holds them — nothing on it is typed by hand — grouped by the answer they give, and
//! says for each answer who on the map holds it: the router, a device, or nobody. Nobody is said out loud rather than passed over: the
//! device may be switched off and hold no lease, or be gone and have left its name behind.

use crate::letters::Letters;
use crate::snapshot::{BadSnapshot, Row, Snapshot};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// What the names ask of the map's picture of the network (`model::Network`): who sits at each address, and which castle is which. Only
/// this much, so that the names wait for nothing else of the model.
pub trait Picture {
    /// Every seat of every device, device by device and seat by seat: the seat's address, the device's name ("" for one that has none),
    /// and the key of the castle the seat is in.
    fn seats(&self) -> Vec<(&str, &str, &str)>;

    /// The title of the first castle whose key is `key`; `None` when no castle has it.
    fn title(&self, key: &str) -> Option<&str>;

    /// The title of the first castle that holds `ip`, by the address alone, as a castle's `holds` reads it: the text as written, so that
    /// an answer with a space in it stands in none; `None` when it stands in none of them.
    fn around(&self, ip: &str) -> Option<&str>;
}

/// The map's own picture of the network, as the names ask it.
impl Picture for crate::model::Network {
    fn seats(&self) -> Vec<(&str, &str, &str)> {
        self.devices
            .iter()
            .flat_map(|device| {
                device.seats.iter().map(move |seat| (seat.ip.as_str(), device.name.as_str(), seat.segment.as_str()))
            })
            .collect()
    }

    fn title(&self, key: &str) -> Option<&str> {
        self.segments.iter().find(|segment| segment.key == key).map(|segment| segment.title.as_str())
    }

    fn around(&self, ip: &str) -> Option<&str> {
        self.segments.iter().find(|segment| segment.holds(ip)).map(|segment| segment.title.as_str())
    }
}

/// One static record, in the router's own words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The name it answers for; for a pattern record, the pattern itself.
    pub name: String,
    /// A, AAAA, CNAME, FWD, TXT…: the router's type.
    pub kind: String,
    /// What it answers with: an address, a name, a server, a text. "" when the map does not know where the router keeps that type's
    /// answer.
    pub to: String,
    /// How long an asker may keep the answer, as the router writes it.
    pub ttl: String,
    /// What a human wrote on it.
    pub comment: String,
    /// The router holds it and does not answer with it.
    pub disabled: bool,
    /// A regular expression rather than one name: it answers for every name it matches.
    pub pattern: bool,
    /// It answers for the name and for every name under it.
    pub subdomains: bool,
}

impl Record {
    /// Where the router keeps each type's answer. A type missing here is shown without one: the map does not guess which field would
    /// hold it.
    pub const ANSWERS: [(&'static str, &'static str); 8] = [
        ("A", "address"),
        ("AAAA", "address"),
        ("CNAME", "cname"),
        ("FWD", "forward-to"),
        ("TXT", "text"),
        ("MX", "mx-exchange"),
        ("NS", "ns"),
        ("SRV", "srv-target"),
    ];
    /// The types that answer with an address: only those lead to somebody on the map.
    pub const ADDRESSES: [&'static str; 2] = ["A", "AAAA"];
    /// A record without a type is an A record: RouterOS 6 had no other kind, and 7 still calls A the default.
    pub const PLAIN: &'static str = "A";

    /// The record one row of the router's table holds.
    pub fn of(row: &Row<'_>) -> Self {
        let typed = row.text("type");
        let kind = if typed.is_empty() { Self::PLAIN } else { typed }.to_uppercase();
        // absent-ok: a type the map does not know has no answer rather than a guessed one.
        let to = Self::answer(&kind).map_or("", |field| row.text(field));
        let named = row.text("name");
        Self {
            name: if named.is_empty() { row.text("regexp") } else { named }.to_string(),
            to: to.to_string(),
            ttl: row.text("ttl").to_string(),
            comment: row.text("comment").to_string(),
            disabled: row.flag("disabled"),
            pattern: named.is_empty() && !row.text("regexp").is_empty(),
            subdomains: row.flag("match-subdomain"),
            kind,
        }
    }

    /// The field the router keeps a type's answer in; `None` for a type the map does not know.
    fn answer(kind: &str) -> Option<&'static str> {
        Self::ANSWERS.iter().find(|(known, _)| *known == kind).map(|(_, field)| *field)
    }

    /// It answers with an address, so somebody on the map may hold it.
    pub fn leads_home(&self) -> bool {
        Self::ADDRESSES.contains(&self.kind.as_str()) && !self.to.is_empty()
    }

    /// The record as the page reads it. Its answer is not in it: the place it stands in carries that.
    pub fn payload(&self) -> Value {
        json!({"name": self.name, "type": self.kind, "ttl": self.ttl, "comment": self.comment, "disabled": self.disabled,
               "pattern": self.pattern, "subdomains": self.subdomains})
    }
}

/// How an answer is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Where {
    /// One of the router's own addresses.
    Router,
    /// A device on the map sits at it.
    Device,
    /// An address nobody on the map holds.
    Nobody,
    /// An answer that is not an address at all.
    Beyond,
}

impl Where {
    /// Its code, as the page reads it.
    pub fn code(self) -> &'static str {
        match self {
            Self::Router => "router",
            Self::Device => "device",
            Self::Nobody => "nobody",
            Self::Beyond => "beyond",
        }
    }
}

/// One answer the router gives, whoever the map finds holding it, and every name that gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The answer.
    pub to: String,
    /// Who holds it.
    pub r#where: Where,
    /// The device's name. "" for the router, for nobody, for what is not an address, and for a device that has no name — the page says
    /// which of those it is.
    pub who: String,
    /// The title of the castle the address stands in; "" when it stands in none of them.
    pub segment: String,
    /// The names that give this answer, by name.
    pub records: Vec<Record>,
}

impl Place {
    /// The place as the page reads it.
    pub fn payload(&self) -> Value {
        json!({"to": self.to, "where": self.r#where.code(), "who": self.who, "segment": self.segment,
               "names": self.records.iter().map(Record::payload).collect::<Vec<_>>()})
    }
}

/// A network whose DHCP hands its devices DNS servers: whom those devices ask for names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asker {
    /// The network, as DHCP writes it.
    pub network: String,
    /// The title of the castle that network is; "" when no castle is.
    pub segment: String,
    /// The servers it hands out, in its order.
    pub servers: Vec<String>,
    /// `Some(true)`: every server handed out is the router. `Some(false)`: at least one is not, and the devices asking it do not get the
    /// router's names. `None`: DHCP hands out none here.
    pub router: Option<bool>,
}

impl Asker {
    /// The asker as the page reads it.
    pub fn payload(&self) -> Value {
        json!({"network": self.network, "segment": self.segment, "servers": self.servers, "router": self.router})
    }
}

/// Who holds an address, as far as the map knows: the router, a device, or nobody.
pub struct Holders<'a> {
    /// The router's own addresses, every interface's.
    router: BTreeSet<String>,
    /// address → (the device's name, the key of its seat's castle)
    seats: BTreeMap<&'a str, (&'a str, &'a str)>,
    /// The castles.
    network: &'a dyn Picture,
}

impl<'a> Holders<'a> {
    /// The holders the snapshot and the map's picture of it know of.
    pub fn of(snapshot: &Snapshot, network: &'a dyn Picture) -> Result<Self, BadSnapshot> {
        let mut router = BTreeSet::new();
        for row in snapshot.rows("ip/address")? {
            if !row.flag("disabled") {
                router.insert(Self::host(row.field("address")?).to_string());
            }
        }
        // By address, the last seat that sits there wins, as a table by address keeps it.
        let seats = network.seats().into_iter().map(|(ip, name, segment)| (ip, (name, segment))).collect();
        Ok(Self { router, seats, network })
    }

    /// Where one answer leads, with every record that gives it: the records share the answer, and whether it is an address.
    pub fn place(&self, to: &str, records: Vec<Record>) -> Place {
        let (held, who, segment) = if !records.first().is_some_and(Record::leads_home) {
            (Where::Beyond, "", "")
        } else if self.router.contains(to) {
            (Where::Router, "", self.around(to))
        } else if let Some((name, key)) = self.seats.get(to) {
            (Where::Device, *name, self.title(key))
        } else {
            (Where::Nobody, "", self.around(to))
        };
        Place { to: to.to_string(), r#where: held, who: who.to_string(), segment: segment.to_string(), records }
    }

    /// Whom the devices of one DHCP network ask for names.
    pub fn asker(&self, row: &Row<'_>) -> Asker {
        let network = row.text("address");
        let servers: Vec<String> = row
            .text("dns-server")
            .split(',')
            .map(Letters::strip)
            .filter(|server| !server.is_empty())
            .map(str::to_string)
            .collect();
        let router = (!servers.is_empty()).then(|| servers.iter().all(|server| self.router.contains(server)));
        Asker { network: network.to_string(), segment: self.around(Self::host(network)).to_string(), servers, router }
    }

    /// The title of the castle whose key this is.
    pub fn title(&self, key: &str) -> &str {
        // absent-ok: a seat in no castle the map draws stands in none, and the page says so by an empty title.
        self.network.title(key).unwrap_or("")
    }

    /// The castle an address stands in, by the address alone.
    pub fn around(&self, ip: &str) -> &str {
        // absent-ok: an address outside every castle stands in none, and the page says so by an empty title.
        self.network.around(ip).unwrap_or("")
    }

    /// An address without its prefix: `192.168.88.1/24` is `192.168.88.1`.
    fn host(address: &str) -> &str {
        address.split_once('/').map_or(address, |(host, _)| host)
    }
}

/// The router's names, grouped by where they lead, and whom each network asks for them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Names {
    /// Each answer with its names, the one with the most names first.
    pub places: Vec<Place>,
    /// Each DHCP network with the servers it hands out.
    pub askers: Vec<Asker>,
}

impl Names {
    /// The table the names come from. It is not one of `Snapshot::OPTIONAL`: a snapshot the router would not give it to is never taken,
    /// so an empty list here is the router's own answer.
    pub const TABLE: &'static str = "ip/dns/static";

    /// The names of this snapshot, against the map drawn from it.
    pub fn of(snapshot: &Snapshot, network: &dyn Picture) -> Result<Self, BadSnapshot> {
        let holders = Holders::of(snapshot, network)?;
        let mut answers: Vec<((bool, String), Vec<Record>)> = Vec::new();
        for row in snapshot.rows(Self::TABLE)? {
            let record = Record::of(&row);
            // An address and a name never collide: they are kept apart all the same, so that a CNAME whose target looks like an address
            // is never taken for a house.
            let answer = (record.leads_home(), record.to.clone());
            match answers.iter_mut().find(|(seen, _)| *seen == answer) {
                Some((_, records)) => records.push(record),
                None => answers.push((answer, vec![record])),
            }
        }
        let mut places: Vec<Place> = answers
            .into_iter()
            .map(|((_, to), mut records)| {
                records.sort_by_cached_key(|record| record.name.to_lowercase());
                holders.place(&to, records)
            })
            .collect();
        // The answer with the most names first: that is where the network's services live.
        places.sort_by(|one, other| other.records.len().cmp(&one.records.len()).then_with(|| one.to.cmp(&other.to)));
        let askers = snapshot.rows("ip/dhcp-server/network")?.iter().map(|row| holders.asker(row)).collect();
        Ok(Self { places, askers })
    }

    /// The names as the page reads them.
    pub fn payload(&self) -> Value {
        json!({"places": self.places.iter().map(Place::payload).collect::<Vec<_>>(),
               "askers": self.askers.iter().map(Asker::payload).collect::<Vec<_>>()})
    }
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
