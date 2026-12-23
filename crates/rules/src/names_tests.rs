//! The names' rules, from `tests/test_names.py`: each case with its values.

use super::*;
use crate::json_form::JsonForm;
use serde_json::{Map, json};

const TAKEN: &str = "2026-09-20T05:32:28+00:00";
const NAS: &str = "192.168.20.10";

/// A snapshot of exactly the rows a test speaks of, every other table empty: `tests/samples.py`.
fn snapshot(tables: Value) -> Snapshot {
    let mut full: Map<String, Value> = Snapshot::PATHS.iter().map(|path| (path.to_string(), json!([]))).collect();
    full.extend(tables.as_object().unwrap().clone());
    Snapshot::new(TAKEN, full, Map::new())
}

fn address(ip: &str, interface: &str, network: &str) -> Value {
    json!({"address": ip, "interface": interface, "actual-interface": interface, "network": network, "dynamic": "false",
           "disabled": "false"})
}

/// A static record as the router's REST gives it: every value a string.
fn record(name: &str, answer: &str, kind: &str, fields: &[(&str, &str)]) -> Value {
    let mut row = json!({"name": name, "type": kind, "ttl": "5m", "comment": "", "disabled": "false"});
    let table = row.as_object_mut().unwrap();
    if !answer.is_empty() {
        table.insert(Record::answer(kind).unwrap().to_string(), json!(answer));
    }
    for (key, value) in fields {
        table.insert(key.replace('_', "-"), json!(value));
    }
    row
}

fn network(address: &str, dns: &str) -> Value {
    json!({"address": address, "dns-server": dns})
}

fn names(records: Vec<Value>, networks: Vec<Value>) -> Names {
    let taken = snapshot(json!({
        "ip/address": [address("192.168.88.1/24", "bridge_main", "192.168.88.0"), address("192.168.20.1/24", "vlan20_lab", "192.168.20.0")],
        "interface/list/member": [{"list": "LAN", "interface": "bridge_main"}, {"list": "WAN", "interface": "ether5"}],
        "ip/dhcp-server": [{"name": "home", "interface": "bridge_main"}, {"name": "lab", "interface": "vlan20_lab"}],
        "ip/dhcp-server/lease": [{"address": NAS, "server": "lab", "mac-address": "AA:00:00:00:00:10", "host-name": "nas01",
                                  "status": "bound"}],
        "ip/dns/static": records,
        "ip/dhcp-server/network": networks,
    }));
    Names::of(&taken, &crate::model::Network::of(&taken, &crate::atlas::Atlas::empty()).unwrap()).unwrap()
}

/// A record read from one row, as the router's table holds it.
fn record_of(row: Value) -> Record {
    let taken = snapshot(json!({"ip/dns/static": [row]}));
    let rows = taken.rows(Names::TABLE).unwrap();
    Record::of(rows.first().unwrap())
}

