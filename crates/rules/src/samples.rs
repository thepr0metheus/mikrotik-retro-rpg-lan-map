//! Snapshots for tests: exactly the rows a test speaks of, everything else empty. The same samples as `tests/samples.py`.

use crate::snapshot::Snapshot;
use serde_json::{Map, Value, json};

/// The samples, by name.
pub(crate) struct Samples;

impl Samples {
    /// When every sample was taken.
    pub(crate) const TAKEN: &'static str = "2026-09-20T05:32:28+00:00";

    /// A snapshot with every table the map asks for, empty but for these.
    pub(crate) fn snapshot(tables: Value) -> Snapshot {
        let mut full: Map<String, Value> = Snapshot::PATHS.iter().map(|path| (path.to_string(), json!([]))).collect();
        for (path, rows) in tables.as_object().unwrap() {
            full.insert(path.clone(), rows.clone());
        }
        Snapshot::new(Self::TAKEN, full, Map::new())
    }

    /// The same snapshot without one table, and the reason it is missing.
    pub(crate) fn without(snapshot: &Snapshot, path: &str, why: Value) -> Snapshot {
        let mut tables = snapshot.tables().clone();
        tables.shift_remove(path);
        let mut missing = Map::new();
        missing.insert(path.to_string(), why);
        Snapshot::new(snapshot.taken(), tables, missing)
    }

    /// A row of ip/address.
    pub(crate) fn address(ip: &str, interface: &str, network: &str, dynamic: &str) -> Value {
        json!({"address": ip, "interface": interface, "actual-interface": interface, "network": network, "dynamic": dynamic,
               "disabled": "false"})
    }

    /// A lease, bound unless said otherwise.
    pub(crate) fn lease(ip: &str, server: &str, mac: &str, name: &str) -> Value {
        json!({"address": ip, "server": server, "mac-address": mac, "host-name": name, "status": "bound"})
    }

    /// A lease with fields of its own over the plain one.
    pub(crate) fn lease_with(ip: &str, server: &str, mac: &str, name: &str, more: Value) -> Value {
        let mut row = Self::lease(ip, server, mac, name);
        for (field, value) in more.as_object().unwrap() {
            row[field] = value.clone();
        }
        row
    }

    /// A rule of the firewall: `fields` with `_` in their names written as the router writes them, with `-`.
    pub(crate) fn rule(action: &str, chain: &str, packets: &str, fields: Value) -> Value {
        let mut row = json!({"chain": chain, "action": action, "packets": packets, "bytes": "100", "comment": ""});
        for (field, value) in fields.as_object().unwrap() {
            row[field.replace('_', "-")] = value.clone();
        }
        row
    }

    /// Home, the main bridge.
    pub(crate) fn home() -> Value {
        Self::address("192.168.88.1/24", "bridge_main", "192.168.88.0", "false")
    }

    /// The lab, a VLAN.
    pub(crate) fn lab() -> Value {
        Self::address("192.168.20.1/24", "vlan20_lab", "192.168.20.0", "false")
    }

    /// The DHCP servers of Home and the lab.
    pub(crate) fn servers() -> Value {
        json!([{"name": "home", "interface": "bridge_main"}, {"name": "lab", "interface": "vlan20_lab"}])
    }

    /// Home in the LAN list, the WAN port in the WAN list.
    pub(crate) fn members() -> Value {
        json!([{"list": "LAN", "interface": "bridge_main"}, {"list": "WAN", "interface": "ether5"}])
    }

    /// The snapshot that came from a real network: `fixtures/snapshot.json`.
    pub(crate) fn fixture() -> Snapshot {
        let payload: Value = serde_json::from_str(include_str!("../../../fixtures/snapshot.json")).unwrap();
        Snapshot::from_payload(&payload).unwrap()
    }
}
