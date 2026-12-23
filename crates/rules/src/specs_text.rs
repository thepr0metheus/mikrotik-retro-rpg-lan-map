//! A card in words, in one language: each line as it is told — a cell of the table on the page of cards, a row of the card in the map's
//! details, a line of /specs.md — worked out here once. A line is a column of its own everywhere: the table keeps one fact in one cell.

use super::line::{Kind, Line, Row};
use super::{Card, Specs};
use crate::json_form::JsonForm;
use crate::letters::Letters;
use crate::quoted::Quoted;
use crate::said::Part;
use crate::tongue::Tongue;
use crate::values::Decimals;
use serde_json::{Map, Value};

/// A line's value in words: one text, or a text for each row of a list line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// A line of one value.
    One(String),
    /// A list line, a row of words each.
    Many(Vec<String>),
}

impl Told {
    /// As the page reads it: a text, or a list of texts.
    pub fn payload(&self) -> Value {
        match self {
            Self::One(text) => Value::from(text.as_str()),
            Self::Many(rows) => Value::from(rows.clone()),
        }
    }
}

/// When a line was last written or checked anew: its day for a cell, and the whole stamp in words.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dated {
    /// `2026-11-03`; the words for no date when the line has none.
    pub day: String,
    /// `2026-11-03 14:00 UTC, claude`; "" when the line has no date.
    pub told: String,
}

impl Dated {
    /// As the page reads it: `{"day", "told"}`.
    pub fn payload(&self) -> Value {
        let mut payload = Map::new();
        payload.insert("day".into(), Value::from(self.day.as_str()));
        payload.insert("told".into(), Value::from(self.told.as_str()));
        Value::Object(payload)
    }
}

/// A line of a card as a row of two columns, what it is and what it holds, with its date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labelled {
    /// The line's key; `CardText::WRITTEN` for the card's own stamp.
    pub key: &'static str,
    /// What the line is, in words.
    pub label: String,
    /// What it holds, in words.
    pub value: Told,
    /// Its day; "" for the card's own stamp, which is a date already.
    pub day: String,
    /// Its stamp in words; "" for none.
    pub told: String,
}

impl Labelled {
    /// As the map's details read it: `{"key", "label", "value", "day", "told"}`.
    pub fn payload(&self) -> Value {
        let mut payload = Map::new();
        payload.insert("key".into(), Value::from(self.key));
        payload.insert("label".into(), Value::from(self.label.as_str()));
        payload.insert("value".into(), self.value.payload());
        payload.insert("day".into(), Value::from(self.day.as_str()));
        payload.insert("told".into(), Value::from(self.told.as_str()));
        Value::Object(payload)
    }
}

/// A card in words, in one language.
#[derive(Debug, Clone, Copy)]
pub struct CardText<'a> {
    card: &'a Card,
    tongue: &'a Tongue,
}

impl<'a> CardText<'a> {
    /// The key the stamp — who wrote the card, and when — is told under, after the card's lines.
    pub const WRITTEN: &'static str = "written";

    /// `card` told in `tongue`.
    pub fn new(card: &'a Card, tongue: &'a Tongue) -> Self {
        Self { card, tongue }
    }

    /// A number in the largest unit it reaches: 4000 GB is 4 TB, 2500 Mbit/s is 2.5 Gbit/s; below every unit, the smallest.
    pub fn amount(&self, number: f64, units: &[(&str, u32)]) -> String {
        let reached = units.iter().rev().find(|(_, times)| number >= f64::from(*times)).or_else(|| units.first());
        let Some((unit, times)) = reached else {
            // Every list line has its units; a number with none to be told in is told as it is.
            return Self::number(number);
        };
        let told = Decimals::round(number / f64::from(*times), 2);
        format!("{} {}", Self::number(told), self.tongue.say(&format!("specs.unit.{unit}"), &[]))
    }

    /// A number as the cards have always printed one: whole without a point, `-0` as `0`; a fraction in its shortest form.
    fn number(number: f64) -> String {
        if number.fract() == 0.0 {
            // Adding a zero turns a negative zero into a zero, and leaves every other number as it is.
            format!("{:.0}", number + 0.0)
        } else {
            JsonForm::float(number)
        }
    }

