//! The layout: where on the map a castle, the router's square or a stand is.
//!
//! The layout is made by a human with a mouse, and it is shared by everyone who opens the map. So it lives on the server next to the
//! snapshot (`files::layout_file`), not in a browser: otherwise everyone would have a map of their own.
//!
//! The layout changes no facts: no coordinate can widen a road or hand a castle to someone else.

use crate::letters::Letters;
use crate::quoted::Quoted;
use crate::said::Said;
use crate::values::{Decimals, Truth};
use serde_json::{Map, Value};
use std::fmt;

/// A layout we cannot accept: not numbers, a strange name, or off the edge of the map. The phrase says which, waiting for a language.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutError {
    /// Why.
    pub said: Said,
}

impl LayoutError {
    fn of(key: &str) -> Self {
        Self { said: Said::of(key) }
    }

    fn named(key: &str, name: &str) -> Self {
        Self { said: Said::of(key).with("name", name) }
    }

    /// The layout's file does not read: `why` is what the reading said.
    pub fn unreadable(why: &str) -> Self {
        Self { said: Said::of("layout.unreadable").with("why", why) }
    }
}

impl fmt::Display for LayoutError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.said.key())
    }
}

impl std::error::Error for LayoutError {}

/// Where one thing stands, to a tenth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// Across.
    pub x: f64,
    /// Down.
    pub y: f64,
}

/// How a castle's yard looks. What nobody chose is not there, and the page decides it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Look {
    /// Whether the yard is folded.
    pub folded: Option<bool>,
    /// How its houses are laid out: one of `Layout::SORTS`.
    pub sort: Option<String>,
    /// In how many columns, 1 to 8; 0 lets the map decide.
    pub columns: Option<u8>,
}

impl Look {
    fn payload(&self) -> Value {
        let mut kept = Map::new();
        if let Some(folded) = self.folded {
            kept.insert("folded".into(), Value::Bool(folded));
        }
        if let Some(sort) = &self.sort {
            kept.insert("sort".into(), Value::String(sort.clone()));
        }
        if let Some(columns) = self.columns {
            kept.insert("columns".into(), Value::from(columns));
        }
        Value::Object(kept)
    }
}

/// Where things stand and how the yards look, as the owner left them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Layout {
    /// A thing's name (castle key, "router", device key) → where it stands, in the order they came.
    places: Vec<(String, Spot)>,
    /// Castle key → how its yard looks.
    looks: Vec<(String, Look)>,
    /// The size of the island, width and height; `None` — the map takes its usual one.
    field_size: Option<[i64; 2]>,
}

