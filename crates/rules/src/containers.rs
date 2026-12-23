//! What runs on the map's own host: its containers and compose projects, told to agents.
//!
//! Agents put applications on the NAS by the approved schemes, and the first question there is "is it there already?". Not every agent
//! may ssh to the NAS, and that is on purpose. So the map answers over HTTP, the way it answers about the network: /containers.md and
//! /api/containers.
//!
//! Two halves share one file, data/containers.json, and this module is the one place that says what is in it:
//!
//! - The watcher asks Docker which containers there are, and lists the folders beside the map's own that hold a compose file: `Round`
//!   puts its answers together; Docker's socket is `outside::docker`, the folders and the file are `files`, and the process that does
//!   it every round is the server's `lan-map containers`.
//! - The map reads the file and tells it: by project, what is present but not running, and when the snapshot was taken. A watcher on a
//!   schedule whose snapshot is three intervals old is called stale, not passed off as live; one that answers only when asked is as fresh
//!   as the last question, and the time at the top says when that was.
//!
//! Nothing secret leaves Docker. Only the fields `Round` names are copied: never the environment, the command line, the mounts, or any
//! label but compose's three and the home's own `arpa.home.lan.name`.
//!
//! The file is written by the watcher alone, so it has its shape. A file somebody broke by hand is told as far as it reads: a list item
//! that is no table is no container, a field of an unexpected kind is told as Python's `str()` wrote it, and a schedule or a time that
//! is no number or no moment makes the snapshot stale rather than fresh.

#[path = "containers_every.rs"]
mod every;
#[path = "containers_projects.rs"]
mod projects;
#[path = "containers_round.rs"]
mod round;
#[path = "containers_text.rs"]
mod text;

pub use every::Every;
pub use projects::{Project, ProjectState};
pub use round::{Round, Unexpected};
pub use text::ContainersText;

use crate::gate::Door;
use crate::iso::Iso;
use crate::listening::{FreePort, Listening, Missing};
use crate::tongue::Tongue;
use crate::values::Truth;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// One container of the snapshot, as the watcher wrote it.
pub type Container = Map<String, Value>;

/// What data/containers.json held when the map read it.
#[derive(Debug, Clone, PartialEq)]
pub enum Written {
    /// No file: the watcher has not written one yet.
    NoFile,
    /// A file that does not read as a snapshot: unreadable, no JSON, or JSON that is no table.
    Unreadable,
    /// The snapshot.
    Snapshot(Map<String, Value>),
}

impl Written {
    /// What a file that read as JSON holds: a table is a snapshot, anything else is a file that does not read as one.
    pub fn of(value: Value) -> Self {
        match value {
            Value::Object(payload) => Self::Snapshot(payload),
            _ => Self::Unreadable,
        }
    }

    /// Why there is nothing to tell, as a key of the dictionaries; `None` when there is a snapshot.
    pub fn missing(&self) -> Option<&'static str> {
        match self {
            Self::NoFile => Some("containers.none"),
            Self::Unreadable => Some("containers.unreadable"),
            Self::Snapshot(_) => None,
        }
    }
}

/// A port behind DSM's proxy: «port → name → where it leads».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proxied {
    /// The port the name leads to.
    pub port: u16,
    /// The name.
    pub name: String,
    /// The host it leads to.
    pub host: String,
    /// Whether that host is the NAS itself.
    pub nas: bool,
}

impl Proxied {
    /// The row as /api/containers tells it.
    pub fn payload(&self) -> Value {
        json!({"port": self.port, "name": self.name, "host": self.host, "nas": self.nas})
    }
}

/// The port a new app takes next, or why the map names none.
#[derive(Debug, Clone, PartialEq)]
pub struct FreeAnswer {
    /// The port; `None` when none is named.
    pub port: Option<u16>,
    /// Whether the host's own tables were read to call it free; `None` when no port was looked for.
    pub listening: Option<bool>,
    /// Why no port is named, or why the one named is not called free: a key of the dictionaries, or the gate's own reason as the snapshot
    /// wrote it; "" when the port is free.
    pub missing: Value,
}

