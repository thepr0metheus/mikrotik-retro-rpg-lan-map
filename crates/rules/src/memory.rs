//! The names the router once resolved, remembered past his cache.
//!
//! The router answers a name and keeps the answer for minutes — a CDN's for one, a quiet service's for an hour. The map looks into his cache
//! when it takes a snapshot, and whatever expired in between it never sees: the name is gone, the connection stays, and the address walks
//! the map as a bare number. So the map writes down what it saw: every address the router resolved, the name, and when that was last seen.
//!
//! Nothing is asked of anybody. These are the router's own answers, kept longer than he keeps them himself.
//!
//! A remembered name is a guess, not a fact, and the map says so. Addresses are re-let, and one behind a CDN answers to a thousand sites.
//! So a fresher reading wins over an older one, and a name nobody has seen for two weeks is forgotten. Where the memory lies on disk is
//! `files::memory_file`; here it is a value.

use crate::iso::Iso;
use crate::letters::Letters;
use crate::names::Record;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The names the router resolved, each with when it was last seen. Replaced whole, never changed in place.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Memory {
    /// address → (name, when it was last seen: ISO, UTC, to the second)
    names: BTreeMap<String, (String, String)>,
}

impl Memory {
    /// How long a name is kept after it was last seen, in days.
    pub const DAYS: u32 = 14;
    /// The router's DNS cache: where every name comes from.
    pub const CACHE: &'static str = "ip/dns/cache";
    /// Record types that answer with an address, the same two as a static record's. A CNAME answers with another name.
    pub const ADDRESSES: [&'static str; 2] = Record::ADDRESSES;

    /// address → name, from one reading of the router's DNS cache: its rows as the router gave them.
    ///
    /// One address answers to many names, so the shortest wins — `push.apple.com` tells a reader more than
    /// `use1-pp-st-vs-sc.push.apple.com`, and the choice must not wander between two readings of the same table.
    pub fn resolved<'a>(rows: impl IntoIterator<Item = &'a Value>) -> BTreeMap<String, String> {
        let mut names: BTreeMap<String, String> = BTreeMap::new();
        for row in rows {
            let (Some(address), Some(name)) = (Self::text(row, "data"), Self::text(row, "name")) else {
                continue;
            };
            // absent-ok: a row without a type is an A record, as a static one is.
            let kind = row.get("type").map_or(Some(Record::PLAIN), Value::as_str);
            if !kind.is_some_and(|kind| Self::ADDRESSES.contains(&kind)) {
                continue;
            }
            if names.get(address).is_none_or(|have| (Letters::len(name), name) < (Letters::len(have), have.as_str())) {
                names.insert(address.to_string(), name.to_string());
            }
        }
        names
    }

