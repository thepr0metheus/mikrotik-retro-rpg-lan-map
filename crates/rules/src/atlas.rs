//! The atlas: what the owner knows about the network and the router does not.
//!
//! The router gives facts: addresses, leases, rules. The atlas gives names and looks: what a castle is called, what the machine on a
//! static address is called, which networks are ours and which picture to draw a device with. Where things stand is not here: the map
//! remembers that itself, when a thing is dragged.
//!
//! The split matters. Everything that came from the router refreshes by itself; everything in the atlas is changed by a human. No line of
//! the atlas can overrule a fact — only name it. Where it lies on disk is `files::AtlasFile`; here it is a value.

use serde_json::{Map, Value};
use std::fmt;

/// The atlas: castles by interface, devices by address or MAC, groups of addresses that are one device, and what sits on a port.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Atlas {
    segments: Map<String, Value>,
    devices: Map<String, Value>,
    same: Vec<Vec<String>>,
    ports: Map<String, Value>,
}

/// Why an atlas cannot be read: what in it is not the shape an atlas has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadAtlas(pub String);

impl fmt::Display for BadAtlas {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

impl std::error::Error for BadAtlas {}

/// One device's record in the atlas: what a human named it and how it is drawn.
#[derive(Debug, Clone, Copy)]
pub struct DeviceNote<'a> {
    entry: Option<&'a Map<String, Value>>,
}

impl<'a> DeviceNote<'a> {
    /// A field as text; `None` when the record does not have it.
    pub fn text(&self, field: &str) -> Option<&'a str> {
        self.entry.and_then(|entry| entry.get(field)).and_then(Value::as_str)
    }

    /// Whether the record says yes to `field`, as `hidden` and `pinned` are said.
    pub fn flag(&self, field: &str) -> bool {
        self.entry.and_then(|entry| entry.get(field)).is_some_and(Atlas::truthy)
    }

    /// Whether there is a record at all.
    pub fn exists(&self) -> bool {
        self.entry.is_some()
    }

    /// The record as it lies in the atlas.
    pub fn entry(&self) -> Option<&'a Map<String, Value>> {
        self.entry
    }
}

impl Atlas {
    /// What kinds used to be called before they became codes. An atlas written by an older map is still the owner's work: it is read, not
    /// thrown away.
    pub const WAS: [(&'static str, &'static str); 35] = [
        ("\u{434}\u{43e}\u{43c}", "house"),
        ("NAS", "nas"),
        ("\u{441}\u{435}\u{440}\u{432}\u{435}\u{440}", "server"),
        ("\u{43d}\u{43e}\u{443}\u{442}\u{431}\u{443}\u{43a}", "laptop"),
        ("\u{442}\u{435}\u{43b}\u{435}\u{444}\u{43e}\u{43d}", "phone"),
        ("\u{43f}\u{43b}\u{430}\u{43d}\u{448}\u{435}\u{442}", "tablet"),
        ("\u{442}\u{435}\u{43b}\u{435}\u{432}\u{438}\u{437}\u{43e}\u{440}", "tv"),
        ("\u{43f}\u{440}\u{438}\u{43d}\u{442}\u{435}\u{440}", "printer"),
        ("\u{43f}\u{440}\u{438}\u{441}\u{442}\u{430}\u{432}\u{43a}\u{430}", "console"),
        ("\u{418}\u{411}\u{41f}", "ups"),
        ("\u{43a}\u{430}\u{43c}\u{435}\u{440}\u{430}", "camera"),
        ("\u{43a}\u{43e}\u{43b}\u{43e}\u{43d}\u{43a}\u{430}", "speaker"),
        ("Wi-Fi", "wifi"),
        ("\u{447}\u{430}\u{441}\u{44b}", "watch"),
        ("\u{43f}\u{43b}\u{430}\u{442}\u{430}", "board"),
        ("\u{440}\u{43e}\u{443}\u{442}\u{435}\u{440}", "router"),
        ("\u{43a}\u{43e}\u{43c}\u{43c}\u{443}\u{442}\u{430}\u{442}\u{43e}\u{440}", "switch"),
        ("\u{43b}\u{430}\u{43c}\u{43f}\u{430}", "lamp"),
        ("\u{43f}\u{44b}\u{43b}\u{435}\u{441}\u{43e}\u{441}", "vacuum"),
        ("\u{440}\u{43e}\u{437}\u{435}\u{442}\u{43a}\u{430}", "socket"),
        ("\u{434}\u{430}\u{442}\u{447}\u{438}\u{43a}", "sensor"),
        ("\u{442}\u{435}\u{440}\u{43c}\u{43e}\u{441}\u{442}\u{430}\u{442}", "thermostat"),
        ("\u{437}\u{432}\u{43e}\u{43d}\u{43e}\u{43a}", "doorbell"),
        ("Apple TV", "apple-tv"),
        ("Mac mini", "mac-mini"),
        ("Mac Studio", "mac-studio"),
        ("\u{445}\u{430}\u{431}", "hub"),
        ("\u{43f}\u{43e}\u{434}\u{43e}\u{437}\u{440}\u{438}\u{442}\u{435}\u{43b}\u{44c}\u{43d}\u{44b}\u{439}", "suspicious"),
        ("\u{440}\u{43e}\u{431}\u{43e}\u{442}", "robot"),
        ("\u{430}\u{433}\u{435}\u{43d}\u{442}", "agent"),
        ("\u{418}\u{418}", "ai"),
        ("OpenClaw", "openclaw"),
        ("Hermes", "hermes"),
        ("iPhone", "iphone"),
        ("Android", "android"),
    ];

