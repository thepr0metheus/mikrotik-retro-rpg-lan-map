//! The watcher's round: what Docker answered, put together into the snapshot data/containers.json holds.
//!
//! Docker is asked over its socket by the server's watcher (`outside::docker`), and the folders beside the map's are listed by `files`.
//! Here is what is kept of the answers, and how it lies in the file. Nothing secret leaves Docker: only the fields `container` names are
//! copied — never the environment, the command line, the mounts, or any label but compose's three and the home's own `arpa.home.lan.name`,
//! the name an app is served by, which ties a container in the host's network to its port behind DSM's proxy.

use super::{Container, PosixPath};
use crate::iso::Iso;
use crate::letters::Letters;
use crate::pattern::Pattern;
use crate::value_text::ValueText;
use crate::values::Truth;
use regex::Regex;
use serde_json::{Map, Value, json};
use std::cmp::Ordering;
use std::fmt;
use std::sync::LazyLock;

/// What a name served by DSM's proxy may look like. Anything else in the label stays inside Docker.
static HOSTNAME: LazyLock<Regex> =
    LazyLock::new(|| Pattern::of(r"^(?:[a-z0-9]([a-z0-9-]*[a-z0-9])?(\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)*)$"));

/// A listed container with its id.
type Listed<'v> = (&'v str, &'v Map<String, Value>);

/// Docker answered what Docker never answers: the round is refused, and the last snapshot stays where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unexpected {
    /// What was asked.
    pub asked: String,
    /// What is wrong with the answer.
    pub why: &'static str,
}

impl fmt::Display for Unexpected {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}: {}", self.asked, self.why)
    }
}

impl std::error::Error for Unexpected {}

/// One round of the watcher: Docker's answers, and what else the snapshot holds.
#[derive(Debug, Clone)]
pub struct Round<'a> {
    /// Docker's `GET /info`.
    pub info: &'a Value,
    /// Docker's `GET /containers/json?all=1`.
    pub listed: &'a Value,
    /// Docker's `GET /containers/{id}/json` of each listed container, in the list's order.
    pub inspected: &'a [Value],
    /// When the round was taken, in seconds: after Docker answered.
    pub taken: f64,
    /// Seconds between rounds: the map judges freshness by it. 0 is no schedule.
    pub every: u64,
    /// The watcher's own hostname — its container's id, by Docker's default — to find the map's own folder. "" when it is not known.
    pub myself: &'a str,
    /// The folders beside the map's that hold a compose file, and the file's name, in their order.
    pub folders: &'a [(String, String)],
    /// DSM's gate read in the same round; `None` when this watcher does not read it.
    pub gate: Option<Value>,
}