    /// A field of a row that says something: `None` when it is not there, or empty.
    fn text<'a>(row: &'a Value, field: &str) -> Option<&'a str> {
        row.get(field).and_then(Value::as_str).filter(|text| !text.is_empty())
    }

    /// This memory with one more reading of the cache in it, the one taken at `seen` (ISO, as the memory keeps its times).
    ///
    /// A fresher reading replaces an older one for the same address. An older one — a stored snapshot read again at start — changes nothing
    /// that is already fresher, so reading the same past twice is harmless.
    pub fn learned<'a>(&self, rows: impl IntoIterator<Item = &'a Value>, seen: &str) -> Self {
        let mut names = self.names.clone();
        for (address, name) in Self::resolved(rows) {
            if names.get(&address).is_none_or(|(_, when)| when.as_str() <= seen) {
                names.insert(address, (name, seen.to_string()));
            }
        }
        Self { names }
    }

    /// Without the names nobody has seen for `DAYS` before `now`, seconds since the epoch: whoever stood at the address may be gone.
    pub fn forgotten(&self, now: f64) -> Self {
        let edge = Iso::utc(now - f64::from(Self::DAYS) * 86_400.0);
        let mut names = self.names.clone();
        names.retain(|_, (_, seen)| seen.as_str() >= edge.as_str());
        Self { names }
    }

    /// The name the router last gave this address; `None` when he never gave one. An empty name is no name, as it never was.
    pub fn name(&self, address: &str) -> Option<&str> {
        self.names.get(address).map(|(name, _)| name.as_str()).filter(|name| !name.is_empty())
    }

    /// address → (name, when it was last seen), by address.
    pub fn names(&self) -> &BTreeMap<String, (String, String)> {
        &self.names
    }

    /// The memory as its file holds it: `{"names": {address: [name, when it was last seen]}}`, by address.
    pub fn payload(&self) -> Value {
        let names: Map<String, Value> =
            self.names.iter().map(|(address, (name, seen))| (address.clone(), json!([name, seen]))).collect();
        json!({"names": names})
    }

    /// A memory read back from its file. Anything but that table is no memory, and is never taken for an empty one: the words say what is
    /// wrong, and whoever reads decides what to do with a memory lost.
    pub fn from_payload(payload: &Value) -> Result<Self, String> {
        let table = payload.get("names").and_then(Value::as_object).ok_or("no table «names» in it")?;
        let mut names = BTreeMap::new();
        for (address, kept) in table {
            let kept = Self::kept(kept).ok_or_else(|| format!("«{address}» holds no [name, when it was seen]"))?;
            names.insert(address.clone(), kept);
        }
        Ok(Self { names })
    }

    /// `[name, when]`: the first two texts of a list, what may stand after them left behind, as it always was.
    fn kept(value: &Value) -> Option<(String, String)> {
        let mut texts = value.as_array()?.iter().map(Value::as_str);
        Some((texts.next()??.to_string(), texts.next()??.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MORNING: &str = "2026-09-24T08:00:00+00:00";
    const NOON: &str = "2026-09-24T12:00:00+00:00";

    fn cached(name: &str, data: &str, kind: &str) -> Value {
        json!({"name": name, "data": data, "type": kind, "ttl": "00:04:33"})
    }

    fn a(name: &str, data: &str) -> Value {
        cached(name, data, "A")
    }

    fn kept(name: &str, seen: &str) -> (String, String) {
        (name.to_string(), seen.to_string())
    }

    // --- reading, from tests/test_memory.py ------------------------------------------------------

    #[test]
    fn one_reading_gives_each_address_its_shortest_name() {
        let rows = [
            a("use1-pp-st-vs-sc.push.apple.com", "17.57.144.10"),
            a("push.apple.com", "17.57.144.10"),
            cached("www.youtube.com", "youtube-ui.l.google.com", "CNAME"),
        ];
        assert_eq!(Memory::resolved(&rows), BTreeMap::from([("17.57.144.10".to_string(), "push.apple.com".to_string())]));
    }

    // --- learning --------------------------------------------------------------------------------

    #[test]
    fn what_the_cache_let_go_of_is_still_remembered() {
        let memory = Memory::default().learned(&[a("connectivity-check.ubuntu.com", "185.125.190.99")], MORNING);
        let memory = memory.learned(std::iter::empty(), NOON);
        assert_eq!(memory.name("185.125.190.99"), Some("connectivity-check.ubuntu.com"));
    }

    /// The address was re-let in between: what stands there now is the newer name.
    #[test]
    fn a_fresher_reading_wins() {
        let memory = Memory::default()
            .learned(&[a("old.example.com", "203.0.113.5")], MORNING)
            .learned(&[a("new.example.com", "203.0.113.5")], NOON);
        assert_eq!(memory.names()["203.0.113.5"], kept("new.example.com", NOON));
    }

    /// At start the stored snapshots are read again; they must not undo a newer name.
    #[test]
    fn an_older_reading_read_again_changes_nothing_fresher() {
        let memory = Memory::default()
            .learned(&[a("new.example.com", "203.0.113.5")], NOON)
            .learned(&[a("old.example.com", "203.0.113.5")], MORNING);
        assert_eq!(memory.names()["203.0.113.5"], kept("new.example.com", NOON));
    }

    #[test]
    fn a_name_nobody_saw_for_two_weeks_is_forgotten() {
        let memory =
            Memory::default().learned(&[a("gone.example.com", "203.0.113.5"), a("here.example.com", "203.0.113.6")], MORNING);
        let memory = memory.learned(&[a("here.example.com", "203.0.113.6")], "2026-10-07T12:00:00+00:00");
        let now = Iso::read("2026-10-08T09:00:00Z").unwrap();
        assert_eq!(Iso::utc(now - 14.0 * 86_400.0), "2026-09-24T09:00:00+00:00");
        let later = memory.forgotten(now);
        assert_eq!(later.name("203.0.113.5"), None);
        assert_eq!(later.name("203.0.113.6"), Some("here.example.com"));
    }

    /// The edge itself is still inside the two weeks: a name goes only once it is older than that.
    #[test]
    fn a_name_seen_two_weeks_ago_to_the_second_is_still_remembered() {
        let now = Iso::read("2026-10-08T09:00:00Z").unwrap();
        let memory = Memory::default().learned(&[a("edge.example.com", "203.0.113.7")], "2026-09-24T09:00:00+00:00");
        assert_eq!(memory.forgotten(now).name("203.0.113.7"), Some("edge.example.com"));
        assert_eq!(memory.forgotten(now + 1.0).name("203.0.113.7"), None);
    }

    /// An address, a name, a moment: the router's answer, not anybody's history.
    #[test]
    fn nothing_about_who_asked_is_kept() {
        let memory = Memory::default().learned(&[a("push.apple.com", "17.57.144.10")], MORNING);
        assert_eq!(memory.names(), &BTreeMap::from([("17.57.144.10".to_string(), kept("push.apple.com", MORNING))]));
    }

    /// From tests/test_remembering.py: the server reads its stored snapshots oldest first, and this is what the memory makes of them.
    #[test]
    fn stored_snapshots_seed_the_memory_and_the_newest_wins() {
        let far = "203.0.113.5";
        let memory = Memory::default()
            .learned(&[a("old.example.com", far)], "2026-09-20T04:00:00+00:00")
            .learned(&[a("new.example.com", far)], "2026-09-20T05:00:00+00:00");
        assert_eq!(memory.name(far), Some("new.example.com"));
    }

    // --- its file's table ------------------------------------------------------------------------

    #[test]
    fn what_is_no_table_of_names_and_times_is_no_memory() {
        let memory = Memory::default().learned(&[a("push.apple.com", "17.57.144.10")], MORNING);
        assert_eq!(Memory::from_payload(&memory.payload()), Ok(memory));
        for broken in [
            json!([]),
            json!({}),
            json!({"names": []}),
            json!({"names": {"17.57.144.10": "push.apple.com"}}),
            json!({"names": {"17.57.144.10": ["push.apple.com"]}}),
            json!({"names": {"17.57.144.10": [1, MORNING]}}),
        ] {
            assert!(Memory::from_payload(&broken).is_err(), "{broken}");
        }
    }
}
