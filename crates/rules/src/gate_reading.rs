//! The watcher's reading of DSM's gate, from the text of its files: the names the proxy serves and who each lets in, and the firewall's
//! state. The files are opened by `files::gate_files`, which hands over what they hold; what that means, and how it lies in
//! data/containers.json under "gate", is said here. Only names, the ports the proxy listens on, where each name leads and its allow and
//! deny lines are copied: no certificate, no header.

use super::ProxyRules;
use crate::atlas::Atlas;
use crate::letters::Letters;
use crate::value_text::ValueText;
use serde_json::{Value, json};

/// One door as it is gathered: its name, its target, its profile, and every port it is listened for on.
type Gathered = (String, String, Value, Vec<i64>);

/// The gate's reading, put together.
pub struct GateReading;

impl GateReading {
    /// No doors: nginx's folder is not mounted for the watcher.
    pub const NOT_MOUNTED: &'static str = "gate.not-mounted";
    /// No doors: the folder is there and the reverse proxy's file is not.
    pub const NO_PROXY: &'static str = "gate.no-proxy";
    /// No doors: the reverse proxy's file is there and does not read.
    pub const UNREADABLE: &'static str = "gate.unreadable";
    /// No firewall: its folder is not mounted for the watcher.
    pub const FIREWALL_NOT_MOUNTED: &'static str = "gate.firewall-not-mounted";
    /// No firewall: its settings do not read.
    pub const FIREWALL_UNREADABLE: &'static str = "gate.firewall-unreadable";
    /// What "unread" is called in a door's profile: the file is named but would not open. Never taken for "everyone".
    pub const UNREAD: &'static str = "unread";
    /// The firewall's settings, in its folder: whether it is on, and its profile's name.
    pub const SETTINGS: &'static str = "firewall_settings.json";

    /// The reading as data/containers.json holds it: `{"missing", "doors", "firewall"}`, the doors or why there are none.
    pub fn payload(doors: Result<Vec<Value>, &str>, firewall: Value) -> Value {
        let (doors, missing) = match doors {
            Ok(doors) => (doors, ""),
            Err(why) => (Vec::new(), why),
        };
        json!({"missing": missing, "doors": doors, "firewall": firewall})
    }

    /// Every name the proxy's `text` serves, once: blocks for one name, one target and one profile are one door, on all their ports.
    /// `profile` opens an access profile's file by its include, `None` when it would not open.
    pub fn doors(text: &str, mut profile: impl FnMut(&str) -> Option<String>) -> Vec<Value> {
        let mut found: Vec<Gathered> = Vec::new();
        for block in ProxyRules::blocks(text) {
            let lines = Self::profile(&block.profile, &mut profile);
            for name in &block.names {
                let same = |door: &&mut Gathered| door.0 == *name && door.1 == block.to && door.2 == lines;
                match found.iter_mut().find(same) {
                    Some(door) => door.3.extend(&block.ports),
                    None => found.push((name.clone(), block.to.clone(), lines.clone(), block.ports.clone())),
                }
            }
        }
        for door in &mut found {
            door.3.sort_unstable();
            door.3.dedup();
        }
        found.sort_by(|one, other| (&one.0, &one.3).cmp(&(&other.0, &other.3)));
        found
            .into_iter()
            .map(|(name, to, profile, ports)| json!({"name": name, "ports": ports, "to": to, "profile": profile}))
            .collect()
    }

    /// No include is no profile: everyone the router lets through. A profile named but unreadable is said to be unread.
    fn profile(include: &str, read: &mut impl FnMut(&str) -> Option<String>) -> Value {
        if include.is_empty() {
            return Value::Null;
        }
        match read(include) {
            Some(text) => ProxyRules::rules(&text).into_iter().map(|line| json!(line)).collect(),
            None => Value::String(Self::UNREAD.to_string()),
        }
    }

    /// DSM's firewall: on or off, its profile, and how many rules that profile holds — `rules` is `null` when no profile file of that
    /// name says. `settings` is what its settings file holds, `profiles` what each `*.json` beside it holds that reads as JSON, in the
    /// order of their names: the last of that name decides.
    pub fn wall(settings: &Value, profiles: &[Value]) -> Value {
        let Some(settings) = settings.as_object() else {
            return Self::missing(Self::FIREWALL_UNREADABLE);
        };
        let profile = settings.get("profile").map_or_else(String::new, ValueText::of);
        let mut rules = Value::Null;
        for written in profiles.iter().filter_map(Value::as_object) {
            if written.get("name").and_then(Value::as_str) == Some(profile.as_str())
                && let Some(lines) = written.get("rules")
            {
                rules = Self::count(lines);
            }
        }
        json!({"missing": "", "on": settings.get("status").is_some_and(Atlas::truthy), "profile": profile, "rules": rules})
    }

    /// How many rules a profile holds, as Python's `len(rules or [])` counted them; `null` for a count that is no count.
    fn count(lines: &Value) -> Value {
        match lines {
            _ if !Atlas::truthy(lines) => json!(0),
            Value::Array(items) => json!(items.len()),
            Value::Object(fields) => json!(fields.len()),
            Value::String(text) => json!(Letters::len(text)),
            _ => Value::Null,
        }
    }

    /// The firewall's part when it cannot be read: why.
    pub fn missing(why: &str) -> Value {
        json!({"missing": why})
    }
}