impl Layout {
    /// The map is large but not endless: past these bounds a thing can no longer be found.
    pub const FIELD: f64 = 4000.0;
    /// The most places a layout holds.
    pub const PLACES_MOST: usize = 500;
    /// The most yards whose looks a layout holds.
    pub const CASTLES_MOST: usize = 64;
    /// The longest name of a place or a castle, in letters.
    pub const NAME_MOST: usize = 128;
    /// The most columns of a yard.
    pub const COLUMNS_MOST: u8 = 8;
    /// What the two ends used to be called, in a layout written by an older map ("router" and "internet" in Russian). Renaming them
    /// must not move the router's square and the pier back into the middle of the island.
    pub const PLACES_WAS: [(&'static str, &'static str); 2] = [
        ("\u{440}\u{43e}\u{443}\u{442}\u{435}\u{440}", "router"),
        ("\u{438}\u{43d}\u{442}\u{435}\u{440}\u{43d}\u{435}\u{442}", "internet"),
    ];
    /// How houses are laid out in a yard. The map knows no other ways.
    pub const SORTS: [&'static str; 4] = ["as-is", "name", "address", "kind"];
    /// What those ways used to be called, in a layout written by an older map.
    pub const SORTS_WAS: [(&'static str, &'static str); 4] = [
        ("\u{43a}\u{430}\u{43a} \u{435}\u{441}\u{442}\u{44c}", "as-is"),
        ("\u{43f}\u{43e} \u{438}\u{43c}\u{435}\u{43d}\u{438}", "name"),
        ("\u{43f}\u{43e} \u{430}\u{434}\u{440}\u{435}\u{441}\u{443}", "address"),
        ("\u{43f}\u{43e} \u{432}\u{438}\u{434}\u{443}", "kind"),
    ];
    /// The smallest island, width and height: smaller cannot be made out.
    pub const ISLAND_LEAST: [i64; 2] = [700, 500];
    /// The largest island: larger has nowhere to go, an island is not a continent.
    pub const ISLAND_MOST: [i64; 2] = [3600, 2600];

    /// A layout of these parts, each as its check gave it.
    pub fn new(places: Vec<(String, Spot)>, looks: Vec<(String, Look)>, field_size: Option<[i64; 2]>) -> Self {
        Self { places, looks, field_size }
    }

    /// A layout as its file holds it: `{"places": {...}, "looks": {...}, "field": [...]}`. A part left out is empty; anything the checks
    /// refuse, refuses the whole.
    pub fn from_payload(payload: &Value) -> Result<Self, LayoutError> {
        // A file that is not a table holds no places of the form the check asks for.
        let payload = payload.as_object().ok_or_else(|| LayoutError::of("layout.want-places"))?;
        let nothing = Value::Object(Map::new());
        Ok(Self {
            // absent-ok: a layout written before places, looks or the size existed has none of them, as it always read.
            places: Self::checked(payload.get("places").unwrap_or(&nothing))?,
            // absent-ok: as above.
            looks: Self::checked_looks(payload.get("looks").unwrap_or(&nothing))?,
            // absent-ok: as above; no size is the usual one.
            field_size: Self::checked_field(payload.get("field").unwrap_or(&Value::Null))?,
        })
    }

    /// Where things stand: a table of a name and `[x, y]`. An old name of an end is read as its code; a name met twice keeps its first
    /// place in the order and its last spot.
    pub fn checked(places: &Value) -> Result<Vec<(String, Spot)>, LayoutError> {
        let places = places.as_object().ok_or_else(|| LayoutError::of("layout.want-places"))?;
        if places.len() > Self::PLACES_MOST {
            return Err(LayoutError::of("layout.too-many-places"));
        }
        let mut found: Vec<(String, Spot)> = Vec::new();
        for (name, place) in places {
            let name = Self::PLACES_WAS.iter().find(|(was, _)| was == name).map_or(name.as_str(), |(_, now)| now);
            if name.is_empty() || Letters::len(name) > Self::NAME_MOST {
                return Err(LayoutError::named("layout.odd-place-name", &Quoted::text(name)));
            }
            let spot = Self::spot(name, place)?;
            match found.iter_mut().find(|(have, _)| have == name) {
                Some(kept) => kept.1 = spot,
                None => found.push((name.to_string(), spot)),
            }
        }
        Ok(found)
    }

    fn spot(name: &str, place: &Value) -> Result<Spot, LayoutError> {
        match place.as_array().map(Vec::as_slice) {
            Some([x, y]) => Ok(Spot { x: Self::coordinate(name, x)?, y: Self::coordinate(name, y)? }),
            _ => Err(LayoutError::named("layout.want-xy", name)),
        }
    }

    /// A coordinate: a number, never a yes or a no, on the island, kept to a tenth.
    fn coordinate(name: &str, number: &Value) -> Result<f64, LayoutError> {
        let number = number.as_f64().ok_or_else(|| LayoutError::named("layout.not-a-number", name))?;
        if !(-Self::FIELD..=Self::FIELD).contains(&number) {
            return Err(LayoutError::named("layout.off-the-edge", name));
        }
        Ok(Decimals::round(number, 1))
    }

    /// How the yards look: folded or not, sorted by what, in how many columns. A yard nobody chose anything for is not kept.
    pub fn checked_looks(looks: &Value) -> Result<Vec<(String, Look)>, LayoutError> {
        let looks = looks.as_object().ok_or_else(|| LayoutError::of("layout.want-looks"))?;
        if looks.len() > Self::CASTLES_MOST {
            return Err(LayoutError::of("layout.too-many-castles"));
        }
        let mut found = Vec::new();
        for (name, look) in looks {
            if name.is_empty() || Letters::len(name) > Self::NAME_MOST {
                return Err(LayoutError::named("layout.odd-castle-name", &Quoted::text(name)));
            }
            let look = look.as_object().ok_or_else(|| LayoutError::named("layout.want-look", name))?;
            let kept = Self::look(name, look)?;
            if kept != Look::default() {
                found.push((name.clone(), kept));
            }
        }
        Ok(found)
    }

    fn look(name: &str, look: &Map<String, Value>) -> Result<Look, LayoutError> {
        let folded = look
            .get("folded")
            .map(|folded| folded.as_bool().ok_or_else(|| LayoutError::named("layout.folded-yes-no", name)))
            .transpose()?;
        let sort = look
            .get("sort")
            .map(|sort| Self::sort(sort).ok_or_else(|| LayoutError::named("layout.no-such-sort", name)))
            .transpose()?;
        let columns = look
            .get("columns")
            .map(|columns| {
                columns
                    .as_i64()
                    .and_then(|columns| u8::try_from(columns).ok())
                    .filter(|columns| *columns <= Self::COLUMNS_MOST)
                    .ok_or_else(|| LayoutError::named("layout.columns-range", name))
            })
            .transpose()?;
        Ok(Look { folded, sort, columns })
    }

    /// A way of laying out houses, an old name read as its code; `None` for one the map does not know.
    fn sort(sort: &Value) -> Option<String> {
        let sort = sort.as_str()?;
        let sort = Self::SORTS_WAS.iter().find(|(was, _)| *was == sort).map_or(sort, |(_, now)| now);
        Self::SORTS.contains(&sort).then(|| sort.to_string())
    }

    /// The island's size: nothing, or an empty value, is the usual one; otherwise two sensible numbers, kept whole.
    pub fn checked_field(size: &Value) -> Result<Option<[i64; 2]>, LayoutError> {
        if !Truth::of(size) {
            return Ok(None);
        }
        let [least_width, least_height] = Self::ISLAND_LEAST;
        let [most_width, most_height] = Self::ISLAND_MOST;
        match size.as_array().map(Vec::as_slice) {
            Some([width, height]) => {
                Ok(Some([Self::side(width, least_width, most_width)?, Self::side(height, least_height, most_height)?]))
            }
            _ => Err(LayoutError::of("layout.want-size")),
        }
    }

    fn side(number: &Value, least: i64, most: i64) -> Result<i64, LayoutError> {
        let number = number.as_f64().ok_or_else(|| LayoutError::of("layout.size-numbers"))?;
        if !(least as f64..=most as f64).contains(&number) {
            return Err(LayoutError { said: Said::of("layout.size-range").with("least", least).with("most", most) });
        }
        Ok(number.round_ties_even() as i64)
    }

    /// Where things stand, in the order they came.
    pub fn places(&self) -> &[(String, Spot)] {
        &self.places
    }

    /// How the yards look.
    pub fn looks(&self) -> &[(String, Look)] {
        &self.looks
    }

    /// The island's size; `None` for the usual one.
    pub fn field_size(&self) -> Option<[i64; 2]> {
        self.field_size
    }

    /// The layout as the page reads it and as its file holds it: `{"places", "looks", "field"}`, `"field": []` for the usual size.
    pub fn payload(&self) -> Value {
        let places = self.places.iter().map(|(name, spot)| (name.clone(), Value::from(vec![spot.x, spot.y]))).collect();
        let looks = self.looks.iter().map(|(name, look)| (name.clone(), look.payload())).collect();
        let field = self.field_size.map_or_else(Vec::new, Vec::from);
        let mut payload = Map::new();
        payload.insert("places".into(), Value::Object(places));
        payload.insert("looks".into(), Value::Object(looks));
        payload.insert("field".into(), Value::from(field));
        Value::Object(payload)
    }
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
