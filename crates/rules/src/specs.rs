//! What a device is made of — its board, system, processor, memory, disks and network — as the owner or an agent wrote it down.
//!
//! The router knows none of this, and the map never guesses it: every line was typed by somebody, and each line says who wrote it last
//! and when — a machine is rebuilt, and a reader judges by the date whether to check a line again. Agents read it at /specs.md and
//! /api/specs instead of asking the owner again, and write it with PUT /api/specs.
//!
//! One file, `data/specs.json` (`files::specs_file`), beside the atlas: device key → card. The key is the map's own — the MAC when the
//! router saw one, otherwise the address — and a card is found by any of a device's keys, as an atlas record is, so it stays with its
//! device when the address changes.
//!
//! The device's name is not on the card. It is the map's name, kept in the atlas: one fact, one place. The card's page and PUT
//! /api/specs may change it, and they change the atlas.

#[path = "specs_line.rs"]
mod line;
#[path = "specs_list.rs"]
mod list;
#[path = "specs_markdown.rs"]
mod markdown;
#[path = "specs_text.rs"]
mod text;

pub use line::{Kind, Line, Row};
pub use list::{Entry, Holder, Known, KnownDevices};
pub use markdown::SpecsText;
pub use text::{CardText, Dated, Labelled, Told};

use crate::letters::Letters;
use crate::said::Said;
use serde_json::{Map, Value};
use std::fmt;

/// A card as its file holds it: the lines written, by key; then `stamps`, when each line was last written and by whom; then `updated`
/// and `by`, when the card itself was last written, a wipe included, and by whom. A field the map does not know stays as it came.
pub type Card = Map<String, Value>;

/// A card that cannot be written, and why: a phrase waiting for a language.
#[derive(Debug, Clone, PartialEq)]
pub struct CardRefused {
    /// Why.
    pub said: Said,
}

impl CardRefused {
    fn of(said: Said) -> Self {
        Self { said }
    }
}

impl fmt::Display for CardRefused {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.said.key())
    }
}

impl std::error::Error for CardRefused {}

/// Why `data/specs.json` holds no cards that read: the words name what is wrong, for the owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadSpecs(pub String);

impl fmt::Display for BadSpecs {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

impl std::error::Error for BadSpecs {}

/// Every card written, by device key, in the order the file keeps them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Specs {
    cards: Vec<(String, Card)>,
}

