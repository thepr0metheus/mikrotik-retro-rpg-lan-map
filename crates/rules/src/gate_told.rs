//! The NAS's gate told against the router's roads: for every name the proxy serves, which of the networks that reach the NAS DSM turns
//! away, and which get past a road the router keeps shut.

use super::{Door, Profile};
use crate::containers::Containers;
use crate::model::{Network, Segment};
use crate::roads::{Opening, Roads};
use crate::said::{Part, Said};
use crate::spans::Space;
use crate::tongue::Tongue;
use crate::value_text::ValueText;
use crate::values::Truth;
use serde_json::{Map, Value, json};

/// What one name's gate does to each network that reaches the NAS.
#[derive(Default)]
struct Verdicts {
    refuses: Vec<Value>,
    past: Vec<Value>,
    unclear: Vec<String>,
}

/// The NAS's gate told against the router's roads, for the map and for the text.
#[derive(Debug, Clone)]
pub struct Gate<'a> {
    doors: Vec<Door>,
    /// The firewall's part, as the watcher wrote it.
    firewall: Value,
    /// Why there is nothing to tell: a code, as the snapshot wrote it. "" when the watcher read DSM's files.
    missing: Value,
    taken: Value,
    stale: bool,
    segments: &'a [Segment],
    roads: &'a Roads,
    /// The NAS's address: where the proxy listens. "" when the map could not tell its own.
    here: String,
}

impl<'a> Gate<'a> {
    /// The port DSM's proxy listens on when a door names none.
    pub const HTTPS: u32 = 443;

    /// From the watcher's snapshot, whatever state it is in, over the castles of `network` and the `roads` between them; `here` is the
    /// NAS's own address.
    pub fn of(containers: &Containers, network: &'a Network, roads: &'a Roads, here: &str) -> Self {
        let payload = containers.payload();
        let reading = payload.and_then(|payload| payload.get("gate")).and_then(Value::as_object);
        let missing = match (payload, reading) {
            (None, _) => json!("gate.no-snapshot"),
            (Some(_), None) => json!("gate.not-read"),
            (Some(_), Some(gate)) => {
                gate.get("missing").filter(|missing| Truth::of(missing)).cloned().unwrap_or_else(|| json!(""))
            }
        };
        let firewall = reading.and_then(|gate| gate.get("firewall")).filter(|firewall| Truth::of(firewall));
        Self {
            doors: Door::all(reading.and_then(|gate| gate.get("doors"))),
            firewall: firewall.cloned().unwrap_or_else(|| json!({})),
            missing,
            taken: payload.and_then(|payload| payload.get("taken")).cloned().unwrap_or_else(|| json!("")),
            stale: containers.stale(),
            segments: &network.segments,
            roads,
            here: here.to_string(),
        }
    }

    /// The gate as the page reads it, its firewall said in `tongue`.
    pub fn payload(&self, tongue: &Tongue) -> Value {
        let doors: Vec<Value> = self.doors.iter().map(|door| self.door(door)).collect();
        json!({"missing": self.missing, "taken": self.taken, "stale": self.stale, "here": self.here,
               "home": self.home().map_or("", |home| home.key.as_str()), "firewall": self.firewall,
               "wall": tongue.tell(&self.wall()), "doors": doors})
    }

    /// DSM's firewall in one sentence: off; on, with rules the map does not read; not known.
    pub fn wall(&self) -> Said {
        let firewall = self.firewall.as_object();
        let field = |key: &str| firewall.and_then(|firewall| firewall.get(key));
        match field("missing") {
            None | Some(Value::Null) => return Said::of("gate.firewall-unreadable"),
            Some(missing) if Truth::of(missing) => return Said::of(&ValueText::of(missing)),
            Some(_) => {}
        }
        if !field("on").is_some_and(Truth::of) {
            return Said::of("gate.firewall.off");
        }
        let profile = field("profile").filter(|profile| Truth::of(profile)).map_or_else(|| Part::from("?"), Part::of_value);
        let rules = field("rules").filter(|rules| !rules.is_null()).map_or_else(|| Part::from("?"), Part::of_value);
        Said::of("gate.firewall.on").with("profile", profile).with("rules", rules)
    }