impl FreeAnswer {
    /// The answer as /api/containers tells it: `{"port", "first", "last", "step", "listening", "missing"}`.
    pub fn payload(&self) -> Value {
        let mut answer = Map::new();
        answer.insert("port".into(), json!(self.port));
        answer.extend(FreePort::span());
        answer.insert("listening".into(), json!(self.listening));
        answer.insert("missing".into(), self.missing.clone());
        Value::Object(answer)
    }
}

/// The last snapshot as the map tells it, at the moment `now`.
#[derive(Debug, Clone, PartialEq)]
pub struct Containers {
    written: Written,
    now: f64,
}

impl Containers {
    /// A snapshot this many intervals old is stale: the watcher is not running.
    pub const STALE: f64 = 3.0;

    /// The snapshot as it was read, told at `now`, in seconds.
    pub fn new(written: Written, now: f64) -> Self {
        Self { written, now }
    }

    /// The snapshot; `None` when there is none to tell.
    pub fn payload(&self) -> Option<&Map<String, Value>> {
        match &self.written {
            Written::Snapshot(payload) => Some(payload),
            _ => None,
        }
    }

    /// Why there is nothing to tell, as a key of the dictionaries; `None` when there is a snapshot.
    pub fn missing(&self) -> Option<&'static str> {
        self.written.missing()
    }

    /// The key that says why there is nothing, "" when there is a snapshot: the answers name it so.
    fn missing_key(&self) -> &'static str {
        // absent-ok: with a snapshot nothing is missing, and the answers have always said that as "".
        self.missing().unwrap_or_default()
    }

    fn field(&self, key: &str) -> Option<&Value> {
        self.payload().and_then(|payload| payload.get(key))
    }

    /// A field as the answers echo it, `default` when the snapshot does not have it.
    fn echoed(&self, key: &str, default: Value) -> Value {
        self.field(key).cloned().unwrap_or(default)
    }

    /// When the snapshot was taken, in seconds; `None` when it holds no moment.
    pub fn taken(&self) -> Option<f64> {
        self.field("taken").and_then(Value::as_str).and_then(Iso::read)
    }

    /// How old the snapshot is, in seconds; `None` when it holds no moment.
    pub fn age(&self) -> Option<f64> {
        self.taken().map(|taken| self.now - taken)
    }

    /// The watcher's schedule. A snapshot older than the field was taken hourly.
    pub fn every(&self) -> Every {
        Every::of(self.field("every"))
    }

    /// Too old to be the present: three intervals of a watcher on a schedule. A watcher that answers only when asked is never stale — its
    /// snapshot is as old as the last question. A snapshot with no readable time, or a schedule that is no number, is stale either way.
    pub fn stale(&self) -> bool {
        if self.payload().is_none() {
            return false;
        }
        let Some(age) = self.age() else {
            return true;
        };
        self.every().seconds().is_none_or(|every| every > 0.0 && age > every * Self::STALE)
    }

    /// The containers of the snapshot: an item that is no table is no container.
    pub fn containers(&self) -> Vec<&Container> {
        self.field("containers")
            .and_then(Value::as_array)
            .map_or_else(Vec::new, |all| all.iter().filter_map(Value::as_object).collect())
    }

    /// Every compose project: its folder, its containers, and how many of them run.
    pub fn projects(&self) -> Vec<Project<'_>> {
        self.payload().map_or_else(Vec::new, |payload| Project::all(payload, &self.containers()))
    }

    /// Containers started without compose: they belong to no project.
    pub fn loose(&self) -> Vec<&Container> {
        self.containers().into_iter().filter(|one| !one.get("project").is_some_and(Truth::of)).collect()
    }

    /// What the stack of containers by the host's yard says: counts, not the list.
    pub fn summary(&self) -> Value {
        if self.payload().is_none() {
            return json!({"missing": self.missing_key(), "host": "", "running": 0, "idle": 0, "unhealthy": 0, "stale": false, "taken": ""});
        }
        let is = |one: &Container, key: &str, value: &str| one.get(key).is_some_and(|have| have == value);
        let running: Vec<&Container> = self.containers().into_iter().filter(|one| is(one, "state", "running")).collect();
        // Docker may call a container unhealthy after a clean stop, so the word counts only for the ones that run.
        let unhealthy = running.iter().filter(|one| is(one, "health", "unhealthy")).count();
        let idle = self.projects().iter().filter(|entry| entry.state().idle()).count();
        let host = self.field("host").filter(|host| Truth::of(host)).and_then(Value::as_object).and_then(|host| host.get("name"));
        json!({"missing": "", "host": host.cloned().unwrap_or_else(|| json!("")), "running": running.len(), "idle": idle,
               "unhealthy": unhealthy, "stale": self.stale(), "taken": self.echoed("taken", json!(""))})
    }

    /// DSM's gate as the watcher read it beside the containers; `None` when it did not, or wrote what is no reading.
    fn gate(&self) -> Option<&Map<String, Value>> {
        self.field("gate").filter(|gate| Truth::of(gate)).and_then(Value::as_object)
    }

    /// The names DSM's reverse proxy serves, as the watcher read them beside the containers.
    pub fn doors(&self) -> Vec<Door> {
        Door::all(self.gate().and_then(|gate| gate.get("doors")))
    }

    /// «Port → name → where it leads»: every port behind DSM's proxy, by port. A port here is taken, though Docker may know nothing of it.
    pub fn proxied(&self) -> Vec<Proxied> {
        let mut rows: Vec<Proxied> = self
            .doors()
            .iter()
            .map(|door| {
                let (host, port) = door.backend();
                Proxied { port, name: door.name.clone(), nas: door.local(""), host }
            })
            .collect();
        rows.sort_by(|one, other| (one.port, &one.name).cmp(&(other.port, &other.name)));
        rows
    }

    /// The proxy's door a container is served through: the one its label names, in any network. With no label, only in the host's
    /// network: the one whose name starts with its project's, since an app has one name for everything. In Docker's own network a
    /// project is often many containers, and its name would fit them all. A label naming no door finds none: no guess in its place.
    pub fn proxy_for<'d>(container: &Container, doors: &'d [Door]) -> Option<&'d Door> {
        if let Some(served) = container.get("served").filter(|served| Truth::of(served)) {
            return doors.iter().find(|door| served.as_str() == Some(door.name.as_str()));
        }
        if container.get("network").and_then(Value::as_str) != Some("host") {
            return None;
        }
        let project = container.get("project").filter(|project| Truth::of(project))?;
        doors.iter().find(|door| door.name.split('.').next() == project.as_str())
    }

    /// Every port Docker publishes on the host, by the snapshot. `None` when the snapshot is older than this field and does not say, or
    /// says it as no list.
    pub fn host_ports(&self) -> Option<BTreeSet<u16>> {
        let mut found = BTreeSet::new();
        for one in self.containers() {
            let ports = one.get("host_ports")?.as_array()?;
            // A port is a number, and Python's 18150.0 was the port 18150 all the same.
            found.extend(ports.iter().filter_map(Value::as_f64).filter(|port| port.fract() == 0.0).filter_map(Self::port));
        }
        Some(found)
    }

    fn port(number: f64) -> Option<u16> {
        (0.0..=f64::from(u16::MAX)).contains(&number).then_some(number as u16)
    }

    /// The port a new app takes next: none behind the proxy, none Docker publishes and, when the host's tables read, none the host listens
    /// on. With no reading of the proxy there is no answer: a port behind it is taken even while its app is stopped and nothing listens.
    pub fn free_port(&self, listening: &Listening) -> FreeAnswer {
        let refused = |missing: Value| FreeAnswer { port: None, listening: None, missing };
        if self.payload().is_none() {
            return refused(json!(self.missing_key()));
        }
        let published = self.host_ports();
        let why = match self.gate() {
            None => json!("gate.not-read"),
            Some(gate) => match gate.get("missing").filter(|missing| Truth::of(missing)) {
                Some(missing) => missing.clone(),
                None => json!(if published.is_none() { "free-port.old-snapshot" } else { "" }),
            },
        };
        let (false, Some(published)) = (Truth::of(&why), published) else {
            return refused(why);
        };
        let mut taken: BTreeSet<u16> = self.proxied().iter().map(|row| row.port).chain(published).collect();
        let known = listening.ports();
        taken.extend(known.into_iter().flatten());
        let looked = Some(known.is_some());
        match FreePort::first(&taken) {
            None => FreeAnswer { port: None, listening: looked, missing: json!("free-port.none-left") },
            Some(port) => {
                FreeAnswer { port: Some(port), listening: looked, missing: json!(listening.missing().map_or("", Missing::key)) }
            }
        }
    }

    /// The snapshot as /api/containers answers it: what /containers.md tells in words.
    pub fn api(&self, listening: &Listening) -> Value {
        if self.payload().is_none() {
            return json!({"missing": self.missing_key(), "taken": "", "stale": false, "projects": [], "loose": [], "proxied": [],
                          "free_port": self.free_port(listening).payload()});
        }
        let doors = self.doors();
        let told = |one: &Container| {
            let proxy = Self::proxy_for(one, &doors).map(|door| json!({"name": door.name, "port": door.backend().1}));
            let mut one = one.clone();
            one.insert("proxy".into(), proxy.unwrap_or(Value::Null));
            Value::Object(one)
        };
        let projects: Vec<Value> = self.projects().iter().map(|entry| entry.payload(&told)).collect();
        let loose: Vec<Value> = self.loose().into_iter().map(told).collect();
        let proxied: Vec<Value> = self.proxied().iter().map(Proxied::payload).collect();
        json!({"missing": "", "taken": self.echoed("taken", json!("")), "every": self.every().written(),
               "age_seconds": self.age().map(|age| age as i64), "stale": self.stale(), "host": self.echoed("host", json!({})),
               "apps": self.echoed("apps", json!("")), "projects": projects, "loose": loose, "proxied": proxied,
               "free_port": self.free_port(listening).payload()})
    }

    /// The snapshot in words, for an agent, in `tongue`; `listening` decides, with the proxy and Docker, the free port.
    pub fn markdown(&self, tongue: &Tongue, listening: &Listening) -> String {
        ContainersText::new(self, tongue, listening).markdown()
    }
}