    /// No atlas: then names come only from what the router knows.
    pub fn empty() -> Self {
        Self::default()
    }

    /// The atlas as its file holds it: `{"segments", "devices", "same", "ports"}`, each part optional. A kind written by an older map is
    /// read as today's code.
    pub fn from_payload(payload: &Value) -> Result<Self, BadAtlas> {
        let table = |name: &str| match payload.get(name) {
            None => Ok(Map::new()),
            Some(Value::Object(table)) => Ok(table.clone()),
            Some(_) => Err(BadAtlas(format!("«{name}» in the atlas is not a table"))),
        };
        let devices = table("devices")?
            .into_iter()
            .map(|(key, entry)| match entry {
                Value::Object(entry) => Ok((key, Value::Object(Self::catch_up(entry)))),
                _ => Err(BadAtlas(format!("the atlas's record of «{key}» is not a table"))),
            })
            .collect::<Result<Map<String, Value>, BadAtlas>>()?;
        let same = match payload.get("same") {
            None => Vec::new(),
            Some(Value::Array(groups)) => groups.iter().map(Self::group).collect::<Result<_, _>>()?,
            Some(_) => return Err(BadAtlas("«same» in the atlas is not a list".into())),
        };
        Ok(Self { segments: table("segments")?, devices, same, ports: table("ports")? })
    }

    fn group(group: &Value) -> Result<Vec<String>, BadAtlas> {
        let refused = || BadAtlas("a group in «same» of the atlas is not a list of addresses".into());
        group.as_array().ok_or_else(refused)?.iter().map(|one| one.as_str().map(str::to_string).ok_or_else(refused)).collect()
    }

    /// One device's record, with a kind from an older map turned into today's code.
    fn catch_up(mut entry: Map<String, Value>) -> Map<String, Value> {
        let today = entry.get("kind").and_then(Value::as_str).and_then(|kind| Self::WAS.iter().find(|(was, _)| *was == kind));
        if let Some((_, code)) = today {
            entry.insert("kind".into(), Value::String((*code).to_string()));
        }
        entry
    }

    /// The atlas as it is written to its file.
    pub fn payload(&self) -> Value {
        let mut payload = Map::new();
        payload.insert("segments".into(), Value::Object(self.segments.clone()));
        payload.insert("devices".into(), Value::Object(self.devices.clone()));
        let same = self.same.iter().map(|group| Value::Array(group.iter().cloned().map(Value::String).collect())).collect();
        payload.insert("same".into(), Value::Array(same));
        payload.insert("ports".into(), Value::Object(self.ports.clone()));
        Value::Object(payload)
    }

    /// A castle's name. With no atlas it is called after its interface — which is honest.
    pub fn title(&self, interface: &str) -> String {
        match self.segments.get(interface).and_then(|entry| entry.get("title")) {
            Some(Value::String(title)) => title.clone(),
            Some(other) => other.to_string(),
            None => interface.to_string(),
        }
    }

    /// One of ours. A road open out of it is a decision, not a discovery.
    pub fn trusted(&self, interface: &str) -> bool {
        self.segments.get(interface).and_then(|entry| entry.get("trusted")).is_some_and(Self::truthy)
    }

    /// A castle's record: its title and colour as the owner gave them.
    pub fn segment(&self, key: &str) -> Option<&Map<String, Value>> {
        self.segments.get(key).and_then(Value::as_object)
    }

