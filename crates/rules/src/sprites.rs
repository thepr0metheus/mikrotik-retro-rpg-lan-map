//! Pictures of devices: the page draws them, and the map only knows which kinds exist.
//!
//! One picture is described in exactly one place — `web/sprites.json`. There is no second draughtsman here: otherwise the same grid
//! would live in two places and the two would drift apart. The server reads the file; here it is a value.

use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::fmt;

/// Why `web/sprites.json` is no set of pictures: the words name what is wrong, for the owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadSprites(pub String);

impl fmt::Display for BadSprites {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

impl std::error::Error for BadSprites {}

/// The set of pictures: the colour of each mark, each kind's grid, and the kind drawn for a kind the set does not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sprites {
    palette: Vec<(String, String)>,
    icons: Vec<(String, Vec<String>)>,
    fallback: String,
}

impl Sprites {
    /// The set as `web/sprites.json` holds it: `{"palette": {mark: colour}, "default": kind, "icons": {kind: [row, ...]}}`.
    pub fn of(payload: &Value) -> Result<Self, BadSprites> {
        let palette = Self::table(payload, "palette")?
            .iter()
            .map(|(mark, colour)| Some((mark.clone(), colour.as_str()?.to_string())))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| BadSprites("a colour of «palette» is not a text".into()))?;
        let icons = Self::table(payload, "icons")?
            .iter()
            .map(|(kind, rows)| Some((kind.clone(), Self::rows(rows)?)))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| BadSprites("a grid of «icons» is not a list of texts".into()))?;
        let fallback = payload.get("default").and_then(Value::as_str).ok_or_else(|| BadSprites("«default» is no kind".into()))?;
        Ok(Self { palette, icons, fallback: fallback.to_string() })
    }

    fn table<'a>(payload: &'a Value, name: &str) -> Result<&'a Map<String, Value>, BadSprites> {
        payload.get(name).and_then(Value::as_object).ok_or_else(|| BadSprites(format!("«{name}» is not a table")))
    }

    fn rows(rows: &Value) -> Option<Vec<String>> {
        rows.as_array()?.iter().map(|row| Some(row.as_str()?.to_string())).collect()
    }

    /// Each mark of a grid and its colour, in the file's order.
    pub fn palette(&self) -> &[(String, String)] {
        &self.palette
    }

    /// Each kind and its grid, rows of marks, `.` for no colour; in the file's order.
    pub fn icons(&self) -> &[(String, Vec<String>)] {
        &self.icons
    }

    /// The kind drawn for a kind the set does not have: a house.
    pub fn fallback(&self) -> &str {
        &self.fallback
    }

    /// Every kind there is a picture of, in the file's order.
    pub fn kinds(&self) -> Vec<&str> {
        self.icons.iter().map(|(kind, _)| kind.as_str()).collect()
    }

    /// Whether there is a picture of `kind`.
    pub fn has(&self, kind: &str) -> bool {
        self.icons.iter().any(|(have, _)| have == kind)
    }

    /// Kinds that are not in the set, each once, sorted: the map draws a house for them and says so in the journal. No kind at all is
    /// an ordinary house, not an unknown one.
    pub fn unknown<'a>(&self, kinds: impl IntoIterator<Item = &'a str>) -> Vec<String> {
        let unknown: BTreeSet<&str> = kinds.into_iter().filter(|kind| !kind.is_empty() && !self.has(kind)).collect();
        unknown.into_iter().map(str::to_string).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sprites() -> Sprites {
        Sprites::of(&serde_json::from_str(include_str!("../../../web/sprites.json")).unwrap()).unwrap()
    }

    fn marks(rows: &[String]) -> BTreeSet<String> {
        rows.iter().flat_map(|row| row.chars()).filter(|mark| *mark != '.').map(String::from).collect()
    }

    #[test]
    fn every_grid_is_a_rectangle() {
        for (name, rows) in sprites().icons() {
            assert!(!rows.is_empty(), "{name}: an empty grid");
            let widths: BTreeSet<usize> = rows.iter().map(|row| row.chars().count()).collect();
            assert_eq!(widths.len(), 1, "{name}: rows of different lengths");
        }
    }

    #[test]
    fn every_mark_has_a_colour() {
        let sprites = sprites();
        let allowed: BTreeSet<String> = sprites.palette().iter().map(|(mark, _)| mark.clone()).collect();
        for (name, rows) in sprites.icons() {
            assert!(marks(rows).is_subset(&allowed), "{name}");
        }
    }

    #[test]
    fn the_palette_has_no_spare_colours() {
        let sprites = sprites();
        let used: BTreeSet<String> = sprites.icons().iter().flat_map(|(_, rows)| marks(rows)).collect();
        let spare: Vec<&String> = sprites.palette().iter().map(|(mark, _)| mark).filter(|mark| !used.contains(*mark)).collect();
        assert!(spare.is_empty(), "{spare:?}");
    }

    #[test]
    fn the_default_kind_is_one_of_the_set() {
        let sprites = sprites();
        assert!(sprites.has(sprites.fallback()));
    }

    #[test]
    fn an_unknown_kind_is_named_once_and_no_kind_is_a_house() {
        let sprites = sprites();
        assert_eq!(sprites.kinds().first(), Some(&"house"));
        assert_eq!(sprites.unknown(["zeppelin", "", "nas", "zeppelin", "ark"]), ["ark", "zeppelin"]);
        assert!(sprites.unknown(sprites.kinds()).is_empty());
    }

    #[test]
    fn what_is_no_set_of_pictures_says_so() {
        assert!(Sprites::of(&json!({"icons": {}, "default": "house"})).is_err());
        assert!(Sprites::of(&json!({"palette": {"r": 1}, "icons": {}, "default": "house"})).is_err());
        assert!(Sprites::of(&json!({"palette": {}, "icons": {"house": [".", 2]}, "default": "house"})).is_err());
        assert!(Sprites::of(&json!({"palette": {}, "icons": {}})).is_err());
    }
}
