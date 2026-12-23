//! The snapshot in words, for an agent: projects first, then what is present but idle, then what runs without compose, what stands behind
//! DSM's proxy, and the port a new app takes next.

use super::{Container, Containers, FreeAnswer, ProjectState};
use crate::iso::Iso;
use crate::letters::Letters;
use crate::listening::{FreePort, Listening};
use crate::scribe::Scribe;
use crate::tongue::Tongue;
use crate::value_text::ValueText;
use crate::values::Truth;
use serde_json::{Map, Value, json};

/// The snapshot told in one language.
pub struct ContainersText<'a> {
    containers: &'a Containers,
    tongue: &'a Tongue,
    /// What listens on the host right now: it decides, with the proxy and Docker, the free port.
    listening: &'a Listening,
}

impl<'a> ContainersText<'a> {
    /// The snapshot `containers` told in `tongue`.
    pub fn new(containers: &'a Containers, tongue: &'a Tongue, listening: &'a Listening) -> Self {
        Self { containers, tongue, listening }
    }

    fn say(&self, key: &str, parts: &[(&str, String)]) -> String {
        self.tongue.say(key, parts)
    }

    fn heading(&self, level: &str, key: &str) -> String {
        format!("{level} {}", self.say(key, &[]))
    }

    /// The whole text.
    pub fn markdown(&self) -> String {
        let lines = match self.containers.payload() {
            None => vec![
                self.heading("#", "containers.title-unknown"),
                String::new(),
                self.say(self.containers.missing_key(), &[]),
                String::new(),
            ],
            Some(payload) => {
                [self.head(payload), self.live(), self.idle(), self.outside(), self.behind(), self.free(), self.notes()].concat()
            }
        };
        format!("{}\n", Letters::rstrip(&lines.join("\n")))
    }

    fn head(&self, payload: &Map<String, Value>) -> Vec<String> {
        let host = payload.get("host").and_then(Value::as_object);
        let named = |key: &str| {
            host.and_then(|host| host.get(key)).filter(|value| Truth::of(value)).map_or_else(|| "?".to_string(), ValueText::of)
        };
        let mut parts = vec![
            ("taken", payload.get("taken").map_or_else(|| "?".to_string(), ValueText::of)),
            ("docker", named("docker")),
            ("os", named("os")),
        ];
        let every = self.containers.every();
        let taken = if every.on() {
            parts.push(("minutes", every.minutes().unwrap_or_else(|| "?".to_string())));
            self.say("containers.taken", &parts)
        } else {
            self.say("containers.taken-asked", &parts)
        };
        let mut lines =
            vec![format!("# {}", self.say("containers.title", &[("host", named("name"))])), String::new(), taken, String::new()];
        if self.containers.stale() {
            let age = self.containers.age().filter(|age| *age != 0.0).map_or_else(|| "?".to_string(), |age| self.span(age));
            lines.extend([format!("**{}**", self.say("containers.stale", &[("age", age)])), String::new()]);
        }
        lines
    }

    /// The projects with something running. Stopped ones are told apart, in `idle`.
    fn live(&self) -> Vec<String> {
        let mut rows = Vec::new();
        for entry in self
            .containers
            .projects()
            .iter()
            .filter(|entry| matches!(entry.state(), ProjectState::Running | ProjectState::Partly))
        {
            for one in &entry.containers {
                let mut row = vec![entry.project.clone(), Self::or_dash(one.get("service"))];
                row.extend(self.seen(one));
                rows.push(row);
            }
        }
        if rows.is_empty() {
            return Vec::new();
        }
        let head = ["project", "service", "container", "image", "state", "health", "up", "ports"];
        [vec![self.heading("##", "containers.projects"), String::new()], self.table(&head, &rows)].concat()
    }