    /// A device's record, by any of its keys: an address or a MAC. The first key that has one wins.
    pub fn device(&self, keys: &[&str]) -> DeviceNote<'_> {
        let entry = keys.iter().filter(|key| !key.is_empty()).find_map(|key| self.devices.get(*key)).and_then(Value::as_object);
        DeviceNote { entry }
    }

    /// The atlas with a castle renamed or recoloured. An empty value removes the field.
    #[must_use]
    pub fn with_segment(&self, key: &str, fields: &Map<String, Value>) -> Self {
        Self { segments: Self::changed(&self.segments, key, fields), ..self.clone() }
    }

    /// The atlas with a device's record changed. An empty value removes a field, not fills it.
    #[must_use]
    pub fn with_device(&self, key: &str, fields: &Map<String, Value>) -> Self {
        Self { devices: Self::changed(&self.devices, key, fields), ..self.clone() }
    }

    fn changed(records: &Map<String, Value>, key: &str, fields: &Map<String, Value>) -> Map<String, Value> {
        let mut records = records.clone();
        // absent-ok: a key with no record yet starts from an empty one, which the fields fill or leave empty.
        let mut entry = records.get(key).and_then(Value::as_object).cloned().unwrap_or_default();
        for (name, value) in fields {
            if Self::truthy(value) {
                entry.insert(name.clone(), value.clone());
            } else {
                entry.shift_remove(name);
            }
        }
        if entry.is_empty() {
            records.shift_remove(key);
        } else {
            records.insert(key.to_string(), Value::Object(entry));
        }
        records
    }

    /// The atlas with what a port is for written down. An empty note removes the line.
    #[must_use]
    pub fn with_port(&self, key: &str, note: &str) -> Self {
        let mut ports = self.ports.clone();
        if note.is_empty() {
            ports.shift_remove(key);
        } else {
            ports.insert(key.to_string(), Value::String(note.to_string()));
        }
        Self { ports, ..self.clone() }
    }

    /// What sits on each port, as the owner wrote it.
    pub fn ports(&self) -> &Map<String, Value> {
        &self.ports
    }

    /// What sits on one port; `None` when nothing is written.
    pub fn port(&self, key: &str) -> Option<&str> {
        self.ports.get(key).and_then(Value::as_str)
    }

    /// The groups of addresses the owner declared to be one device.
    pub fn same(&self) -> &[Vec<String>] {
        &self.same
    }

    /// The addresses the owner declared to be one device together with this one; none when it is in no group.
    pub fn joined(&self, key: &str) -> &[String] {
        self.same.iter().find(|group| group.iter().any(|one| one == key)).map_or(&[], Vec::as_slice)
    }

    /// Whether a value says yes as Python's `bool` always read it: an empty text, zero, `false`, `null` and an empty list say no.
    pub fn truthy(value: &Value) -> bool {
        match value {
            Value::Null => false,
            Value::Bool(yes) => *yes,
            Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
            Value::String(text) => !text.is_empty(),
            Value::Array(items) => !items.is_empty(),
            Value::Object(fields) => !fields.is_empty(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_older_kind_is_read_as_todays_code_and_the_record_keeps_its_order() {
        let atlas = Atlas::from_payload(&json!({"devices": {"192.168.88.7": {"name": "box", "kind": "\u{441}\u{435}\u{440}\u{432}\u{435}\u{440}", "hidden": true}}}))
            .unwrap();
        let note = atlas.device(&["", "192.168.88.7"]);
        assert_eq!((note.text("name"), note.text("kind"), note.flag("hidden")), (Some("box"), Some("server"), true));
        let keys: Vec<&String> = note.entry().unwrap().keys().collect();
        assert_eq!(keys, ["name", "kind", "hidden"]);
    }

    #[test]
    fn an_empty_value_removes_a_field_and_a_record_left_empty_goes() {
        let fields = |value: Value| value.as_object().unwrap().clone();
        let atlas = Atlas::empty().with_device("aa", &fields(json!({"name": "box", "hidden": true})));
        let atlas = atlas.with_device("aa", &fields(json!({"hidden": false})));
        assert_eq!(atlas.device(&["aa"]).entry(), Some(&fields(json!({"name": "box"}))));
        assert!(!atlas.with_device("aa", &fields(json!({"name": ""}))).device(&["aa"]).exists());
        let named = Atlas::empty().with_segment("bridge_main", &fields(json!({"title": "Home"})));
        assert_eq!(
            (named.title("bridge_main"), named.title("vlan20"), named.trusted("bridge_main")),
            ("Home".into(), "vlan20".into(), false)
        );
    }

    #[test]
    fn it_is_written_as_it_always_was_and_reads_back() {
        let atlas = Atlas::empty().with_port("router udp 53", "DNS").with_port("router udp 67", "");
        assert_eq!(atlas.payload(), json!({"segments": {}, "devices": {}, "same": [], "ports": {"router udp 53": "DNS"}}));
        assert_eq!(Atlas::from_payload(&atlas.payload()).unwrap(), atlas);
        let joined = Atlas::from_payload(&json!({"same": [["192.168.88.7", "192.168.20.7"]]})).unwrap();
        assert_eq!(joined.joined("192.168.20.7"), ["192.168.88.7", "192.168.20.7"]);
        assert!(Atlas::from_payload(&json!({"devices": []})).is_err());
    }
}
