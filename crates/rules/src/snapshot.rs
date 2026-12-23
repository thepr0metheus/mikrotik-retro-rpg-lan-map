//! The snapshot: what the router said about the network at one moment in time.
//!
//! Tables are kept exactly as the router gave them. Every conclusion — segments, devices, who reaches whom — is drawn afterwards and only
//! from the snapshot. So a wrong picture can always be traced back to what the router actually said.
//!
//! With one exception, named here so that it is never taken for an accident: secrets are not kept. Private and preshared keys, passwords,
//! passphrases draw nothing on the map, and on disk they are a key to the house — the WireGuard peers table alone carries the private key
//! of every VPN client.
//!
//! A table the router does not have is remembered separately, with the reason. "I do not know" and "empty" look different on the map.
//! Where the snapshot lies on disk is `files::Snapshots`; here it is a value.

use serde_json::{Map, Value};
use std::fmt;

/// A snapshot: when it was taken, the router's tables, and the tables it could not give with the reason for each.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    taken: String,
    tables: Map<String, Value>,
    missing: Map<String, Value>,
}

/// Why a snapshot or a row of it cannot be read as one: the words name what is wrong, for the owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadSnapshot(pub String);

impl fmt::Display for BadSnapshot {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

impl std::error::Error for BadSnapshot {}

/// One row of a table, as the router gave it: every value a text.
#[derive(Debug, Clone, Copy)]
pub struct Row<'a> {
    path: &'a str,
    value: &'a Value,
}

impl<'a> Row<'a> {
    /// A field the row may leave out — the router omits what is empty — as text: "" when it is not there.
    pub fn text(&self, field: &str) -> &'a str {
        // absent-ok: the router leaves an empty field out, and the map always read it as empty.
        self.value.get(field).and_then(Value::as_str).unwrap_or("")
    }

    /// A field the row must have: its absence is a table that cannot be read as the map knows it.
    pub fn field(&self, field: &str) -> Result<&'a str, BadSnapshot> {
        self.value
            .get(field)
            .and_then(Value::as_str)
            .ok_or_else(|| BadSnapshot(format!("{}: a row without «{field}»", self.path)))
    }

    /// Whether the row has the field at all.
    pub fn has(&self, field: &str) -> bool {
        self.value.get(field).is_some()
    }

    /// Whether the field says `true`, as the router says yes.
    pub fn flag(&self, field: &str) -> bool {
        self.text(field) == "true"
    }

    /// The row as it lies in the snapshot.
    pub fn value(&self) -> &'a Value {
        self.value
    }
}

impl Snapshot {
    /// Everything the map needs, in reading order.
    pub const PATHS: [&'static str; 25] = [
        "system/resource",
        "ip/address",
        "interface",
        "interface/vlan",
        "interface/bridge/port",
        "interface/bridge/vlan",
        "interface/list",
        "interface/list/member",
        "ip/dhcp-server",
        "ip/dhcp-server/network",
        "ip/dhcp-server/lease",
        "ip/arp",
        "ip/neighbor",
        "ip/dns/static",
        "ip/dns/cache",
        "ip/route",
        "interface/wifi/registration-table",
        "interface/wireguard/peers",
        "ip/firewall/filter",
        "ip/firewall/nat",
        "ip/firewall/address-list",
        "ip/firewall/raw",
        "ip/firewall/mangle",
        "ip/ipsec/policy",
        "ip/firewall/connection",
    ];

    /// Tables the router may not have at all: a different Wi-Fi package, a different menu. Their absence is not a fault, and not
    /// emptiness either: the map says so.
    pub const OPTIONAL: [&'static str; 9] = [
        "interface/wifi/registration-table",
        "interface/wireguard/peers",
        "ip/neighbor",
        "ip/route",
        "ip/dns/cache",
        "ip/firewall/raw",
        "ip/firewall/mangle",
        "ip/ipsec/policy",
        "ip/firewall/connection",
    ];