    /// One line's value in words: a text for one value, a list for a list line; `None` when the line is not written.
    pub fn told(&self, line: &Line) -> Option<Told> {
        let value = self.card.get(line.key).filter(|value| !Line::blank(value))?;
        Some(match (line.kind, value) {
            (Kind::Rows(row), Value::Array(rows)) => Told::Many(rows.iter().map(|one| self.row(one, &row)).collect()),
            _ => Told::One(Self::shown(value)),
        })
    }

    /// A row of a list line: its number in its unit, then its words.
    fn row(&self, one: &Value, row: &Row) -> String {
        let amount = one.get(row.number).and_then(Value::as_f64).map(|number| self.amount(number, row.units));
        let words = one.get(row.text).and_then(Value::as_str).map(str::to_string);
        amount.into_iter().chain(words).filter(|part| !part.is_empty()).collect::<Vec<String>>().join(" ")
    }

    /// A value as the cards have always printed one: a text as it is, a number in its shortest form.
    fn shown(value: &Value) -> String {
        match Part::of_value(value) {
            Part::Text(text) => text,
            Part::Phrase(_) => Quoted::shown(value),
        }
    }

    /// When and by whom, as a reader reads it: "2026-10-10 18:00 UTC, hermes"; "" for a stamp that says neither.
    pub fn stamped(stamp: &Map<String, Value>) -> String {
        let said = |name: &str| stamp.get(name).and_then(Value::as_str).filter(|said| !said.is_empty());
        let when = said("updated").map(|updated| format!("{} UTC", Letters::head(updated, 16).replace('T', " ")));
        when.into_iter().chain(said("by").map(str::to_string)).collect::<Vec<String>>().join(", ")
    }

    /// Every line written, by key, in the card's order, then when the card was last written and by whom. Nothing for an empty card.
    pub fn cells(&self) -> Vec<(&'static str, Told)> {
        let mut cells: Vec<(&'static str, Told)> =
            Specs::LINES.iter().filter_map(|line| Some((line.key, self.told(line)?))).collect();
        let stamp = Self::stamped(self.card);
        if !cells.is_empty() && !stamp.is_empty() {
            cells.push((Self::WRITTEN, Told::One(stamp)));
        }
        cells
    }

    /// When each line written was last written or checked anew, by key: its day for a cell and the whole stamp in words. A line written
    /// before the map kept a date for each line says it has none, rather than borrow the card's.
    pub fn dates(&self) -> Vec<(&'static str, Dated)> {
        let stamps = self.card.get("stamps").and_then(Value::as_object);
        Specs::LINES
            .iter()
            .filter(|line| self.told(line).is_some())
            .map(|line| {
                let dated = match stamps.and_then(|stamps| stamps.get(line.key)).and_then(Value::as_object) {
                    Some(stamp) => Dated {
                        // absent-ok: a stamp without its moment has no day.
                        day: Letters::head(stamp.get("updated").and_then(Value::as_str).unwrap_or(""), 10).to_string(),
                        told: Self::stamped(stamp),
                    },
                    None => Dated { day: self.tongue.say("specs.undated.day", &[]), told: String::new() },
                };
                (line.key, dated)
            })
            .collect()
    }

    /// Cells as a table of two columns, what a line is and what it holds, each with its date; the card's own stamp, last, has none of
    /// its own.
    pub fn labelled(cells: &[(&'static str, Told)], dates: &[(&'static str, Dated)], tongue: &Tongue) -> Vec<Labelled> {
        cells
            .iter()
            .map(|&(key, ref value)| {
                // absent-ok: only the card's own stamp has no date of its own, and it is a date already.
                let dated = dates.iter().find(|(have, _)| *have == key).map(|(_, dated)| dated.clone()).unwrap_or_default();
                let label = tongue.say(&format!("specs.label.{key}"), &[]);
                Labelled { key, label, value: value.clone(), day: dated.day, told: dated.told }
            })
            .collect()
    }

    /// The card as the map's details show it; nothing for an empty card.
    pub fn rows(&self) -> Vec<Labelled> {
        Self::labelled(&self.cells(), &self.dates(), self.tongue)
    }
}
