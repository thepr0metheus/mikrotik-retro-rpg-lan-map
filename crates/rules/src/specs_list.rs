//! Every device with its card, as /api/specs lists them and /specs.md tells them.
//!
//! The list asks two things, and names exactly what: of the map's device (`model::Device`), what a `Holder` holds; of the atlas, the name
//! and the kind it keeps for a key (`KnownDevices`).

use super::text::{CardText, Dated, Told};
use super::{Card, Specs};
use crate::letters::Letters;
use crate::tongue::Tongue;
use serde_json::{Map, Value};

/// A device a card is listed under, as the map knows it: what the map's own device says of itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Holder {
    /// The map's key: the MAC when the router saw one, otherwise the address.
    pub key: String,
    /// The map's name for it; "" when it has none.
    pub name: String,
    /// The picture it is drawn with; "" is an ordinary house.
    pub kind: String,
    /// Every address it holds, in the order of its seats.
    pub addresses: Vec<String>,
    /// Whether any of its seats is online now.
    pub online: bool,
}

impl From<&crate::model::Device> for Holder {
    fn from(device: &crate::model::Device) -> Self {
        Self {
            key: device.key.clone(),
            name: device.name.clone(),
            kind: device.kind.clone(),
            addresses: device.seats.iter().map(|seat| seat.ip.clone()).collect(),
            online: device.online(),
        }
    }
}

/// A device's name and kind as the atlas keeps them, each "" when nobody chose one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Known {
    /// Its name on the map.
    pub name: String,
    /// The picture it is drawn with.
    pub kind: String,
}

/// The atlas, as the list asks it of a card whose device the snapshot does not hold.
pub trait KnownDevices {
    /// What the atlas keeps for `key`; nothing for a key it does not know.
    fn device(&self, key: &str) -> Known;
}

impl KnownDevices for crate::atlas::Atlas {
    fn device(&self, key: &str) -> Known {
        let note = crate::atlas::Atlas::device(self, &[key]);
        let field = |name: &str| note.text(name).unwrap_or("").to_string();
        Known { name: field("name"), kind: field("kind") }
    }
}

/// One device in the list, with its card and the card in words.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// The device's key, or the key the card is kept under when the snapshot does not hold its device.
    pub device: String,
    /// Its name on the map; "" when it has none.
    pub name: String,
    /// The picture it is drawn with.
    pub kind: String,
    /// Its addresses; none when the snapshot does not hold it.
    pub addresses: Vec<String>,
    /// Whether it is online now.
    pub online: bool,
    /// Whether the snapshot holds it.
    pub present: bool,
    /// The card's lines as they are kept, in the card's order; `None` when nobody wrote one.
    pub specs: Option<Map<String, Value>>,
    /// When each line was last written and by whom, as the card keeps it.
    pub stamps: Value,
    /// When the card was last written, as the card keeps it.
    pub updated: Value,
    /// Who wrote it last, as the card keeps it.
    pub by: Value,
    /// The card in words: `CardText::cells`.
    pub cells: Vec<(&'static str, Told)>,
    /// When each of its lines was written: `CardText::dates`.
    pub dates: Vec<(&'static str, Dated)>,
}

impl Entry {
    /// The entry as /api/specs answers it.
    pub fn payload(&self) -> Value {
        let cells: Map<String, Value> = self.cells.iter().map(|(key, told)| ((*key).to_string(), told.payload())).collect();
        let dates: Map<String, Value> = self.dates.iter().map(|(key, dated)| ((*key).to_string(), dated.payload())).collect();
        let mut payload = Map::new();
        payload.insert("device".into(), Value::from(self.device.as_str()));
        payload.insert("name".into(), Value::from(self.name.as_str()));
        payload.insert("kind".into(), Value::from(self.kind.as_str()));
        payload.insert("addresses".into(), Value::from(self.addresses.clone()));
        payload.insert("online".into(), Value::Bool(self.online));
        payload.insert("present".into(), Value::Bool(self.present));
        payload.insert("specs".into(), self.specs.clone().map_or(Value::Null, Value::Object));
        payload.insert("stamps".into(), self.stamps.clone());
        payload.insert("updated".into(), self.updated.clone());
        payload.insert("by".into(), self.by.clone());
        payload.insert("cells".into(), Value::Object(cells));
        payload.insert("dates".into(), Value::Object(dates));
        Value::Object(payload)
    }

    /// Where it stands in the list: cards first, then by name in any case, a nameless one after every name, then by key.
    fn order(&self) -> (bool, String, &str) {
        let name = Letters::casefold(&self.name);
        (self.specs.is_none(), if name.is_empty() { "\u{ffff}".to_string() } else { name }, &self.device)
    }
}

impl Specs {
    /// Every device on the map with its card, cards first; then the cards whose device the snapshot does not hold, named as the atlas
    /// names them. A card is never dropped from the list for being offline.
    pub fn listed(&self, devices: &[Holder], atlas: &impl KnownDevices, tongue: &Tongue) -> Vec<Entry> {
        // A device nobody wrote a card for is listed with an empty one.
        let nothing = Card::new();
        let (mut entries, mut used) = (Vec::new(), Vec::new());
        for device in devices {
            let keys: Vec<&str> =
                std::iter::once(device.key.as_str()).chain(device.addresses.iter().map(String::as_str)).collect();
            let found = self.found(&keys);
            if let Some((key, _)) = found {
                used.push(key);
            }
            entries.push(Self::entry(device, true, found.map_or(&nothing, |(_, card)| card), tongue));
        }
        for (key, card) in &self.cards {
            if !used.contains(&key.as_str()) {
                let known = atlas.device(key);
                let gone = Holder { key: key.clone(), name: known.name, kind: known.kind, addresses: Vec::new(), online: false };
                entries.push(Self::entry(&gone, false, card, tongue));
            }
        }
        entries.sort_by(|one, other| one.order().cmp(&other.order()));
        entries
    }

    /// One device in the list: `present` when the snapshot holds it.
    pub fn entry(holder: &Holder, present: bool, card: &Card, tongue: &Tongue) -> Entry {
        let lines = Self::lines_of(card);
        let told = CardText::new(card, tongue);
        // absent-ok: a card has always been answered with its stamps as an empty table and its date and signer as empty texts.
        let kept = |name: &str, nothing: Value| card.get(name).cloned().unwrap_or(nothing);
        Entry {
            device: holder.key.clone(),
            name: holder.name.clone(),
            kind: holder.kind.clone(),
            addresses: holder.addresses.clone(),
            online: holder.online,
            present,
            specs: (!lines.is_empty()).then_some(lines),
            stamps: kept("stamps", Value::Object(Map::new())),
            updated: kept("updated", Value::from("")),
            by: kept("by", Value::from("")),
            cells: told.cells(),
            dates: told.dates(),
        }
    }
}