    /// Parts of a field name that mark a secret. Parts rather than names, because the router spells one thing many ways: `private-key` on
    /// a peer, `vpn-private-key` in /ip cloud, `wpa2-pre-shared-key` on old Wi-Fi, `security.passphrase` on new.
    pub const SECRETS: [&'static str; 11] = [
        "private-key",
        "preshared-key",
        "pre-shared-key",
        "secret",
        "password",
        "passphrase",
        "psk",
        "auth-key",
        "md5-key",
        "static-key",
        "token",
    ];

    /// A snapshot of these tables. However it comes to be — taken from the router, read from disk, built by a test — it holds no secrets
    /// from its first moment, so nothing written from it can.
    pub fn new(taken: &str, tables: Map<String, Value>, missing: Map<String, Value>) -> Self {
        let tables = tables.into_iter().map(|(path, rows)| (path, Self::unsecret(rows))).collect();
        Self { taken: taken.to_string(), tables, missing }
    }

    /// A snapshot as a file holds it: `{"taken", "tables", "missing"}`; the last may be left out.
    pub fn from_payload(payload: &Value) -> Result<Self, BadSnapshot> {
        let taken =
            payload.get("taken").and_then(Value::as_str).ok_or_else(|| BadSnapshot("no «taken» in the snapshot".into()))?;
        let tables =
            payload.get("tables").and_then(Value::as_object).ok_or_else(|| BadSnapshot("no «tables» in the snapshot".into()))?;
        let missing = match payload.get("missing") {
            None => Map::new(),
            Some(Value::Object(missing)) => missing.clone(),
            Some(_) => return Err(BadSnapshot("«missing» in the snapshot is not a table".into())),
        };
        Ok(Self::new(taken, tables.clone(), missing))
    }

    /// The snapshot as it is written to a file.
    pub fn payload(&self) -> Value {
        let mut payload = Map::new();
        payload.insert("taken".into(), Value::String(self.taken.clone()));
        payload.insert("tables".into(), Value::Object(self.tables.clone()));
        payload.insert("missing".into(), Value::Object(self.missing.clone()));
        Value::Object(payload)
    }

    /// Whether a field holds a secret.
    pub fn secret(field: &str) -> bool {
        let field = field.to_lowercase();
        Self::SECRETS.iter().any(|part| field.contains(part))
    }

    /// A table without its secrets. Most tables are rows; a few, like system/resource, one object.
    pub fn unsecret(rows: Value) -> Value {
        match rows {
            Value::Object(fields) => Value::Object(fields.into_iter().filter(|(field, _)| !Self::secret(field)).collect()),
            Value::Array(rows) => {
                Value::Array(rows.into_iter().map(|row| if row.is_object() { Self::unsecret(row) } else { row }).collect())
            }
            other => other,
        }
    }

    /// When it was taken, UTC, in ISO form.
    pub fn taken(&self) -> &str {
        &self.taken
    }

    /// The tables, as the router gave them, without their secrets.
    pub fn tables(&self) -> &Map<String, Value> {
        &self.tables
    }

    /// Each table the router could not give, with why: a phrase as its payload.
    pub fn missing(&self) -> &Map<String, Value> {
        &self.missing
    }

    /// Why a table is not in the snapshot; `None` when it is there, or was never asked for.
    pub fn why_missing(&self, path: &str) -> Option<&Value> {
        self.missing.get(path)
    }

    /// A table as it lies in the snapshot; `None` when it is not there.
    pub fn table(&self, path: &str) -> Option<&Value> {
        self.tables.get(path)
    }