    /// The NAS's own network: neighbours there reach it without the router.
    pub fn home(&self) -> Option<&'a Segment> {
        self.segments.iter().find(|segment| segment.holds(&self.here))
    }

    /// One name: who of those reaching the NAS DSM turns away, and who gets past the router.
    pub fn door(&self, door: &Door) -> Value {
        let (host, port) = door.backend();
        let local = door.local(&self.here);
        let beyond = if local { None } else { self.segments.iter().find(|segment| segment.holds(&host)) };
        let profile = match &door.profile {
            Profile::Everyone => Value::Null,
            Profile::Lines(lines) => Value::Array(lines.clone()),
            Profile::Unread(written) => written.clone(),
        };
        let mut told = Map::new();
        for (key, value) in [
            ("name", json!(door.name)),
            ("ports", Value::Array(door.ports.clone())),
            ("to", json!(format!("{host}:{port}"))),
            ("local", json!(local)),
            ("beyond", json!(beyond.map_or("", |segment| segment.key.as_str()))),
            ("profile", profile),
        ] {
            told.insert(key.to_string(), value);
        }
        let verdicts =
            if self.here.is_empty() { Verdicts::default() } else { self.verdicts(door, &host, port, beyond.is_some() && !local) };
        told.insert("refuses".into(), Value::Array(verdicts.refuses));
        told.insert("past".into(), Value::Array(verdicts.past));
        told.insert("unclear".into(), json!(verdicts.unclear));
        Value::Object(told)
    }

    /// What the door does to each castle: `away` is whether it leads on to another network of ours than the NAS's.
    fn verdicts(&self, door: &Door, host: &str, port: u16, away: bool) -> Verdicts {
        let ports: Vec<u32> =
            if door.ports.is_empty() { vec![Self::HTTPS] } else { door.ports.iter().filter_map(Self::number).collect() };
        let onward = away && self.reach(self.home(), &[u32::from(port)], host, &self.here).is_some_and(|space| !space.is_empty());
        let mut verdicts = Verdicts::default();
        for segment in self.segments {
            let whole = Space::addresses(&segment.network).ok();
            let arrive = self.reach(Some(segment), &ports, &self.here, "");
            let (Some(whole), Some(admitted), Some(arrive)) =
                (whole, arrive.as_ref().and_then(|arrive| door.admitted(arrive)), &arrive)
            else {
                verdicts.unclear.push(segment.key.clone());
                continue;
            };
            let refused = arrive - &admitted;
            if !refused.is_empty() {
                verdicts.refuses.push(Self::part(segment, &refused, &whole));
            }
            if onward {
                match self.reach(Some(segment), &[u32::from(port)], host, "") {
                    None => verdicts.unclear.push(segment.key.clone()),
                    Some(direct) => {
                        let past = &admitted - &direct;
                        if !past.is_empty() {
                            verdicts.past.push(Self::part(segment, &past, &whole));
                        }
                    }
                }
            }
        }
        verdicts
    }

    /// A port of a door as a number, as Python compared it: 443.0 is 443, a text is none.
    fn number(port: &Value) -> Option<u32> {
        port.as_f64().filter(|port| port.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(port)).map(|port| port as u32)
    }

    fn part(segment: &Segment, space: &Space, whole: &Space) -> Value {
        json!({"segment": segment.key, "whole": space == whole, "space": space.address_text()})
    }

    /// Which addresses of `segment` the router lets start a TCP connection to `target` on any of `ports` — or only `source`, when one is
    /// named. `None` when a rule on the way is unread.
    ///
    /// Neighbours in one network talk past the router, and it is not asked.
    pub fn reach(&self, segment: Option<&Segment>, ports: &[u32], target: &str, source: &str) -> Option<Space> {
        let Some(segment) = segment else {
            return Some(Space::default());
        };
        let whole = Space::addresses(if source.is_empty() { &segment.network } else { source }).ok()?;
        if segment.holds(target) {
            return Some(whole);
        }
        let other = self.segments.iter().find(|one| one.holds(target));
        let Some(road) = other.and_then(|other| self.roads.between(&segment.key, &other.key)) else {
            return Some(Space::default());
        };
        if !road.puzzles.is_empty() {
            return None;
        }
        let aim = Space::addresses(target).ok()?;
        let mut found = Space::default();
        for opening in &road.openings {
            if !["tcp", Opening::ANY_PROTOCOL].contains(&opening.protocol.as_str()) || !opening.target_spans.overlaps(&aim) {
                continue;
            }
            let open = Self::ports(&opening.ports)?;
            if ports.iter().any(|port| open.contains(*port)) {
                found = &found | &opening.source_spans;
            }
        }
        Some(&found & &whole)
    }

    /// An opening's ports, as the road says them: every port, none, or a list.
    pub fn ports(text: &str) -> Option<Space> {
        match text {
            Space::ANY_PORT => Some(Space::whole(Space::PORT_HIGH)),
            Space::NO_PORTS => Some(Space::default()),
            _ => Space::ports(text).ok(),
        }
    }
}
