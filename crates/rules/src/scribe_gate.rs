//! DSM's own gate on the NAS, in words. The table of access is the router's answer, and for a name the NAS serves it is not the last
//! word: DSM may turn a network away, or lead it on further.

use super::{Lump, Scribe};
use serde_json::Value;

impl Scribe<'_> {
    pub(super) fn gate(&self) -> Vec<String> {
        let Some(gate) = self.payload.get("gate").filter(|gate| !gate.is_null()) else {
            return Vec::new();
        };
        let mut lines =
            vec![format!("## {}", self.say("md.gate.head", &[])), String::new(), self.say("gate.intro", &[]), String::new()];
        let missing = Lump::text(gate, "missing");
        if !missing.is_empty() {
            lines.extend([self.say(&missing, &[]), String::new()]);
            return lines;
        }
        let doors = Lump::list(gate, "doors");
        let rows: Vec<Vec<Value>> = doors
            .iter()
            .map(|door| {
                let cells = [
                    Lump::text(door, "name"),
                    self.leads(door),
                    self.profile(door),
                    self.who(Lump::list(door, "refuses")),
                    self.who(Lump::list(door, "past")),
                ];
                cells.map(Value::String).to_vec()
            })
            .collect();
        let unclear: Vec<String> = doors
            .iter()
            .filter(|door| Lump::yes(door, "unclear"))
            .map(|door| {
                let who: Vec<String> = Lump::list(door, "unclear").iter().map(|key| self.title(&Lump::shown(key))).collect();
                self.say("md.gate.unclear", &[("name", Lump::text(door, "name")), ("who", who.join(", "))])
            })
            .collect();
        let head = ["name", "to", "profile", "refuses", "past"].map(|key| self.say(&format!("md.gate.col.{key}"), &[]));
        lines.extend(Self::table(&head, &rows));
        lines.extend(unclear.iter().map(|line| format!("- {line}")));
        if !unclear.is_empty() {
            lines.push(String::new());
        }
        let taken = Lump::text(gate, "taken");
        let mut when = self.say("gate.taken", &[("time", if taken.is_empty() { "?".to_string() } else { taken })]);
        if Lump::yes(gate, "stale") {
            when = format!("{when} {}", self.say("gate.stale", &[]));
        }
        lines.extend([Lump::text(gate, "wall"), String::new(), when, String::new()]);
        lines
    }

    /// Where a name leads: the NAS itself, or another machine and the network it stands in.
    fn leads(&self, door: &Value) -> String {
        let to = Lump::text(door, "to");
        if Lump::yes(door, "local") {
            return self.say("md.gate.local", &[("to", to)]);
        }
        let beyond = Lump::text(door, "beyond");
        if beyond.is_empty() { to } else { format!("{to} ({})", self.title(&beyond)) }
    }

    fn profile(&self, door: &Value) -> String {
        match door.get("profile") {
            None | Some(Value::Null) => self.say("md.gate.no-profile", &[]),
            Some(Value::String(unread)) if unread == "unread" => self.say("gate.profile.unread", &[]),
            Some(Value::Array(lines)) => lines
                .iter()
                .map(|line| {
                    let pair = line.as_array().map_or(&[][..], Vec::as_slice);
                    pair.iter().map(Lump::shown).collect::<Vec<_>>().join(" ")
                })
                .collect::<Vec<_>>()
                .join(", "),
            Some(other) => Lump::shown(other),
        }
    }

    /// Networks by title; the addresses as well when only a part of a network is meant.
    fn who(&self, parts: &[Value]) -> String {
        parts
            .iter()
            .map(|part| {
                let title = self.title(&Lump::text(part, "segment"));
                if Lump::yes(part, "whole") { title } else { format!("{title} ({})", Lump::text(part, "space")) }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}