impl Round<'_> {
    /// What Docker is asked first: its host.
    pub const INFO: &'static str = "/info";
    /// Then every container, stopped ones too.
    pub const LISTED: &'static str = "/containers/json?all=1";
    /// Compose's label of a container's project.
    pub const PROJECT: &'static str = "com.docker.compose.project";
    /// Compose's label of its service.
    pub const SERVICE: &'static str = "com.docker.compose.service";
    /// Compose's label of its project's folder.
    pub const FOLDER: &'static str = "com.docker.compose.project.working_dir";
    /// The names a compose file goes by, in the order compose looks for them.
    pub const COMPOSE: [&'static str; 4] = ["compose.yaml", "compose.yml", "docker-compose.yml", "docker-compose.yaml"];
    /// Docker's word for "never": a container that was created but not started.
    pub const NEVER: &'static str = "0001-01-01T00:00:00Z";
    /// The one label of the home's own: the name DSM's reverse proxy serves the app by. Every app on the NAS is asked to carry it.
    pub const SERVED: &'static str = "arpa.home.lan.name";

    /// Whether a folder beside the map's is passed over: DSM's own (`#recycle`, `@eaDir`) and hidden ones are no projects.
    pub fn skipped(name: &str) -> bool {
        name.starts_with(['#', '.', '@'])
    }

    /// What docker-window is asked for the folders beside the map's, when it is the watcher's way into Docker: their names only.
    pub const APPS: &'static str = "/apps";

    /// How the folders are put in order, mounted or listed by docker-window alike: by name, small letters and capitals alike.
    pub fn folder_key(name: &str) -> String {
        name.to_lowercase()
    }

    /// The folders beside the map's as docker-window lists them (`GET /apps`), told as a mounted folder is told: those that hold a
    /// compose file, with the file's name, DSM's own and hidden ones passed over, in `folder_key` order. A row that is no table, a name
    /// that is no plain folder name, or a compose file by a name compose does not look for is what the window never answers.
    pub fn folders_of(answer: &Value) -> Result<Vec<(String, String)>, Unexpected> {
        let refused = |why| Unexpected { asked: Self::APPS.to_string(), why };
        let rows = answer.as_array().ok_or_else(|| refused("not a list"))?;
        let mut found = Vec::with_capacity(rows.len());
        for row in rows {
            let row = row.as_object().ok_or_else(|| refused("a folder that is no table"))?;
            let folder = row.get("folder").and_then(Value::as_str).ok_or_else(|| refused("a folder with no name"))?;
            if folder.is_empty() || folder.contains('/') {
                return Err(refused("a folder name that is no plain name"));
            }
            let compose = row.get("compose").and_then(Value::as_str).ok_or_else(|| refused("a folder with no compose file"))?;
            if !Self::COMPOSE.contains(&compose) {
                return Err(refused("a compose file by a name compose does not look for"));
            }
            if !Self::skipped(folder) {
                found.push((folder.to_string(), compose.to_string()));
            }
        }
        found.sort_by_key(|(folder, _)| Self::folder_key(folder));
        Ok(found)
    }

    /// Where each listed container is inspected, in the list's order: `/containers/{id}/json`.
    pub fn inspections(listed: &Value) -> Result<Vec<String>, Unexpected> {
        Ok(Self::listed(listed)?.into_iter().map(|(id, _)| format!("/containers/{id}/json")).collect())
    }

    /// The list of containers, each with its id: a list of tables, each with a text `Id`, or Docker said something else.
    fn listed(listed: &Value) -> Result<Vec<Listed<'_>>, Unexpected> {
        let refused = |why| Unexpected { asked: Self::LISTED.to_string(), why };
        let rows = listed.as_array().ok_or_else(|| refused("not a list"))?;
        rows.iter()
            .map(|row| {
                let row = row.as_object().ok_or_else(|| refused("a container that is no table"))?;
                let id = row.get("Id").and_then(Value::as_str).ok_or_else(|| refused("a container with no Id"))?;
                Ok((id, row))
            })
            .collect()
    }

    /// The snapshot, whole: data/containers.json as the map reads it.
    pub fn snapshot(&self) -> Result<Value, Unexpected> {
        let info = self.info.as_object().ok_or_else(|| Unexpected { asked: Self::INFO.to_string(), why: "not a table" })?;
        let listed = Self::listed(self.listed)?;
        if listed.len() != self.inspected.len() {
            return Err(Unexpected { asked: Self::LISTED.to_string(), why: "a container listed and not inspected" });
        }
        let mut containers = Vec::with_capacity(listed.len());
        for (&(id, one), inspected) in listed.iter().zip(self.inspected) {
            let inspected = inspected
                .as_object()
                .ok_or_else(|| Unexpected { asked: format!("/containers/{id}/json"), why: "not a table" })?;
            containers.push(Self::container(one, inspected));
        }
        containers.sort_by_key(|one| ["project", "service", "name"].map(|key| one.get(key).map(ValueText::of)));
        // One line each: DSM says its OperatingSystem across two ("Synology NAS\n (containerized)").
        let line = |field: &str| {
            Letters::words(&info.get(field).filter(|value| Truth::of(value)).map_or_else(String::new, ValueText::of)).join(" ")
        };
        let folders: Vec<Value> =
            self.folders.iter().map(|(folder, compose)| json!({"folder": folder, "compose": compose})).collect();
        let mut snapshot = json!({
            "taken": Iso::utc(self.taken),
            "every": self.every,
            "host": {"name": line("Name"), "os": line("OperatingSystem"), "docker": line("ServerVersion")},
            "apps": Self::home(&listed, self.myself),
            "folders": folders,
            "containers": containers,
        });
        if let (Some(gate), Some(snapshot)) = (&self.gate, snapshot.as_object_mut()) {
            snapshot.insert("gate".into(), gate.clone());
        }
        Ok(snapshot)
    }

    /// One container: these fields and no others. Everything else stays inside Docker.
    pub fn container(listed: &Map<String, Value>, inspected: &Map<String, Value>) -> Container {
        let labels = Self::table(listed.get("Labels"));
        let state = Self::table(inspected.get("State"));
        let ports = listed.get("Ports").filter(|ports| Truth::of(ports)).and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        let name = listed.get("Names").filter(|names| Truth::of(names)).and_then(Value::as_array).and_then(|names| names.first());
        let name = name.map_or_else(|| "?".to_string(), ValueText::of);
        let fields = [
            ("name", json!(name.trim_start_matches('/'))),
            ("project", Self::field(labels, Self::PROJECT, json!(""))),
            ("service", Self::field(labels, Self::SERVICE, json!(""))),
            ("folder", Self::field(labels, Self::FOLDER, json!(""))),
            ("image", Self::field(Some(listed), "Image", json!(""))),
            ("state", Self::field(Some(listed), "State", json!(""))),
            ("health", Self::field(Self::table(state.and_then(|state| state.get("Health"))), "Status", json!(""))),
            ("started", Self::when(state.and_then(|state| state.get("StartedAt")))),
            ("finished", Self::when(state.and_then(|state| state.get("FinishedAt")))),
            ("exit_code", Self::field(state, "ExitCode", Value::Null)),
            ("restarts", Self::field(Some(inspected), "RestartCount", json!(0))),
            ("network", Self::field(Self::table(listed.get("HostConfig")), "NetworkMode", json!(""))),
            ("ports", json!(Self::ports(ports))),
            ("host_ports", Value::Array(Self::host_ports(ports))),
            ("served", json!(Self::served(labels))),
        ];
        fields.into_iter().map(|(key, value)| (key.to_string(), value)).collect()
    }

    /// A table Docker may leave out, or write as `null`.
    fn table(value: Option<&Value>) -> Option<&Map<String, Value>> {
        value.filter(|value| Truth::of(value)).and_then(Value::as_object)
    }

    /// A field as Docker wrote it, `default` when it is not there.
    fn field(table: Option<&Map<String, Value>>, key: &str, default: Value) -> Value {
        table.and_then(|table| table.get(key)).cloned().unwrap_or(default)
    }

    /// The name the app says DSM's proxy serves it by, from its compose label — only when it reads as a host name. "" when there is no
    /// such label.
    pub fn served(labels: Option<&Map<String, Value>>) -> String {
        let name = Letters::strip(&ValueText::of(&Self::field(labels, Self::SERVED, json!("")))).to_lowercase();
        if Letters::len(&name) <= 253 && HOSTNAME.is_match(&name) { name } else { String::new() }
    }

    /// A moment of Docker's, "" for none and for Docker's year one.
    fn when(text: Option<&Value>) -> Value {
        match text.filter(|text| Truth::of(text)) {
            Some(Value::String(text)) if text.starts_with(Self::NEVER) => json!(""),
            Some(moment) => moment.clone(),
            None => json!(""),
        }
    }

    /// Docker's entries for the ports published on the host. A port exposed inside only has no public side: nobody outside reaches it.
    fn published(ports: &[Value]) -> impl Iterator<Item = &Map<String, Value>> {
        ports.iter().filter_map(Value::as_object).filter(|port| port.get("PublicPort").is_some_and(Truth::of))
    }

    /// The host's side of the published ports, once each: the numbers a new app must not take.
    pub fn host_ports(ports: &[Value]) -> Vec<Value> {
        let mut found: Vec<Value> = Vec::new();
        for public in Self::published(ports).filter_map(|port| port.get("PublicPort")) {
            if !found.contains(public) {
                found.push(public.clone());
            }
        }
        found.sort_by(Self::order);
        found
    }

    /// Numbers by their value, before whatever else Docker might write, which goes by its text.
    fn order(one: &Value, other: &Value) -> Ordering {
        match (one.as_f64(), other.as_f64()) {
            (Some(one), Some(other)) => one.total_cmp(&other),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => ValueText::of(one).cmp(&ValueText::of(other)),
        }
    }

    /// The published ports, once each: Docker lists one port twice, for IPv4 and for IPv6. `8810→3000/tcp`, with the address first when
    /// it is not every address.
    pub fn ports(ports: &[Value]) -> Vec<String> {
        let (mut seen, mut found) = (Vec::new(), Vec::new());
        for port in Self::published(ports) {
            let key = [
                Self::field(Some(port), "PublicPort", Value::Null),
                Self::field(Some(port), "PrivatePort", Value::Null),
                Self::field(Some(port), "Type", json!("tcp")),
            ];
            if seen.contains(&key) {
                continue;
            }
            let ip = Self::field(Some(port), "IP", json!(""));
            let place = if ["", "0.0.0.0", "::"].iter().any(|every| ip == *every) {
                String::new()
            } else {
                format!("{}:", ValueText::of(&ip))
            };
            let [public, private, kind] = &key;
            found.push(format!("{place}{}\u{2192}{}/{}", ValueText::of(public), ValueText::of(private), ValueText::of(kind)));
            seen.push(key);
        }
        found
    }

    /// Where the map's folder and its neighbours live on the host: found through this very container's own compose labels. "" when this
    /// watcher does not run from compose, or does not know its own name.
    fn home(listed: &[Listed<'_>], myself: &str) -> String {
        let myself = if myself.is_empty() { "-" } else { myself };
        let Some((_, mine)) = listed.iter().find(|(id, _)| id.starts_with(myself)) else {
            return String::new();
        };
        let folder = Self::field(Self::table(mine.get("Labels")), Self::FOLDER, json!(""));
        if Truth::of(&folder) { PosixPath::parent(&ValueText::of(&folder)) } else { String::new() }
    }
}
