//! The NAS's own gate: what DSM lets through once the router has let it.
//!
//! A road on the map is the router's answer, and for most names it is the whole answer. But every APP.lan.example is served by DSM's
//! reverse proxy on the NAS, and DSM may ask again:
//!
//! - an access profile on a name lets in only the networks it lists. The router lets the guests reach the NAS, and DSM still answers them
//!   403 for that name;
//! - a name the proxy leads on to another machine is a way past the router. Whoever may reach the NAS reaches that machine too, so long as
//!   the NAS itself may — even from a network the router keeps away from it.
//!
//! DSM's own firewall would be a third check. It is read as well: whether it is on, and how many rules it holds. The map does not read
//! those rules one by one, and when there are any it says so rather than pass the gate off as what the proxy alone makes it.
//!
//! Two halves, as with the containers, and one file between them, data/containers.json: the watcher reads DSM's files through read-only
//! mounts (`files::gate_files`, with `GateReading` here saying what their text means), and `Gate`, on the map's side, tells them against
//! the router's roads. A door, as the map reads it back, is `Door`.

#[path = "gate_reading.rs"]
mod reading;
#[path = "gate_told.rs"]
mod told;

pub use reading::GateReading;
pub use told::Gate;

use crate::letters::Letters;
use crate::pattern::Pattern;
use crate::spans::{Integer, Space};
use crate::value_text::ValueText;
use regex::Regex;
use serde_json::{Map, Value};
use std::sync::LazyLock;

/// `listen 443 ssl;` — the `[::]:443` twin is the same port, for IPv6, and is not counted twice.
static LISTEN: LazyLock<Regex> = LazyLock::new(|| Pattern::of(r"^listen\s+(\d+)\b"));
static NAME: LazyLock<Regex> = LazyLock::new(|| Pattern::of(r"^server_name\s+([^;]+);"));
static PASS: LazyLock<Regex> = LazyLock::new(|| Pattern::of(r"^proxy_pass\s+([^;\s]+)\s*;"));
/// `include conf.d/.acl.<id>.conf*;` — the star lets nginx start when the file is gone.
static PROFILE: LazyLock<Regex> = LazyLock::new(|| Pattern::of(r"^include\s+(conf\.d/\.acl\.[^;*\s]+)\*?\s*;"));
static RULE: LazyLock<Regex> = LazyLock::new(|| Pattern::of(r"^(allow|deny)\s+([^;\s]+)\s*;"));

/// One `server { … }` of the reverse proxy: its names, the ports it listens on, where it passes to, and its access profile's include.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Block {
    /// The names it serves.
    pub names: Vec<String>,
    /// The ports it listens on, each once, in the order written.
    pub ports: Vec<i64>,
    /// The first `proxy_pass`: where everything goes. "" when the block passes nowhere.
    pub to: String,
    /// The access profile's file, relative to nginx's folder. "" when the name has none.
    pub profile: String,
}

/// The server blocks of DSM's reverse proxy, read the way nginx reads the file DSM writes.
///
/// DSM writes one block per rule: the ports it listens on, the name, the access profile as an include, and one location that passes
/// everything on. Lines inside a location other than proxy_pass are not ours to read: the error page's own `allow all` lets the error page
/// be shown, not the name be reached.
pub struct ProxyRules;

impl ProxyRules {
    /// Where nginx finds the reverse proxy: a link into sites-available, written by DSM.
    pub const FILE: &'static str = "sites-enabled/server.ReverseProxy.conf";

    /// Every `server { … }` with a place to pass to.
    pub fn blocks(text: &str) -> Vec<Block> {
        let (mut found, mut open, mut depth) = (Vec::new(), None, 0_i64);
        for raw in Letters::splitlines(text) {
            let line = Letters::strip(raw);
            if depth == 0 && line.starts_with("server") && line.ends_with('{') {
                open = Some(Block::default());
            } else if let Some(block) = open.as_mut() {
                Self::read(block, line);
            }
            depth += line.matches('{').count() as i64 - line.matches('}').count() as i64;
            if depth == 0
                && let Some(block) = open.take()
                && !block.to.is_empty()
            {
                found.push(block);
            }
        }
        found
    }

    /// One line inside a block.
    fn read(block: &mut Block, line: &str) {
        let group = |pattern: &Regex| pattern.captures(line).and_then(|found| found.get(1)).map(|part| part.as_str());
        if let Some(port) = group(&LISTEN) {
            // Digits of any script are a number, as Python's `int` reads them.
            if let Some(port) = Integer::read(port).filter(|port| !block.ports.contains(port)) {
                block.ports.push(port);
            }
        } else if let Some(names) = group(&NAME) {
            block.names.extend(Letters::words(names).into_iter().map(str::to_string));
        } else if let Some(target) = group(&PASS) {
            if block.to.is_empty() {
                block.to = target.to_string();
            }
        } else if let Some(profile) = group(&PROFILE) {
            block.profile = profile.to_string();
        }
    }

    /// An access profile's lines in their order: `[["allow", "192.168.88.0/24"], ["deny", "all"]]`.
    pub fn rules(text: &str) -> Vec<[String; 2]> {
        Letters::splitlines(text)
            .into_iter()
            .filter_map(|line| {
                let rule = RULE.captures(Letters::strip(line))?;
                Some([rule.get(1)?.as_str().to_string(), rule.get(2)?.as_str().to_string()])
            })
            .collect()
    }
}