    /// A container's own cells: its name, image, state, health, how long it has run, and its ports.
    fn seen(&self, one: &Container) -> [Value; 6] {
        let field = |key: &str| one.get(key).cloned().unwrap_or(Value::Null);
        [
            field("name"),
            field("image"),
            json!(self.state(one)),
            json!(self.health(one)),
            json!(self.up(one)),
            json!(self.ports(one)),
        ]
    }

    fn idle(&self) -> Vec<String> {
        let rows: Vec<Vec<Value>> = self
            .containers
            .projects()
            .iter()
            .filter(|entry| entry.state().idle())
            .map(|entry| {
                let what = self.say(&format!("containers.idle.{}", entry.state().code()), &[]);
                vec![entry.project.clone(), entry.folder.clone(), Self::or_dash(Some(&entry.compose)), json!(what)]
            })
            .collect();
        if rows.is_empty() {
            return Vec::new();
        }
        let intro = [self.heading("##", "containers.idle"), String::new(), self.say("containers.idle.hint", &[]), String::new()];
        [intro.to_vec(), self.table(&["project", "folder", "compose", "what"], &rows)].concat()
    }

    fn outside(&self) -> Vec<String> {
        let rows: Vec<Vec<Value>> = self.containers.loose().into_iter().map(|one| self.seen(one).to_vec()).collect();
        if rows.is_empty() {
            return Vec::new();
        }
        let head = ["container", "image", "state", "health", "up", "ports"];
        [vec![self.heading("##", "containers.loose"), String::new()], self.table(&head, &rows)].concat()
    }

    /// The ports behind DSM's reverse proxy: the ports of apps in the host's network that Docker cannot know, and which ones a new app
    /// must not take.
    fn behind(&self) -> Vec<String> {
        if let Some(missing) = self.containers.gate().and_then(|gate| gate.get("missing")).filter(|missing| Truth::of(missing)) {
            return vec![
                self.heading("##", "containers.proxy"),
                String::new(),
                self.say(&ValueText::of(missing), &[]),
                String::new(),
            ];
        }
        let rows: Vec<Vec<Value>> = self
            .containers
            .proxied()
            .into_iter()
            .map(|row| {
                let leads = if row.nas {
                    self.say("containers.proxy.nas", &[])
                } else {
                    self.say("containers.proxy.machine", &[("host", row.host)])
                };
                vec![json!(row.port), json!(row.name), json!(leads)]
            })
            .collect();
        if rows.is_empty() {
            return Vec::new();
        }
        let intro =
            [self.heading("##", "containers.proxy"), String::new(), self.say("containers.proxy.intro", &[]), String::new()];
        [intro.to_vec(), self.table(&["port", "address", "leads"], &rows)].concat()
    }

    /// The port a new app takes next, or why the map names none.
    fn free(&self) -> Vec<String> {
        let FreeAnswer { port, listening, missing } = self.containers.free_port(self.listening);
        let span =
            [("first", FreePort::FIRST.to_string()), ("last", FreePort::LAST.to_string()), ("step", FreePort::STEP.to_string())];
        let why = || ("why", self.say(&ValueText::of(&missing), &[]));
        let said = match port {
            None if missing == "free-port.none-left" => self.say("free-port.none-left", &span),
            None => self.say("free-port.unknown", &[why()]),
            Some(port) if listening == Some(true) => {
                self.say("free-port.free", &[[("port", port.to_string())].as_slice(), &span].concat())
            }
            Some(port) => self.say("free-port.unchecked", &[("port", port.to_string()), why()]),
        };
        vec![self.heading("##", "free-port"), String::new(), said, String::new()]
    }

    fn notes(&self) -> Vec<String> {
        let mut lines = vec![self.heading("##", "containers.about"), String::new()];
        lines.extend(
            ["json", "secrets", "ports", "fresh"].map(|key| format!("- {}", self.say(&format!("containers.about.{key}"), &[]))),
        );
        lines.push(String::new());
        lines
    }

    // --- one cell at a time --------------------------------------------------------------------------------------------------------

