//! The same map, but in words: for whoever reads rather than looks.
//!
//! The picture is drawn by a browser, and an agent has no business in it: clicking is not something it does, and retelling a drawing means
//! making things up. So the same facts are given as text, in tables that read the same way to a human and to a program.
//!
//! Nothing is worked out again here. This is exactly the lump that goes to the page, only said in words — otherwise the text and the
//! picture would one day disagree.

#[path = "scribe_gate.rs"]
mod gate;
#[path = "scribe_guide.rs"]
mod guide;
#[path = "scribe_lump.rs"]
mod lump;

use crate::pattern::Pattern;
use crate::tongue::Tongue;
use lump::Lump;
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

pub use guide::Guide;

/// How the router writes a span: "21w5d3h54m45s". Two leading parts are enough for a human.
static SPAN: LazyLock<Regex> = LazyLock::new(|| Pattern::of(r"([0-9]+)([wdhms])"));

/// One telling of the network: holds the lump and lays it out in sections.
pub struct Scribe<'a> {
    payload: &'a Value,
    tongue: &'a Tongue,
}

impl<'a> Scribe<'a> {
    /// The telling of this lump in this language.
    pub fn of(payload: &'a Value, tongue: &'a Tongue) -> Self {
        Self { payload, tongue }
    }

    fn say(&self, key: &str, parts: &[(&str, String)]) -> String {
        self.tongue.say(key, parts)
    }

    /// "21w5d3h54m45s" becomes "seen 21w 5d ago". "never" means not at this address; nothing, nothing.
    pub fn ago(last: &str, tongue: &Tongue) -> String {
        if last.is_empty() {
            return String::new();
        }
        if last == "never" {
            return tongue.say("ago.never", &[]);
        }
        let parts: Vec<String> = SPAN
            .captures_iter(last)
            .filter_map(|part| {
                Some(
                    tongue.say(&format!("span.unit.{}", part.get(2)?.as_str()), &[("number", part.get(1)?.as_str().to_string())]),
                )
            })
            .take(2)
            .collect();
        if parts.is_empty() { String::new() } else { tongue.say("ago.seen", &[("span", parts.join(" "))]) }
    }

    /// A table cell. A bar inside a value would tear the table apart, so it is escaped; nothing is a dash.
    pub fn cell(value: &Value) -> String {
        let text = Lump::shown(value);
        let text = if value.is_null() || text.is_empty() { "\u{2014}".to_string() } else { text };
        text.replace('|', "\\|").replace('\n', " ")
    }

    fn table(head: &[String], rows: &[Vec<Value>]) -> Vec<String> {
        if rows.is_empty() {
            return Vec::new();
        }
        let mut lines = vec![format!("| {} |", head.join(" | ")), format!("|{}|", vec!["---"; head.len()].join("|"))];
        lines.extend(rows.iter().map(|row| format!("| {} |", row.iter().map(Self::cell).collect::<Vec<_>>().join(" | "))));
        lines.push(String::new());
        lines
    }

    /// A network's title by its key; the internet and the router by their words; anything else as itself.
    pub fn title(&self, key: &str) -> String {
        let ends = self.payload.get("ends");
        let end = |name: &str| ends.and_then(|ends| ends.get(name)).and_then(Value::as_str).unwrap_or(name).to_string();
        if let Some(segment) = Lump::list(self.payload, "segments").iter().find(|segment| Lump::text(segment, "key") == key) {
            return Lump::text(segment, "title");
        }
        if key == end("internet") {
            return self.say("end.internet", &[]);
        }
        if key == end("router") {
            return self.say("end.router", &[]);
        }
        key.to_string()
    }

    fn seat_of(device: &Value) -> Option<&Value> {
        let seats = Lump::list(device, "seats");
        seats.iter().find(|seat| Lump::yes(seat, "online")).or_else(|| seats.first())
    }

