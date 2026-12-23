//! A phrase the map decided on before it knew the language: a key and what fills its holes.
//!
//! Everything inside the map travels in this shape, and only turns into words at the edge — in the payload for the page, or in the text
//! for the reader — in the asker's language (`Tongue`).

use crate::json_form::JsonForm;
use crate::quoted::Quoted;
use serde_json::{Map, Value};

/// What fills a hole: text that stands as it is, or a phrase inside the phrase.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    /// An address, a number, a name: the same in every language.
    Text(String),
    /// A reason inside a reason: told in the language of the phrase around it.
    Phrase(Said),
}

/// A key and its parts. The parts stand sorted by name, as they always have in the files a phrase is written to.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    key: String,
    parts: Vec<(String, Part)>,
}

impl Said {
    /// The phrase behind `key`, nothing filled in yet.
    pub fn of(key: &str) -> Self {
        Self { key: key.to_string(), parts: Vec::new() }
    }

    /// The same phrase with the hole `name` filled; a part of that name already there is replaced.
    #[must_use]
    pub fn with(mut self, name: &str, value: impl Into<Part>) -> Self {
        let value = value.into();
        match self.parts.binary_search_by(|(have, _)| have.as_str().cmp(name)) {
            Ok(at) => {
                if let Some(slot) = self.parts.get_mut(at) {
                    slot.1 = value;
                }
            }
            Err(at) => self.parts.insert(at, (name.to_string(), value)),
        }
        self
    }

    /// Its key in the dictionaries.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// What fills its holes, sorted by name.
    pub fn parts(&self) -> &[(String, Part)] {
        &self.parts
    }

    /// The phrase as plain JSON, for a file that outlives the run that wrote it: `{"key": ..., "parts": {...}}`.
    pub fn payload(&self) -> Value {
        let parts: Map<String, Value> = self
            .parts
            .iter()
            .map(|(name, part)| {
                let value = match part {
                    Part::Text(text) => Value::String(text.clone()),
                    Part::Phrase(said) => said.payload(),
                };
                (name.clone(), value)
            })
            .collect();
        let mut payload = Map::new();
        payload.insert("key".into(), Value::String(self.key.clone()));
        payload.insert("parts".into(), Value::Object(parts));
        Value::Object(payload)
    }

    /// A phrase read back from a file, `{"key": ..., "parts": {...}}`; `None` for anything without a key, which is no phrase.
    pub fn from_payload(value: &Value) -> Option<Self> {
        let key = value.get("key")?.as_str()?;
        let mut said = Self::of(key);
        if let Some(parts) = value.get("parts").and_then(Value::as_object) {
            for (name, part) in parts {
                said = said.with(name, Part::of_value(part));
            }
        }
        Some(said)
    }
}

impl Part {
    /// A part as a file holds it: a phrase when it is one, anything else as Python's `str` once wrote it.
    pub fn of_value(value: &Value) -> Self {
        if let Some(said) = Said::from_payload(value) {
            return Self::Phrase(said);
        }
        Self::Text(match value {
            Value::String(text) => text.clone(),
            // A hole told from nothing stays empty, as `tell(None)` always said it.
            Value::Null => String::new(),
            Value::Bool(true) => "True".into(),
            Value::Bool(false) => "False".into(),
            Value::Number(number) => match (number.as_i64(), number.as_u64(), number.as_f64()) {
                (Some(whole), _, _) => whole.to_string(),
                (None, Some(whole), _) => whole.to_string(),
                (None, None, Some(fraction)) => JsonForm::float(fraction),
                (None, None, None) => number.to_string(),
            },
            other => Quoted::shown(other),
        })
    }
}

impl From<&str> for Part {
    fn from(text: &str) -> Self {
        Self::Text(text.to_string())
    }
}

impl From<String> for Part {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<&String> for Part {
    fn from(text: &String) -> Self {
        Self::Text(text.clone())
    }
}

impl From<Said> for Part {
    fn from(said: Said) -> Self {
        Self::Phrase(said)
    }
}

impl From<usize> for Part {
    fn from(number: usize) -> Self {
        Self::Text(number.to_string())
    }
}

impl From<i64> for Part {
    fn from(number: i64) -> Self {
        Self::Text(number.to_string())
    }
}

impl From<u16> for Part {
    fn from(number: u16) -> Self {
        Self::Text(number.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parts_stand_sorted_by_name_and_a_second_one_replaces_the_first() {
        let said = Said::of("door.wrong-network").with("where", "a").with("address", "b").with("where", "c");
        let names: Vec<&str> = said.parts().iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["address", "where"]);
        assert_eq!(said.payload(), json!({"key": "door.wrong-network", "parts": {"address": "b", "where": "c"}}));
    }

    #[test]
    fn a_phrase_inside_a_phrase_comes_back_from_its_file_whole() {
        let said = Said::of("refuse.router-gave-nothing").with("why", Said::of("router.bad-password").with("path", "ip/arp"));
        assert_eq!(Said::from_payload(&said.payload()), Some(said));
        assert_eq!(Said::from_payload(&json!({"parts": {}})), None);
    }

    #[test]
    fn a_value_from_a_file_reads_as_python_once_wrote_it() {
        for (value, text) in
            [(json!("ip/arp"), "ip/arp"), (json!(401), "401"), (json!(0.5), "0.5"), (json!(true), "True"), (json!(null), "")]
        {
            assert_eq!(Part::of_value(&value), Part::Text(text.into()), "{value}");
        }
    }
}