fn held(place: &Place) -> (Where, &str, &str, &str) {
    (place.r#where, place.who.as_str(), place.to.as_str(), place.segment.as_str())
}

// --- where a name leads ----------------------------------------------------------------------

#[test]
fn a_name_leads_to_the_device_that_holds_its_address() {
    let names = names(vec![record("lan.example", NAS, "A", &[]), record("git.lan.example", NAS, "A", &[])], vec![]);
    let [place] = names.places.as_slice() else { panic!("one place: {names:?}") };
    assert_eq!(held(place), (Where::Device, "nas01", NAS, "vlan20_lab"));
    let named: Vec<&str> = place.records.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(named, ["git.lan.example", "lan.example"]);
}

#[test]
fn the_routers_own_address_is_the_router() {
    let names = names(vec![record("router.lan", "192.168.88.1", "A", &[])], vec![]);
    let [place] = names.places.as_slice() else { panic!("one place: {names:?}") };
    assert_eq!((place.r#where, place.who.as_str(), place.segment.as_str()), (Where::Router, "", "bridge_main"));
}

/// The device may be off, or gone and its name left behind: either way it is shown.
#[test]
fn an_address_nobody_holds_is_said_to_be_held_by_nobody() {
    let names = names(
        vec![record("old.lan.example", "192.168.88.200", "A", &[]), record("far.lan.example", "10.9.9.9", "A", &[])],
        vec![],
    );
    let at = |to: &str| names.places.iter().find(|place| place.to == to).unwrap();
    let (stale, outside) = (at("192.168.88.200"), at("10.9.9.9"));
    assert_eq!((stale.r#where, stale.segment.as_str()), (Where::Nobody, "bridge_main"));
    assert_eq!((outside.r#where, outside.segment.as_str()), (Where::Nobody, ""));
}

#[test]
fn the_answer_with_the_most_names_comes_first() {
    let names = names(
        vec![
            record("router.lan", "192.168.88.1", "A", &[]),
            record("a.lan.example", NAS, "A", &[]),
            record("b.lan.example", NAS, "A", &[]),
        ],
        vec![],
    );
    let order: Vec<&str> = names.places.iter().map(|place| place.to.as_str()).collect();
    assert_eq!(order, [NAS, "192.168.88.1"]);
}

/// A name a human wrote with a capital stands where the reader looks for it, not after every small letter.
#[test]
fn the_names_of_one_answer_stand_by_name_whatever_their_case() {
    let names = names(
        vec![record("Wiki.lan", NAS, "A", &[]), record("git.lan", NAS, "A", &[]), record("Ёлка.lan", NAS, "A", &[])],
        vec![],
    );
    let [place] = names.places.as_slice() else { panic!("one place: {names:?}") };
    let named: Vec<&str> = place.records.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(named, ["git.lan", "Wiki.lan", "Ёлка.lan"]);
}

/// A CNAME whose target looks like an address is still a name, not a house.
#[test]
fn a_name_that_is_not_an_address_leads_to_no_house() {
    let names = names(vec![record("files.lan.example", NAS, "CNAME", &[])], vec![]);
    let [place] = names.places.as_slice() else { panic!("one place: {names:?}") };
    assert_eq!(held(place), (Where::Beyond, "", NAS, ""));
}

// --- what the router says of a record --------------------------------------------------------

#[test]
fn a_record_carries_its_marks() {
    assert!(record_of(record("x.lan", NAS, "A", &[("disabled", "true")])).disabled);
    assert!(record_of(record("x.lan", NAS, "A", &[("match_subdomain", "true")])).subdomains);
    let pattern = record_of(json!({"regexp": r".*\.test$", "address": NAS, "ttl": "1d"}));
    assert_eq!((pattern.name.as_str(), pattern.pattern, pattern.kind.as_str()), (r".*\.test$", true, "A"));
}

#[test]
fn a_type_the_map_does_not_know_has_no_answer_rather_than_a_guessed_one() {
    let odd = record_of(json!({"name": "x.lan", "type": "SVCB", "address": NAS}));
    assert_eq!((odd.kind.as_str(), odd.to.as_str(), odd.leads_home()), ("SVCB", "", false));
}

// --- who asks the router ---------------------------------------------------------------------

#[test]
fn a_network_handed_the_router_asks_the_router() {
    let names = names(
        vec![],
        vec![
            network("192.168.88.0/24", "192.168.88.1"),
            network("192.168.20.0/24", "192.168.20.1,8.8.8.8"),
            network("192.168.99.0/24", ""),
        ],
    );
    let [home, lab, bare] = names.askers.as_slice() else { panic!("three askers: {names:?}") };
    assert_eq!(
        (home.segment.as_str(), home.servers.as_slice(), home.router),
        ("bridge_main", ["192.168.88.1".to_string()].as_slice(), Some(true))
    );
    assert_eq!((lab.segment.as_str(), lab.router), ("vlan20_lab", Some(false)));
    assert_eq!((bare.segment.as_str(), bare.servers.as_slice(), bare.router), ("", [].as_slice(), None));
}

// --- nothing there ---------------------------------------------------------------------------

#[test]
fn a_router_without_names_is_an_empty_list() {
    assert_eq!(names(vec![], vec![]).places, []);
}

/// So an empty list is the router's answer, never a table that failed to arrive.
#[test]
fn the_names_are_a_table_no_snapshot_goes_without() {
    assert!(Snapshot::PATHS.contains(&Names::TABLE));
    assert!(!Snapshot::OPTIONAL.contains(&Names::TABLE));
}

// --- what the page reads ---------------------------------------------------------------------

/// To the letter as the Python server wrote it (`json.dumps(Names.of(...).payload(), ensure_ascii=False)` of the same rows).
#[test]
fn the_page_reads_the_names_as_they_always_were() {
    let names = names(
        vec![
            record("git.lan.example", NAS, "A", &[("comment", "forge")]),
            record("Wiki.lan", "192.168.88.1", "A", &[]),
            record("files.lan", "nas.lan", "CNAME", &[("match_subdomain", "true")]),
        ],
        vec![network("192.168.99.0/24", ""), network("192.168.88.0/24", " 192.168.88.1 , ")],
    );
    assert_eq!(
        JsonForm::TEXT.write(&names.payload()),
        r#"{"places": [{"to": "192.168.20.10", "where": "device", "who": "nas01", "segment": "vlan20_lab", "names": [{"name": "git.lan.example", "type": "A", "ttl": "5m", "comment": "forge", "disabled": false, "pattern": false, "subdomains": false}]}, {"to": "192.168.88.1", "where": "router", "who": "", "segment": "bridge_main", "names": [{"name": "Wiki.lan", "type": "A", "ttl": "5m", "comment": "", "disabled": false, "pattern": false, "subdomains": false}]}, {"to": "nas.lan", "where": "beyond", "who": "", "segment": "", "names": [{"name": "files.lan", "type": "CNAME", "ttl": "5m", "comment": "", "disabled": false, "pattern": false, "subdomains": true}]}], "askers": [{"network": "192.168.99.0/24", "segment": "", "servers": [], "router": null}, {"network": "192.168.88.0/24", "segment": "bridge_main", "servers": ["192.168.88.1"], "router": true}]}"#
    );
    assert_eq!(JsonForm::TEXT.write(&Names::default().payload()), r#"{"places": [], "askers": []}"#);
}
