//! What people change on the map: where things stand, and the names, pictures, colours and notes the atlas keeps beside the snapshot. The
//! map never changes the network; these files are all it writes of its own.

use crate::app::App;
use crate::failure::{Failure, Refusal};
use files::StoreError;
use regex::Regex;
use rules::layout::{Layout, LayoutError};
use rules::values::Truth;
use rules::{Letters, Said};
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

/// A colour: six hex digits, or the map turns gaudy.
static COLOUR: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used, reason = "a literal pattern, checked by the tests")]
    Regex::new(r"\A#[0-9a-fA-F]{6}\z").unwrap()
});

/// A port's place and the port, as a line of access writes them: "router udp 67-68", "192.168.20.10 tcp 443", "192.168.20.x tcp
/// 25565-25567", or a machine alone.
static PORT_KEY: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used, reason = "a literal pattern, checked by the tests")]
    Regex::new(r"\A(router|[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3}\.([0-9]{1,3}|x))( [a-z0-9-]{1,16}( [0-9][0-9, -]{0,40})?)?\z")
        .unwrap()
});

/// The desk of one app: where its changes are checked and written.
pub struct Desk<'a> {
    app: &'a App,
}

impl<'a> Desk<'a> {
    /// The longest name a device or a castle may have.
    pub const NAME_MOST: usize = 48;
    /// The longest note on a port.
    pub const NOTE_MOST: usize = 200;

    /// The desk of `app`.
    pub fn of(app: &'a App) -> Self {
        Self { app }
    }

    /// The layout as it lies: an unreadable one is said so, not drawn empty.
    pub fn layout(&self) -> Result<Layout, Refusal> {
        self.app.stores.layout.read().map_err(|error: LayoutError| Refusal::new(500, error.said))
    }

    /// Where things stand and how big the island is, as the page sent them after a drag. Looks or a size sent empty are none.
    pub fn move_things(&self, places: &Value, looks: Option<&Value>, size: Option<&Value>) -> Result<Layout, Failure> {
        let looks = looks.filter(|looks| Truth::of(looks)).cloned().unwrap_or_else(|| Value::Object(Map::new()));
        let size = size.filter(|size| Truth::of(size)).cloned().unwrap_or_else(|| Value::Array(Vec::new()));
        let refused = |error: LayoutError| Refusal::new(400, error.said);
        let layout = Layout::new(
            Layout::checked(places).map_err(refused)?,
            Layout::checked_looks(&looks).map_err(refused)?,
            Layout::checked_field(&size).map_err(refused)?,
        );
        self.app.stores.layout.write(&layout).map_err(|error| Self::not_saved(Said::of("refuse.layout-not-saved"), &error))?;
        Ok(layout)
    }

    /// A device's name and kind are a human's choice, and so are hiding it and pinning it. A kind with no picture is refused.
    pub fn name_device(&self, device: &str, fields: &Map<String, Value>) -> Result<Value, Failure> {
        let kind = fields.get("kind").and_then(Value::as_str).unwrap_or("");
        if !kind.is_empty() && !self.app.sprites.has(kind) {
            return Err(Refusal::new(400, Said::of("refuse.no-such-kind").with("kind", kind)).into());
        }
        self.long_name(fields.get("name"))?;
        let atlas = self.app.stores.atlas.read()?.with_device(device, fields);
        self.app
            .stores
            .atlas
            .write(&atlas)
            .map_err(|error| Self::not_saved(Said::of("refuse.atlas-not-saved"), &error.into()))?;
        let entry = atlas.device(&[device]);
        Ok(json!({"device": device, "name": entry.text("name").unwrap_or(""), "kind": entry.text("kind").unwrap_or(""),
                  "hidden": entry.flag("hidden"), "pinned": entry.flag("pinned")}))
    }

    /// A castle's name and colour. A colour is six hex digits, or the map turns gaudy.
    pub fn name_segment(&self, key: &str, fields: &Map<String, Value>) -> Result<Value, Failure> {
        self.long_name(fields.get("title"))?;
        let colour = fields.get("colour").and_then(Value::as_str).unwrap_or("");
        if !colour.is_empty() && !COLOUR.is_match(colour) {
            return Err(Refusal::new(400, Said::of("refuse.not-a-colour").with("colour", colour)).into());
        }
        let atlas = self.app.stores.atlas.read()?.with_segment(key, fields);
        self.app
            .stores
            .atlas
            .write(&atlas)
            .map_err(|error| Self::not_saved(Said::of("refuse.atlas-not-saved"), &error.into()))?;
        let entry = atlas.segment(key);
        let field = |name: &str| entry.and_then(|entry| entry.get(name)).and_then(Value::as_str).unwrap_or("").to_string();
        Ok(json!({"segment": key, "title": field("title"), "colour": field("colour")}))
    }

    /// What a port is for, in the owner's words: the atlas keeps it beside the names. An empty note removes it.
    pub fn note_port(&self, key: &str, note: &str) -> Result<Value, Failure> {
        let key = Letters::strip(key);
        let note = Letters::words(note).join(" ");
        if !PORT_KEY.is_match(key) {
            return Err(Refusal::new(400, Said::of("refuse.not-a-port").with("port", key)).into());
        }
        if Letters::len(&note) > Self::NOTE_MOST {
            return Err(Refusal::new(400, Said::of("refuse.note-too-long").with("most", Self::NOTE_MOST)).into());
        }
        let atlas = self.app.stores.atlas.read()?.with_port(key, &note);
        self.app
            .stores
            .atlas
            .write(&atlas)
            .map_err(|error| Self::not_saved(Said::of("refuse.atlas-not-saved"), &error.into()))?;
        Ok(json!({"key": key, "note": atlas.port(key).unwrap_or("")}))
    }

    /// A name longer than a label holds is refused.
    fn long_name(&self, name: Option<&Value>) -> Result<(), Refusal> {
        match name.and_then(Value::as_str) {
            Some(name) if Letters::len(name) > Self::NAME_MOST => {
                Err(Refusal::new(400, Said::of("refuse.name-too-long").with("most", Self::NAME_MOST)))
            }
            _ => Ok(()),
        }
    }

    /// A file that was not saved, said with the system's words for why.
    fn not_saved(said: Said, error: &StoreError) -> Failure {
        Refusal::new(500, said.with("why", error.words())).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_six_hex_digits_and_nothing_more() {
        for good in ["#a0b1c2", "#A0B1C2"] {
            assert!(COLOUR.is_match(good), "{good}");
        }
        for bad in ["a0b1c2", "#a0b1c", "#a0b1c2d", "#a0b1cg", "#a0b1c2\n", " #a0b1c2"] {
            assert!(!COLOUR.is_match(bad), "{bad:?}");
        }
    }

    #[test]
    fn a_port_is_named_as_a_line_of_access_names_it() {
        for good in
            ["router", "router udp 67-68", "192.168.20.10 tcp 443", "192.168.20.x tcp 25565-25567", "192.168.88.2", "router tcp"]
        {
            assert!(PORT_KEY.is_match(good), "{good}");
        }
        for bad in ["", "router UDP 53", "nas tcp 443", "192.168.20 tcp 443", "router tcp x", "router  tcp 443", "1234.1.1.1"] {
            assert!(!PORT_KEY.is_match(bad), "{bad:?}");
        }
    }
}
