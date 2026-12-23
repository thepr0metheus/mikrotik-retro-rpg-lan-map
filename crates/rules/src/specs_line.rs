//! One line a card may hold, and how a value sent for it is kept or refused.

use super::CardRefused;
use crate::letters::Letters;
use crate::said::Said;
use crate::values::{Decimals, Truth};
use serde_json::{Map, Value};

/// What each row of a list line holds: a number in its smallest unit, and a few words on what it is — a disk's size and type, a network
/// adapter's speed and model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    /// The number's key.
    pub number: &'static str,
    /// The largest the number may be.
    pub most: usize,
    /// The words' key.
    pub text: &'static str,
    /// How long the words may be, in letters.
    pub text_most: usize,
    /// What the number is told in, smallest first: the unit, and how many of the smallest it holds.
    pub units: &'static [(&'static str, u32)],
}

impl Row {
    /// The row as whoever builds a form for it reads it.
    pub fn described(&self) -> Value {
        let units: Vec<Value> =
            self.units.iter().map(|(unit, times)| Value::from(vec![Value::from(*unit), Value::from(*times)])).collect();
        let mut described = Map::new();
        described.insert("number".into(), Value::from(self.number));
        described.insert("most".into(), Value::from(self.most));
        described.insert("text".into(), Value::from(self.text));
        described.insert("text_most".into(), Value::from(self.text_most));
        described.insert("units".into(), Value::Array(units));
        Value::Object(described)
    }
}

/// What a line holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// One line of text.
    Text,
    /// Lines of text.
    Long,
    /// A whole number from 1.
    Count,
    /// A number above 0, fractions too.
    Number,
    /// A list, each of its rows told by its `Row`.
    Rows(Row),
}

impl Kind {
    /// Its name, as whoever builds a form for it reads it.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Long => "long",
            Self::Count => "count",
            Self::Number => "number",
            Self::Rows(_) => "rows",
        }
    }
}

/// One line a card may hold: its key, what it holds, and how much of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    /// Its key on the card.
    pub key: &'static str,
    /// What it holds.
    pub kind: Kind,
    /// The longest text, in letters; the largest number; the most rows.
    pub most: usize,
}

impl Line {
    /// The line as whoever builds a form or a table for it reads it.
    pub fn described(&self) -> Value {
        let mut described = Map::new();
        described.insert("key".into(), Value::from(self.key));
        described.insert("kind".into(), Value::from(self.kind.code()));
        described.insert("most".into(), Value::from(self.most));
        if let Kind::Rows(row) = self.kind {
            described.insert("row".into(), row.described());
        }
        Value::Object(described)
    }

    /// Whether a value writes nothing: `null`, an empty text, an empty list.
    pub(super) fn blank(value: &Value) -> bool {
        match value {
            Value::Null => true,
            Value::String(text) => text.is_empty(),
            Value::Array(items) => items.is_empty(),
            _ => false,
        }
    }

    /// The value as it will be kept, or `None` to wipe the line. Anything else is refused, said why.
    pub fn clean(&self, value: &Value) -> Result<Option<Value>, CardRefused> {
        if Self::blank(value) {
            return Ok(None);
        }
        match self.kind {
            Kind::Text => self.clean_text(value),
            Kind::Long => self.clean_long(value),
            Kind::Count => self.clean_count(value).map(Some),
            Kind::Number => self.clean_number(value, self.most).map(Some),
            Kind::Rows(row) => self.clean_rows(value, &row).map(Some),
        }
    }

    fn too_long(&self) -> CardRefused {
        CardRefused::of(Said::of("refuse.specs-text").with("field", self.key).with("most", self.most))
    }

    /// One line, one space between the words; nothing but spaces wipes it.
    fn clean_text(&self, value: &Value) -> Result<Option<Value>, CardRefused> {
        let text = value
            .as_str()
            .map(|text| Letters::words(text).join(" "))
            .filter(|text| Letters::len(text) <= self.most)
            .ok_or_else(|| self.too_long())?;
        Ok((!text.is_empty()).then_some(Value::String(text)))
    }

    /// Lines, without the spaces at the ends of each and of the whole; nothing but spaces wipes it.
    fn clean_long(&self, value: &Value) -> Result<Option<Value>, CardRefused> {
        let text =
            value.as_str().map(Letters::strip).filter(|text| Letters::len(text) <= self.most).ok_or_else(|| self.too_long())?;
        let text = Letters::splitlines(text).into_iter().map(Letters::rstrip).collect::<Vec<&str>>().join("\n");
        Ok((!text.is_empty()).then_some(Value::String(text)))
    }

    /// A whole number from 1: never a yes or a no, never a fraction, even a whole one.
    fn clean_count(&self, value: &Value) -> Result<Value, CardRefused> {
        value
            .as_i64()
            .filter(|count| usize::try_from(*count).is_ok_and(|count| (1..=self.most).contains(&count)))
            .map(Value::from)
            .ok_or_else(|| CardRefused::of(Said::of("refuse.specs-count").with("field", self.key).with("most", self.most)))
    }

    /// A number above 0 and at most `most`, kept to a thousandth; whole once kept, it is kept whole: 512.0 is 512.
    fn clean_number(&self, value: &Value, most: usize) -> Result<Value, CardRefused> {
        let number = value
            .as_f64()
            .filter(|number| *number > 0.0 && *number <= most as f64)
            .ok_or_else(|| CardRefused::of(Said::of("refuse.specs-number").with("field", self.key).with("most", most)))?;
        let number = Decimals::round(number, 3);
        Ok(if number.fract() == 0.0 { Value::from(number as i64) } else { Value::from(number) })
    }

    /// A list of at most `most` rows, each a number and maybe words; any row that is not one refuses the whole, said with the form of a
    /// row.
    fn clean_rows(&self, value: &Value, row: &Row) -> Result<Value, CardRefused> {
        let refused = || {
            let said = Said::of(&format!("refuse.specs-{}", self.key))
                .with("most", self.most)
                .with("number_most", row.most)
                .with("text_most", row.text_most);
            CardRefused::of(said)
        };
        let rows = value.as_array().filter(|rows| rows.len() <= self.most).ok_or_else(refused)?;
        rows.iter()
            .map(|one| self.clean_row(one, row).ok_or_else(refused))
            .collect::<Result<Vec<Value>, CardRefused>>()
            .map(Value::Array)
    }

    /// One row as it will be kept, its number first; `None` for one that is not a row: no number, a field it has no place for, words
    /// that are not words or too many of them.
    fn clean_row(&self, one: &Value, row: &Row) -> Option<Value> {
        let one = one.as_object()?;
        if one.keys().any(|key| key != row.number && key != row.text) {
            return None;
        }
        let words = match one.get(row.text) {
            Some(words) if Truth::of(words) => words.as_str()?,
            // Words that say nothing — left out, null, empty — are no words.
            _ => "",
        };
        let words = Letters::words(words).join(" ");
        if Letters::len(&words) > row.text_most {
            return None;
        }
        let mut kept = Map::new();
        kept.insert(row.number.into(), self.clean_number(one.get(row.number)?, row.most).ok()?);
        if !words.is_empty() {
            kept.insert(row.text.into(), Value::String(words));
        }
        Some(Value::Object(kept))
    }
}