    /// This network's devices. Home is where a device is now; failing that, where it is remembered.
    fn living(&self, key: &str) -> Vec<&'a Value> {
        let mut found: Vec<&Value> = Lump::list(self.payload, "devices")
            .iter()
            .filter(|device| {
                let homes: Vec<String> = Lump::list(device, "homes").iter().map(Lump::shown).collect();
                let places = if homes.is_empty() {
                    Lump::list(device, "seats").iter().map(|seat| Lump::text(seat, "segment")).collect()
                } else {
                    homes
                };
                places.iter().any(|place| place == key)
            })
            .collect();
        found.sort_by_key(|device| (!Lump::yes(device, "online"), Lump::text(device, "name").to_lowercase()));
        found
    }

    fn head(&self) -> Vec<String> {
        let taken = Lump::text(self.payload, "taken");
        let taken = if taken.is_empty() { self.say("md.taken-unknown", &[]) } else { taken };
        vec![
            format!("# {}", self.say("md.title", &[])),
            String::new(),
            self.say("md.taken", &[("taken", taken)]),
            String::new(),
            self.say("md.intro", &[]),
            String::new(),
        ]
    }

    fn networks(&self) -> Vec<String> {
        // A name may be the map's own, or it may be the interface's name on the router. The second column earns its place only in the
        // first case: two equal columns explain nothing. The yard beyond the gate has a section of its own, below: its rules are not ours.
        let ours: Vec<&Value> =
            Lump::list(self.payload, "segments").iter().filter(|segment| !Lump::yes(segment, "outside")).collect();
        let renamed = ours.iter().any(|segment| Lump::text(segment, "title") != Lump::text(segment, "key"));
        let mut rows = Vec::new();
        for segment in &ours {
            let key = Lump::text(segment, "key");
            let living = self.living(&key);
            let here = living.iter().filter(|device| Lump::yes(device, "online")).count();
            let mut row = vec![Value::String(Lump::text(segment, "title"))];
            if renamed {
                row.push(Value::String(key.clone()));
            }
            let vlan = segment
                .get("vlan")
                .filter(|vlan| Lump::truthy(vlan))
                .cloned()
                .unwrap_or_else(|| Value::String(self.say("md.vlan.none", &[])));
            let lives = if Lump::yes(segment, "temporary") { "md.lives.temporary" } else { "md.lives.always" };
            row.extend([
                Value::String(Lump::text(segment, "network")),
                vlan,
                Value::String(Lump::text(segment, "gateway")),
                Value::String(self.say("md.online.count", &[("here", here.to_string()), ("all", living.len().to_string())])),
                Value::String(self.say(lives, &[])),
            ]);
            rows.push(row);
        }
        let mut head = vec![self.say("md.col.title", &[])];
        if renamed {
            head.push(self.say("md.col.interface", &[]));
        }
        head.extend(
            ["md.col.addresses", "md.col.vlan", "md.col.gateway", "md.col.online", "md.col.lives"].map(|key| self.say(key, &[])),
        );
        let about = self.say(if renamed { "md.networks.renamed" } else { "md.networks.same" }, &[]);
        let mut lines = vec![format!("## {}", self.say("md.networks.head", &[])), String::new(), about, String::new()];
        lines.extend(Self::table(&head, &rows));
        lines
    }

    fn access(&self) -> Vec<String> {
        let mut rows = Vec::new();
        for road in Lump::list(self.payload, "roads") {
            let width = Lump::text(road, "width");
            if width == "shut" {
                continue;
            }
            let mut allowed = self.say(&format!("md.width.{width}"), &[]);
            let signs: Vec<String> = Lump::list(road, "signs").iter().map(Lump::shown).collect();
            if !signs.is_empty() {
                allowed = format!("{allowed}: {}", signs.join("; "));
            }
            if Lump::yes(road, "shutTo") {
                allowed += &self.say("md.access.except", &[("where", Lump::text(road, "shutTo"))]);
            }
            let mut rules: Vec<String> = Vec::new();
            for opening in Lump::list(road, "openings") {
                for rule in Lump::list(opening, "rules") {
                    let said = self
                        .say("md.access.rule", &[("index", Lump::text(rule, "index")), ("comment", Lump::text(rule, "comment"))]);
                    if !rules.contains(&said) {
                        rules.push(said);
                    }
                }
            }
            let rules = if rules.is_empty() { self.say("md.access.no-rule", &[]) } else { rules.join("; ") };
            let only = Lump::text(road, "only");
            let who =
                if only.is_empty() { self.say("md.access.anyone", &[]) } else { self.say("md.access.only", &[("name", only)]) };
            let ends = [self.title(&Lump::text(road, "source")), self.title(&Lump::text(road, "target"))];
            rows.push([ends[0].clone(), ends[1].clone(), allowed, who, rules].map(Value::String).to_vec());
        }
        let head = ["md.col.from", "md.col.to", "md.col.allowed", "md.col.who", "md.col.opened-by"].map(|key| self.say(key, &[]));
        let mut lines = vec![
            format!("## {}", self.say("md.access.head", &[])),
            String::new(),
            self.say("md.access.intro", &[]),
            String::new(),
        ];
        lines.extend(Self::table(&head, &rows));
        lines
    }

    fn devices(&self) -> Vec<String> {
        let mut lines = vec![
            format!("## {}", self.say("md.devices.head", &[])),
            String::new(),
            self.say("md.devices.intro", &[]),
            String::new(),
        ];
        for segment in Lump::list(self.payload, "segments") {
            if Lump::yes(segment, "outside") {
                // Told in the outpost's own section, with what the router saw there.
                continue;
            }
            let found = self.living(&Lump::text(segment, "key"));
            if found.is_empty() {
                continue;
            }
            let rows: Vec<Vec<Value>> = found.iter().map(|device| self.device_row(device)).collect();
            lines.push(format!("### {} \u{b7} {}", Lump::text(segment, "title"), Lump::text(segment, "network")));
            lines.push(String::new());
            let head =
                ["md.col.name", "md.col.address", "md.col.kind", "md.col.state", "md.col.twin"].map(|key| self.say(key, &[]));
            lines.extend(Self::table(&head, &rows));
        }
        lines
    }

    fn device_row(&self, device: &Value) -> Vec<Value> {
        let seat = Self::seat_of(device);
        let state = if Lump::yes(device, "online") {
            self.say("md.state.online", &[])
        } else {
            let ago = seat.map(|seat| Self::ago(&Lump::text(seat, "last"), self.tongue)).filter(|ago| !ago.is_empty());
            ago.unwrap_or_else(|| self.say("md.state.offline", &[]))
        };
        let name = Lump::text(device, "name");
        let name = if name.is_empty() { self.say("md.device.nameless", &[]) } else { name };
        let kind = Lump::text(device, "kind");
        let kind = if kind.is_empty() { self.say("md.kind.unknown", &[]) } else { self.say(&format!("kind.{kind}"), &[]) };
        let twin = if Lump::yes(device, "twin") { self.say("md.yes", &[]) } else { String::new() };
        // absent-ok: a device with no seat has no address to show, and the cell says so with a dash.
        let ip = seat.map(|seat| Lump::text(seat, "ip")).unwrap_or_default();
        [name, ip, kind, state, twin].map(Value::String).to_vec()
    }

    fn outpost(&self) -> Vec<String> {
        let Some(post) = self.payload.get("outpost").filter(|post| Lump::truthy(post)) else {
            return Vec::new();
        };
        let gate = Lump::text(post, "gate");
        let about = self.say(
            "md.outpost.about",
            &[
                ("network", Lump::text(post, "network")),
                ("interface", Lump::text(post, "interface")),
                ("ours", Lump::text(post, "ours")),
            ],
        ) + &(if gate.is_empty() {
            self.say("md.outpost.no-gate", &[])
        } else {
            self.say("md.outpost.gate", &[("gate", gate)])
        });
        let mut lines = vec![
            format!("## {}", self.say("md.outpost.head", &[])),
            String::new(),
            about,
            String::new(),
            self.say("md.outpost.not-ours", &[]),
            String::new(),
        ];
        let rows: Vec<Vec<Value>> = Lump::list(post, "neighbours")
            .iter()
            .map(|one| vec![Value::String(Lump::text(one, "ip")), Value::String(Lump::text(one, "mac"))])
            .collect();
        if rows.is_empty() {
            lines.extend([self.say("md.outpost.none-seen", &[]), String::new()]);
        } else {
            lines.extend(Self::table(&[self.say("md.col.address", &[]), self.say("md.col.mac", &[])], &rows));
        }
        lines
    }

    /// What the map did not understand. Without this the text would look fuller than it is.
    fn doubts(&self) -> Vec<String> {
        let notes: Vec<String> = Lump::list(self.payload, "notes").iter().map(Lump::shown).collect();
        let findings: Vec<String> = Lump::list(self.payload, "findings")
            .iter()
            .map(|finding| {
                let kind = self.say(&format!("find.kind.{}", Lump::text(finding, "kind")), &[]);
                self.say("md.doubts.finding", &[("kind", kind), ("text", Lump::text(finding, "text"))])
            })
            .collect();
        let mut lines = vec![format!("## {}", self.say("md.doubts.head", &[])), String::new()];
        if notes.is_empty() && findings.is_empty() {
            lines.extend([self.say("md.doubts.none", &[]), String::new()]);
            return lines;
        }
        lines.extend([self.say("md.doubts.intro", &[]), String::new()]);
        lines.extend(findings.into_iter().chain(notes).map(|line| format!("- {line}")));
        lines.push(String::new());
        lines
    }

    fn machine(&self) -> Vec<String> {
        let mut lines = vec![format!("## {}", self.say("md.machine.head", &[])), String::new()];
        lines.extend(
            ["map", "history", "story", "refresh", "specs"]
                .map(|key| format!("- {}", self.say(&format!("md.machine.{key}"), &[]))),
        );
        lines.extend([String::new(), self.say("md.machine.readonly", &[]), String::new()]);
        lines
    }

    /// The whole telling, as Markdown.
    pub fn markdown(&self) -> String {
        let sections = [
            self.head(),
            self.networks(),
            self.access(),
            self.gate(),
            self.devices(),
            self.outpost(),
            self.doubts(),
            self.machine(),
        ];
        format!("{}\n", sections.concat().join("\n").trim_end())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tongue::Shelf;
    use serde_json::json;

    fn shelf() -> Shelf {
        Shelf::of([
            ("en".to_string(), serde_json::from_str(include_str!("../../../web/lang/en.json")).unwrap()),
            ("ru".to_string(), serde_json::from_str(include_str!("../../../web/lang/ru.json")).unwrap()),
        ])
    }

    #[test]
    fn a_span_becomes_words_in_the_readers_language() {
        let (en, ru) = (shelf().tongue("en"), shelf().tongue("ru"));
        assert_eq!(Scribe::ago("21w5d3h54m45s", &en), "seen 21w 5d ago");
        assert_eq!(Scribe::ago("1m36s", &en), "seen 1m 36s ago");
        assert_eq!(Scribe::ago("never", &en), "not seen at this address yet");
        assert_eq!(Scribe::ago("", &en), "");
        assert_eq!(Scribe::ago("1m36s", &ru), "видели 1 мин 36 с назад");
    }

    #[test]
    fn a_bar_inside_a_name_does_not_break_the_table() {
        assert_eq!(Scribe::cell(&json!("Bob | Foreman")), "Bob \\| Foreman");
        assert_eq!(Scribe::cell(&json!("")), "\u{2014}");
        assert_eq!(Scribe::cell(&json!(null)), "\u{2014}");
        assert_eq!(Scribe::cell(&json!(20)), "20");
    }
}