/// A path as Python's `PurePosixPath` reads it: the watcher finds the folder beside the map's by its parent, the map a container's
/// project by its name.
pub(crate) struct PosixPath;

impl PosixPath {
    /// Its root, `/`, `//` or none, and its parts, without the empty ones and `.`.
    fn parts(text: &str) -> (&str, Vec<&str>) {
        let root = if !text.starts_with('/') {
            ""
        } else if text.starts_with("//") && !text.starts_with("///") {
            "//"
        } else {
            "/"
        };
        let parts = text.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
        (root, parts)
    }

    /// The last part: `lan-map` of `/volume1/docker/lan-map/`; "" when there is none.
    pub(crate) fn name(text: &str) -> String {
        // absent-ok: a path with no part has no name, as Python's `Path("/").name` is "".
        Self::parts(text).1.last().map(|name| name.to_string()).unwrap_or_default()
    }

    /// All but the last part: `/volume1/docker` of `/volume1/docker/lan-map`; a path with no part is its own parent, and none at all is `.`.
    pub(crate) fn parent(text: &str) -> String {
        let (root, mut parts) = Self::parts(text);
        parts.pop();
        let parent = format!("{root}{}", parts.join("/"));
        if parent.is_empty() { ".".to_string() } else { parent }
    }
}

#[cfg(test)]
#[path = "containers_tests.rs"]
mod tests;