    /// A table's rows. A table the router could not give, or one never asked for, is not asked for rows: that is a refusal, never an
    /// empty table.
    pub fn rows(&self, path: &str) -> Result<Vec<Row<'_>>, BadSnapshot> {
        if self.missing.contains_key(path) {
            return Err(BadSnapshot(format!("{path}: not in this snapshot")));
        }
        let (path, table) =
            self.tables.get_key_value(path).ok_or_else(|| BadSnapshot(format!("{path}: no such table in the snapshot")))?;
        Ok(Self::rows_of(path, table))
    }

    /// A table's rows where its absence is no fault — a table the router may not have — and an absent table has none.
    pub fn rows_if_any(&self, path: &str) -> Vec<Row<'_>> {
        // absent-ok: a table the router may not have holds no rows here; whoever must tell the two apart asks `why_missing` first.
        self.tables.get_key_value(path).map(|(path, table)| Self::rows_of(path, table)).unwrap_or_default()
    }

    fn rows_of<'a>(path: &'a str, table: &'a Value) -> Vec<Row<'a>> {
        match table {
            Value::Array(rows) => rows.iter().map(|value| Row { path, value }).collect(),
            Value::Object(_) => vec![Row { path, value: table }],
            _ => Vec::new(),
        }
    }

    /// How many rows in each table, in the order they were taken: for the short report after a snapshot is taken. Not every table is a
    /// list: the router gives system/resource as a single object.
    pub fn counts(&self) -> Vec<(String, usize)> {
        self.tables.iter().map(|(path, rows)| (path.clone(), rows.as_array().map_or(1, Vec::len))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn snapshot(tables: Value, missing: Value) -> Snapshot {
        Snapshot::from_payload(&json!({"taken": "2026-09-20T08:25:23+00:00", "tables": tables, "missing": missing})).unwrap()
    }

    /// A Back To Home peer as the router gives it: every field it really has, and the two it must not keep.
    fn peer() -> Value {
        json!({".id": "*5", "name": "peer5", "interface": "back-to-home-vpn", "disabled": "false", "dynamic": "true",
               "comment": "back-to-home-vpn iPhone", "responder": "true", "allowed-address": "192.168.216.3/32",
               "client-address": "192.168.216.3/32", "client-allowed-address": "", "client-dns": "192.168.216.1",
               "client-endpoint": "example.vpn.mynetname.net", "client-keepalive": "30s", "current-endpoint-address": "203.0.113.7",
               "current-endpoint-port": "4752", "endpoint-address": "", "endpoint-port": "0", "persistent-keepalive": "30s",
               "last-handshake": "1m30s", "rx": "394692", "tx": "716752", "public-key": "PUBLIC=",
               "private-key": "PRIVATE-DO-NOT-KEEP=", "preshared-key": "SHARED-DO-NOT-KEEP="})
    }

    /// The sample from a real router: the model and the rule-reader tests rest on it.
    fn fixture() -> Value {
        serde_json::from_str(include_str!("../../../fixtures/snapshot.json")).unwrap()
    }

    #[test]
    fn the_real_snapshot_has_what_the_map_needs() {
        let real = Snapshot::from_payload(&fixture()).unwrap();
        assert!(real.missing().is_empty());
        let filter = real.rows("ip/firewall/filter").unwrap();
        assert_eq!(filter.len(), 71);
        let addresses: Vec<&str> = real.rows("ip/address").unwrap().iter().map(|row| row.text("address")).collect();
        for ours in ["192.168.88.1/24", "192.168.20.1/24", "192.168.30.1/24", "192.168.40.1/24"] {
            assert!(addresses.contains(&ours), "{ours}");
        }
        let rule = filter.first().unwrap();
        assert!(["chain", "action", "bytes", "packets", "disabled"].iter().all(|field| rule.has(field)));
    }

    #[test]
    fn a_peer_keeps_everything_but_its_keys() {
        let taken = snapshot(json!({"interface/wireguard/peers": [peer()]}), json!({}));
        let kept = taken.table("interface/wireguard/peers").and_then(|rows| rows.get(0)).and_then(Value::as_object).unwrap();
        let given = peer();
        let lost: Vec<&String> = given.as_object().unwrap().keys().filter(|field| !kept.contains_key(*field)).collect();
        assert_eq!(lost, ["private-key", "preshared-key"]);
        assert_eq!(kept.get("public-key"), Some(&json!("PUBLIC=")));
        assert!(!taken.payload().to_string().contains("DO-NOT-KEEP"), "no secret is left to reach the disk");
    }

    #[test]
    fn every_spelling_the_router_uses_is_a_secret() {
        for field in [
            "private-key",
            "preshared-key",
            "vpn-private-key",
            "vpn-peer-private-key",
            "wpa2-pre-shared-key",
            "security.passphrase",
            "password",
            "ipsec-secret",
            "authentication-password",
            "auth-key",
            "tcp-md5-key",
            "psk",
        ] {
            assert!(Snapshot::secret(field), "{field}");
        }
    }

    #[test]
    fn nothing_the_map_reads_is_taken_for_a_secret() {
        let real = fixture();
        let tables = real.get("tables").and_then(Value::as_object).unwrap();
        let mut fields: Vec<String> = Vec::new();
        for rows in tables.values() {
            let rows = rows.as_array().cloned().unwrap_or_else(|| vec![rows.clone()]);
            fields.extend(rows.iter().filter_map(Value::as_object).flat_map(|row| row.keys().cloned()));
        }
        let given = peer();
        fields.extend(
            given.as_object().unwrap().keys().filter(|field| !field.ends_with("-key") || *field == "public-key").cloned(),
        );
        let taken: Vec<&String> = fields.iter().filter(|field| Snapshot::secret(field)).collect();
        assert!(taken.is_empty(), "{taken:?}");
    }

    #[test]
    fn no_secret_is_kept_however_it_is_spelled() {
        let taken = snapshot(
            json!({"interface/wireguard/peers": [{"name": "phone", "private-key": "k", "preshared-key": "p"}],
                   "system/resource": {"uptime": "1d", "vpn-Private-Key": "k"},
                   "interface/wifi": [{"security.passphrase": "x", "ssid": "home"}, "not a row"]}),
            json!({}),
        );
        assert_eq!(taken.table("interface/wireguard/peers"), Some(&json!([{"name": "phone"}])));
        assert_eq!(taken.table("system/resource"), Some(&json!({"uptime": "1d"})));
        assert_eq!(taken.table("interface/wifi"), Some(&json!([{"ssid": "home"}, "not a row"])));
    }

    #[test]
    fn a_missing_table_is_not_an_empty_one() {
        let taken = snapshot(json!({"ip/arp": []}), json!({"ip/route": {"key": "router.not-allowed", "parts": {}}}));
        assert!(taken.rows("ip/arp").unwrap().is_empty());
        assert!(taken.rows("ip/route").is_err());
        assert!(taken.rows("ip/neighbor").is_err());
        assert!(taken.rows_if_any("ip/neighbor").is_empty());
        assert!(taken.why_missing("ip/route").is_some());
    }

    #[test]
    fn a_row_says_what_it_has_and_what_it_must_have() {
        let taken = snapshot(json!({"ip/arp": [{"address": "192.168.88.2", "dynamic": "true"}]}), json!({}));
        let rows = taken.rows("ip/arp").unwrap();
        let row = rows.first().unwrap();
        assert_eq!((row.text("address"), row.text("mac-address"), row.flag("dynamic")), ("192.168.88.2", "", true));
        assert_eq!(row.field("mac-address").unwrap_err().0, "ip/arp: a row without «mac-address»");
    }

    #[test]
    fn it_comes_back_from_its_payload_and_counts_its_rows() {
        let taken = snapshot(json!({"ip/arp": [{}, {}], "system/resource": {"uptime": "1d"}}), json!({}));
        assert_eq!(Snapshot::from_payload(&taken.payload()).unwrap(), taken);
        assert_eq!(taken.counts(), [("ip/arp".to_string(), 2), ("system/resource".to_string(), 1)]);
        assert!(Snapshot::from_payload(&json!({"tables": {}})).is_err());
    }
}