impl Specs {
    /// What a disk's size is told in: gigabytes, and terabytes of them.
    pub const BYTES: [(&'static str, u32); 2] = [("gb", 1), ("tb", 1000)];
    /// What an adapter's speed is told in: megabits a second, and gigabits.
    pub const RATES: [(&'static str, u32); 2] = [("mbps", 1), ("gbps", 1000)];
    /// Everything a card may hold, in the order it is told: a column of the table each.
    pub const LINES: [Line; 18] = [
        Line { key: "model", kind: Kind::Text, most: 120 },
        Line { key: "board", kind: Kind::Text, most: 120 },
        Line { key: "os", kind: Kind::Text, most: 60 },
        Line { key: "os_version", kind: Kind::Text, most: 60 },
        Line { key: "arch", kind: Kind::Text, most: 20 },
        Line { key: "cpu", kind: Kind::Text, most: 120 },
        Line { key: "cpu_ghz", kind: Kind::Number, most: 10 },
        Line { key: "cores", kind: Kind::Count, most: 1024 },
        Line { key: "threads", kind: Kind::Count, most: 4096 },
        Line { key: "ram_gb", kind: Kind::Number, most: 65536 },
        Line { key: "ram_type", kind: Kind::Text, most: 80 },
        Line { key: "ram_mhz", kind: Kind::Count, most: 20000 },
        Line { key: "ram_modules", kind: Kind::Count, most: 64 },
        Line { key: "gpu", kind: Kind::Text, most: 120 },
        // A disk or an adapter is told in its own words — model, slot, wear — as much as a model is.
        Line {
            key: "disks",
            kind: Kind::Rows(Row { number: "size_gb", most: 1_000_000, text: "type", text_most: 120, units: &Self::BYTES }),
            most: 16,
        },
        Line {
            key: "nics",
            kind: Kind::Rows(Row { number: "mbps", most: 1_000_000, text: "model", text_most: 120, units: &Self::RATES }),
            most: 16,
        },
        Line { key: "role", kind: Kind::Text, most: 200 },
        Line { key: "notes", kind: Kind::Long, most: 2000 },
    ];
    /// Who wrote a card: a name, not a proof — anybody may sign as anybody. The longest, in letters.
    pub const BY_MOST: usize = 60;
    /// What the map itself writes on a card beside the lines: when each line was last written and by whom, by line; and when the card
    /// itself was last written, a wipe included, and by whom.
    pub const STAMPS: [&'static str; 3] = ["stamps", "updated", "by"];

    /// The cards as their file holds them: `{"devices": {key: card}}`. No `devices` is no cards yet; a card that is not a table is no
    /// card, and the file does not read.
    pub fn from_payload(payload: &Value) -> Result<Self, BadSpecs> {
        let payload = payload.as_object().ok_or_else(|| BadSpecs("the cards are not a table".into()))?;
        let Some(devices) = payload.get("devices") else {
            return Ok(Self::default());
        };
        let devices = devices.as_object().ok_or_else(|| BadSpecs("«devices» is not a table".into()))?;
        let cards = devices
            .iter()
            .map(|(key, card)| {
                let card = card.as_object().ok_or_else(|| BadSpecs(format!("the card of «{key}» is not a table")))?;
                Ok((key.clone(), card.clone()))
            })
            .collect::<Result<Vec<_>, BadSpecs>>()?;
        Ok(Self { cards })
    }

    /// The cards as their file holds them.
    pub fn payload(&self) -> Value {
        let devices: Map<String, Value> =
            self.cards.iter().map(|(key, card)| (key.clone(), Value::Object(card.clone()))).collect();
        let mut payload = Map::new();
        payload.insert("devices".into(), Value::Object(devices));
        Value::Object(payload)
    }

    /// Every card, by the key it is kept under.
    pub fn cards(&self) -> &[(String, Card)] {
        &self.cards
    }

    /// The key of every line a card may hold, in its order.
    pub fn keys() -> Vec<&'static str> {
        Self::LINES.iter().map(|line| line.key).collect()
    }

    /// What a card holds, for whoever builds a form or a table for it: the page builds both from this.
    pub fn described() -> Vec<Value> {
        Self::LINES.iter().map(Line::described).collect()
    }

    /// The key a card is kept under and the card, by any of a device's keys, the first that has one; `None` when none has.
    pub fn found(&self, keys: &[&str]) -> Option<(&str, &Card)> {
        keys.iter()
            .filter(|key| !key.is_empty())
            .find_map(|key| self.cards.iter().find(|(have, _)| have == key))
            .map(|(key, card)| (key.as_str(), card))
    }

    /// The lines sent as they will be kept, in the order sent; `None` wipes one. A line the card has no place for is refused rather than
    /// dropped — whoever sent it would believe it was written — the first of them by its letters, with every line there is.
    pub fn clean(fields: &Map<String, Value>) -> Result<Vec<(Line, Option<Value>)>, CardRefused> {
        let (mut known, mut unknown) = (Vec::new(), Vec::new());
        for (name, value) in fields {
            match Self::LINES.iter().find(|line| line.key == name) {
                Some(line) => known.push((*line, value)),
                None => unknown.push(name),
            }
        }
        if let Some(name) = unknown.into_iter().min() {
            let refused = Said::of("refuse.specs-unknown-field").with("field", name).with("fields", Self::keys().join(", "));
            return Err(CardRefused::of(refused));
        }
        known.into_iter().map(|(line, value)| Ok((line, line.clean(value)?))).collect()
    }

    /// Who signed, one space between the words; "" for nobody: no signature at all, or an empty one.
    pub fn signed(by: &Value) -> Result<String, CardRefused> {
        let refused = || CardRefused::of(Said::of("refuse.specs-by").with("most", Self::BY_MOST));
        match by {
            Value::Null => Ok(String::new()),
            Value::String(by) => {
                Some(Letters::words(by).join(" ")).filter(|by| Letters::len(by) <= Self::BY_MOST).ok_or_else(refused)
            }
            _ => Err(refused()),
        }
    }

    /// The cards with one device's card changed: named lines set, empty ones wiped, the rest kept. The card moves to the device's first
    /// key; a card left with no lines is dropped.
    ///
    /// Every line sent is stamped `now`, by whoever signed, even when its value is the one it had: sending a line again is how a reader
    /// says it was checked anew, and the date tells the next reader how old the fact is. A line not sent keeps its stamp; a line wiped
    /// loses it.
    pub fn with_card(&self, keys: &[&str], fields: &Map<String, Value>, by: &Value, now: &str) -> Result<Self, CardRefused> {
        let (clean, signed) = (Self::clean(fields)?, Self::signed(by)?);
        let found = self.found(keys);
        // A device nobody wrote a card for has an empty one, with no lines and no stamps.
        let nothing = Card::new();
        let card = found.map_or(&nothing, |(_, card)| card);
        let mut lines = Self::lines_of(card);
        // absent-ok: a card written before lines had dates has no stamps, and its lines keep none till they are written again.
        let mut stamps = card.get("stamps").and_then(Value::as_object).cloned().unwrap_or_default();
        for (line, value) in clean {
            match value {
                None => {
                    lines.shift_remove(line.key);
                    stamps.shift_remove(line.key);
                }
                Some(value) => {
                    lines.insert(line.key.to_string(), value);
                    stamps.insert(line.key.to_string(), Self::stamp(now, &signed));
                }
            }
        }
        let kept_under = found.map(|(key, _)| key);
        let mut cards: Vec<(String, Card)> =
            self.cards.iter().filter(|(key, _)| Some(key.as_str()) != kept_under).cloned().collect();
        if !lines.is_empty() {
            let first = keys.first().ok_or_else(|| CardRefused::of(Said::of("refuse.want-device")))?;
            let written = Self::written(&lines, &stamps, now, &signed);
            match cards.iter_mut().find(|(key, _)| key == first) {
                Some(kept) => kept.1 = written,
                None => cards.push((first.to_string(), written)),
            }
        }
        Ok(Self { cards })
    }

    /// A card's lines: everything on it but what the map writes beside them, in the card's order.
    fn lines_of(card: &Card) -> Card {
        card.iter()
            .filter(|(name, _)| !Self::STAMPS.contains(&name.as_str()))
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect()
    }

    /// When a line was written, and by whom when somebody signed.
    fn stamp(now: &str, signed: &str) -> Value {
        let mut stamp = Map::new();
        stamp.insert("updated".into(), Value::from(now));
        if !signed.is_empty() {
            stamp.insert("by".into(), Value::from(signed));
        }
        Value::Object(stamp)
    }

    /// The card as it is kept: its known lines in their order, the stamp of each that has one, then when and by whom.
    fn written(lines: &Card, stamps: &Card, now: &str, signed: &str) -> Card {
        let mut card: Card =
            Self::LINES.iter().filter_map(|line| Some((line.key.to_string(), lines.get(line.key)?.clone()))).collect();
        let dated: Card = card.keys().filter_map(|key| Some((key.clone(), stamps.get(key)?.clone()))).collect();
        if !dated.is_empty() {
            card.insert("stamps".into(), Value::Object(dated));
        }
        card.insert("updated".into(), Value::from(now));
        if !signed.is_empty() {
            card.insert("by".into(), Value::from(signed));
        }
        card
    }
}

#[cfg(test)]
#[path = "specs_tests.rs"]
mod tests;