    fn state(&self, one: &Container) -> String {
        let state = one.get("state").filter(|state| Truth::of(state)).map_or_else(|| "?".to_string(), ValueText::of);
        let key = format!("containers.state.{state}");
        let mut said = if self.tongue.has(&key) { self.say(&key, &[]) } else { state };
        if one.get("state").is_some_and(|state| state == "exited")
            && let Some(code) = one.get("exit_code").filter(|code| !code.is_null())
        {
            said.push_str(&format!(" ({})", ValueText::of(code)));
        }
        said
    }

    fn health(&self, one: &Container) -> String {
        let Some(health) = one.get("health").filter(|health| Truth::of(health)) else {
            return "\u{2014}".to_string();
        };
        let health = ValueText::of(health);
        let key = format!("containers.health.{health}");
        if self.tongue.has(&key) { self.say(&key, &[]) } else { health }
    }

    /// How long it has been running, as of the snapshot — not as of reading.
    fn up(&self, one: &Container) -> String {
        let started = one.get("started").and_then(Value::as_str).and_then(Iso::read);
        match (one.get("state").and_then(Value::as_str), self.containers.taken(), started) {
            (Some("running"), Some(taken), Some(started)) => self.span(taken - started),
            _ => "\u{2014}".to_string(),
        }
    }

    /// The ports Docker publishes, or «host network», whose ports Docker does not know; then the port behind DSM's proxy, when the
    /// container is served through it.
    fn ports(&self, one: &Container) -> String {
        let place = if one.get("network").and_then(Value::as_str) == Some("host") {
            self.say("containers.host-network", &[])
        } else {
            let ports = one.get("ports").and_then(Value::as_array).into_iter().flatten();
            ports.map(ValueText::of).collect::<Vec<_>>().join(", ")
        };
        let doors = self.containers.doors();
        let proxied = Containers::proxy_for(one, &doors)
            .map(|door| self.say("containers.proxied", &[("port", door.backend().1.to_string()), ("name", door.name.clone())]));
        let parts: Vec<String> = [Some(place), proxied].into_iter().flatten().filter(|part| !part.is_empty()).collect();
        if parts.is_empty() { "\u{2014}".to_string() } else { parts.join("; ") }
    }

    /// Two largest parts, in the map's own units: "3d 4h", "2h 15m".
    fn span(&self, seconds: f64) -> String {
        let mut seconds = (seconds as i64).max(0);
        let mut parts = Vec::new();
        for (unit, size) in [("d", 86_400), ("h", 3600), ("m", 60)] {
            if seconds >= size || (unit == "m" && parts.is_empty()) {
                parts.push(self.say(&format!("span.unit.{unit}"), &[("number", (seconds / size).to_string())]));
                seconds %= size;
            }
        }
        parts.truncate(2);
        parts.join(" ")
    }

    /// A value, or a dash where it says nothing.
    fn or_dash(value: Option<&Value>) -> Value {
        value.filter(|value| Truth::of(value)).cloned().unwrap_or_else(|| json!("\u{2014}"))
    }

    fn table(&self, keys: &[&str], rows: &[Vec<Value>]) -> Vec<String> {
        let head: Vec<String> = keys.iter().map(|key| self.say(&format!("containers.col.{key}"), &[])).collect();
        let mut lines = vec![format!("| {} |", head.join(" | ")), format!("|{}|", vec!["---"; head.len()].join("|"))];
        lines.extend(rows.iter().map(|row| format!("| {} |", row.iter().map(Self::cell).collect::<Vec<_>>().join(" | "))));
        lines.push(String::new());
        lines
    }

    /// A table cell: the value as Python's `str()` wrote it, then the scribe's rule of a cell — a dash for nothing, a bar escaped.
    fn cell(value: &Value) -> String {
        match value {
            Value::Null | Value::String(_) => Scribe::cell(value),
            other => Scribe::cell(&json!(ValueText::of(other))),
        }
    }
}