/// Who a name lets in, as the watcher wrote it.
#[derive(Debug, Clone, PartialEq)]
pub enum Profile {
    /// No profile: everyone the router lets through.
    Everyone,
    /// The profile's lines, each `[action, source]`, in their order, as written.
    Lines(Vec<Value>),
    /// Not known: "unread" — a profile named whose file would not open — or anything else that is neither of the two above. Never
    /// taken for everyone.
    Unread(Value),
}

/// One name the proxy serves, as the map tells it.
#[derive(Debug, Clone, PartialEq)]
pub struct Door {
    /// The name.
    pub name: String,
    /// The ports the proxy listens on for it, as written.
    pub ports: Vec<Value>,
    /// Where it passes to: `http://127.0.0.1:18090`.
    pub to: String,
    /// Who it lets in.
    pub profile: Profile,
}

impl Door {
    /// Names that mean "this very machine" in a proxy target.
    pub const LOCAL: [&'static str; 3] = ["localhost", "127.0.0.1", "::1"];

    /// A door as the watcher wrote it. A field of an unexpected kind reads as Python's `str()` wrote it, a list of ports that is no list as
    /// none.
    pub fn of(written: &Map<String, Value>) -> Self {
        let text = |key: &str| written.get(key).map_or_else(String::new, ValueText::of);
        let ports = written.get("ports").and_then(Value::as_array).cloned();
        let profile = match written.get("profile") {
            None | Some(Value::Null) => Profile::Everyone,
            Some(Value::Array(lines)) => Profile::Lines(lines.clone()),
            Some(other) => Profile::Unread(other.clone()),
        };
        // absent-ok: `ports` that are no list hold no port, as Python's `written.get("ports") or ()` read nothing.
        Self { name: text("name"), ports: ports.unwrap_or_default(), to: text("to"), profile }
    }

    /// The doors of a gate's reading, `gate["doors"]`: an item that is no table is no door, and is passed over.
    pub fn all(doors: Option<&Value>) -> Vec<Self> {
        doors
            .and_then(Value::as_array)
            .map_or_else(Vec::new, |doors| doors.iter().filter_map(Value::as_object).map(Self::of).collect())
    }

    /// Where the name leads: its host, and the port, by the scheme when none is written — as Python's `urlsplit` reads the target. A host
    /// in brackets is taken as they hold it: Python refused such a target when the brackets did not hold an address.
    pub fn backend(&self) -> (String, u16) {
        let url: String = self
            .to
            .trim_start_matches(|letter: char| letter <= ' ')
            .chars()
            .filter(|letter| !"\t\r\n".contains(*letter))
            .collect();
        let (scheme, rest) = Self::scheme(&url);
        let netloc = rest.strip_prefix("//").map_or("", |rest| rest.split(['/', '?', '#']).next().unwrap_or(rest));
        let hostinfo = netloc.rsplit_once('@').map_or(netloc, |(_, hostinfo)| hostinfo);
        let (host, port) = match hostinfo.split_once('[') {
            Some((_, bracketed)) => {
                let (host, after) = bracketed.split_once(']').unwrap_or((bracketed, ""));
                (host, after.split_once(':').map_or("", |(_, port)| port))
            }
            None => hostinfo.split_once(':').unwrap_or((hostinfo, "")),
        };
        // The zone of a scoped IPv6 address keeps its case.
        let host = match host.split_once('%') {
            Some((address, zone)) => format!("{}%{zone}", address.to_lowercase()),
            None => host.to_lowercase(),
        };
        // A port that is no number, out of range or zero is none, and the scheme's own stands.
        let port = Some(port).filter(|port| !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()));
        let port = port.and_then(|port| port.parse::<u16>().ok()).filter(|port| *port > 0);
        (host, port.unwrap_or(if scheme == "https" { 443 } else { 80 }))
    }

    /// The scheme of a target, small, and what follows it: none unless letters, digits and `+-.` stand before the first colon.
    fn scheme(url: &str) -> (String, &str) {
        match url.split_once(':') {
            Some((scheme, rest))
                if scheme.starts_with(|letter: char| letter.is_ascii_alphabetic())
                    && scheme.chars().all(|letter| letter.is_ascii_alphanumeric() || "+-.".contains(letter)) =>
            {
                (scheme.to_ascii_lowercase(), rest)
            }
            _ => (String::new(), url),
        }
    }

    /// Whether the name stays on the NAS, whose address is `here`: a target on the NAS is no way past anything.
    pub fn local(&self, here: &str) -> bool {
        let (host, _) = self.backend();
        Self::LOCAL.contains(&host.as_str()) || (!here.is_empty() && host == here)
    }

    /// The part of `space` the profile lets in, nginx's way: the first line that matches an address decides, and an address no line matches
    /// is let in.
    ///
    /// An IPv6 line or a `unix:` one cannot match an IPv4 address, and is passed over. A line that is neither, or is no `[action, source]`
    /// at all, makes the answer `None` — unread — rather than a guess.
    pub fn admitted(&self, space: &Space) -> Option<Space> {
        let lines = match &self.profile {
            Profile::Everyone => return Some(space.clone()),
            Profile::Unread(_) => return None,
            Profile::Lines(lines) => lines,
        };
        let (mut left, mut allowed) = (space.clone(), Space::default());
        for line in lines {
            let [action, Value::String(source)] = line.as_array()?.as_slice() else {
                return None;
            };
            if source.contains(':') {
                continue;
            }
            let reached = if source == "all" { Space::whole(Space::ADDRESS_HIGH) } else { Space::addresses(source).ok()? };
            let hit = &left & &reached;
            if action == "allow" {
                allowed = &allowed | &hit;
            }
            left = &left - &hit;
        }
        Some(&allowed | &left)
    }
}

#[cfg(test)]
#[path = "gate_tests.rs"]
mod tests;
