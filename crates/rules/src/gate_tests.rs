//! The tests of `gate`: those of tests/test_gate.py, case for case, then the edges of reading a target and a profile, each value as
//! python3.14 gives it.

use super::*;
use serde_json::json;

/// The reverse proxy as DSM writes it, cut down to the cases that matter: one name on two ports, a name with an access profile, a name
/// led on to another machine, a block with nowhere to pass.
pub(crate) const PROXY: &str = r#"server {
    listen 80;
    listen [::]:80;
    server_name lan.example ;
    if ( $host !~ "(^lan.example$)" ) { return 404; }
    location / {
        proxy_set_header        Host            $http_host;
        proxy_pass http://127.0.0.1:18090;
    }
    error_page 403 404 500 502 503 504 /dsm_error_page;
    location /dsm_error_page {
        internal;
        root /usr/syno/share/nginx;
        allow all;
    }
}
server {
    listen 443 ssl;
    listen [::]:443 ssl;
    server_name lan.example ;
    location / {
        proxy_pass http://127.0.0.1:18090;
    }
}
server {
    listen 443 ssl;
    listen [::]:443 ssl;
    server_name vault.lan.example ;
    include /usr/syno/etc/www/certificate/ReverseProxy_f50e/cert.conf*;
    include conf.d/.acl.6499f021.conf*;
    location / {
        proxy_pass http://127.0.0.1:18100;
    }
}
server {
    listen 443 ssl;
    server_name caravan.lan.example ;
    location / {
        proxy_pass http://192.168.30.20:7990;
    }
}
server {
    listen 443 ssl;
    server_name nowhere.lan.example ;
    return 404;
}
"#;
pub(crate) const PROFILE: &str = "\nallow 192.168.10.0/24;\n\nallow 192.168.88.0/24;\n\ndeny all;\n";
pub(crate) const NAS: &str = "192.168.20.10";

fn space(text: &str) -> Space {
    Space::addresses(text).unwrap()
}

fn guests() -> Space {
    space("192.168.10.0/24")
}

fn door(to: &str, profile: Profile) -> Door {
    Door { name: "a".into(), ports: vec![json!(443)], to: to.into(), profile }
}

fn lines(lines: Value) -> Profile {
    Profile::Lines(lines.as_array().unwrap().clone())
}

// --- ProxyRulesTest ---------------------------------------------------------------------------------------------------------------------

#[test]
fn a_block_is_read_for_its_names_ports_target_and_profile() {
    let blocks = ProxyRules::blocks(PROXY);
    let names: Vec<&[String]> = blocks.iter().map(|block| block.names.as_slice()).collect();
    assert_eq!(names, [["lan.example"], ["lan.example"], ["vault.lan.example"], ["caravan.lan.example"]]);
    let vault = &blocks[2];
    assert_eq!(
        (vault.ports.as_slice(), vault.to.as_str(), vault.profile.as_str()),
        ([443].as_slice(), "http://127.0.0.1:18100", "conf.d/.acl.6499f021.conf")
    );
    assert_eq!(blocks[0].ports, [80], "the [::]:80 twin is the same port");
}

/// `allow all` inside the error page's location lets the error page be shown, nothing more.
#[test]
fn the_error_pages_allow_all_is_not_a_profile() {
    assert_eq!(ProxyRules::blocks(PROXY)[0].profile, "");
}

#[test]
fn a_profile_is_read_in_its_own_order() {
    assert_eq!(ProxyRules::rules(PROFILE), [["allow", "192.168.10.0/24"], ["allow", "192.168.88.0/24"], ["deny", "all"]]);
}

#[test]
fn a_block_closed_where_it_opens_or_never_passing_on_is_no_door() {
    let text = "server { listen 80; proxy_pass http://x; }\nserver {\n listen ٤٤٣;\n listen 127.0.0.1:8443;\n server_name a b ;\n proxy_pass http://one;\n proxy_pass http://two;\n}\n";
    let blocks = ProxyRules::blocks(text);
    assert_eq!(blocks.len(), 1);
    // Python's `\d` and `int` read any script's digits, and `listen 127.0.0.1:8443` its first number.
    assert_eq!(
        (blocks[0].ports.as_slice(), blocks[0].names.as_slice(), blocks[0].to.as_str()),
        ([443, 127].as_slice(), ["a".to_string(), "b".to_string()].as_slice(), "http://one")
    );
}

// --- the gate's reading, without its files ---------------------------------------------------------------------------------------------

#[test]
fn every_name_is_one_door_and_one_name_on_two_ports_is_one() {
    let doors = GateReading::doors(PROXY, |include| (include == "conf.d/.acl.6499f021.conf").then(|| PROFILE.to_string()));
    assert_eq!(
        Value::Array(doors),
        json!([
            {"name": "caravan.lan.example", "ports": [443], "to": "http://192.168.30.20:7990", "profile": null},
            {"name": "lan.example", "ports": [80, 443], "to": "http://127.0.0.1:18090", "profile": null},
            {"name": "vault.lan.example", "ports": [443], "to": "http://127.0.0.1:18100",
             "profile": [["allow", "192.168.10.0/24"], ["allow", "192.168.88.0/24"], ["deny", "all"]]},
        ])
    );
}

#[test]
fn a_profile_that_will_not_open_is_unread_never_everyone() {
    let doors = GateReading::doors(PROXY, |_| None);
    assert_eq!(doors[2]["profile"], json!(GateReading::UNREAD));
    assert_eq!(doors[0]["profile"], Value::Null, "no include is no profile");
}

#[test]
fn the_firewall_says_whether_it_is_on_and_how_many_rules_its_profile_holds() {
    let profiles = [
        json!({"name": "default", "rules": null, "adapterPolicyMap": {"global": 2}}),
        json!({"name": "custom", "rules": [{"policy": 1}, {"policy": 0}]}),
    ];
    let mut read = profiles.to_vec();
    read.insert(0, json!({"profile": "default", "status": false}));
    assert_eq!(
        GateReading::wall(&json!({"profile": "default", "status": false}), &read),
        json!({"missing": "", "on": false, "profile": "default", "rules": 0})
    );
    assert_eq!(
        GateReading::wall(&json!({"profile": "custom", "status": true}), &read),
        json!({"missing": "", "on": true, "profile": "custom", "rules": 2})
    );
    assert_eq!(
        GateReading::wall(&json!({"profile": "gone", "status": 1}), &read),
        json!({"missing": "", "on": true, "profile": "gone", "rules": null})
    );
    assert_eq!(GateReading::wall(&json!(["no", "table"]), &read), json!({"missing": "gate.firewall-unreadable"}));
}

#[test]
fn what_is_not_there_is_named() {
    assert_eq!(
        GateReading::payload(Err(GateReading::NOT_MOUNTED), GateReading::missing(GateReading::FIREWALL_NOT_MOUNTED)),
        json!({"missing": "gate.not-mounted", "doors": [], "firewall": {"missing": "gate.firewall-not-mounted"}})
    );
}

// --- DoorTest ---------------------------------------------------------------------------------------------------------------------------

#[test]
fn no_profile_lets_in_whoever_arrives() {
    assert_eq!(door("http://127.0.0.1:1", Profile::Everyone).admitted(&guests()), Some(guests()));
}

#[test]
fn the_first_line_that_matches_decides() {
    let vault =
        door("http://127.0.0.1:18100", lines(json!([["deny", "192.168.10.5"], ["allow", "192.168.10.0/24"], ["deny", "all"]])));
    assert_eq!(vault.admitted(&guests()), Some(&guests() - &space("192.168.10.5")));
    assert_eq!(vault.admitted(&space("192.168.20.0/24")), Some(Space::default()));
}

#[test]
fn an_address_no_line_matches_is_let_in() {
    assert_eq!(
        door("x", lines(json!([["deny", "192.168.10.0/25"]]))).admitted(&guests()),
        Some(space("192.168.10.128-192.168.10.255"))
    );
}

#[test]
fn an_ipv6_or_socket_line_cannot_touch_an_ipv4_network() {
    assert_eq!(door("x", lines(json!([["deny", "fe80::/10"], ["deny", "unix:"]]))).admitted(&guests()), Some(guests()));
}

#[test]
fn a_line_the_map_cannot_read_makes_the_answer_unread() {
    assert_eq!(door("x", lines(json!([["allow", "example.com"]]))).admitted(&guests()), None);
    assert_eq!(door("x", Profile::Unread(json!("unread"))).admitted(&guests()), None);
    // Python fell over these; here they are lines nobody can read.
    assert_eq!(door("x", lines(json!([["allow"]]))).admitted(&guests()), None);
    assert_eq!(door("x", lines(json!([["allow", 5]]))).admitted(&guests()), None);
}

#[test]
fn where_a_name_leads_and_whether_it_stays_on_the_nas() {
    assert_eq!(door("https://localhost:5001", Profile::Everyone).backend(), ("localhost".to_string(), 5001));
    assert_eq!(door("http://192.168.30.20", Profile::Everyone).backend(), ("192.168.30.20".to_string(), 80));
    assert!(door("http://localhost:8080", Profile::Everyone).local(NAS));
    assert!(door(&format!("http://{NAS}:8080"), Profile::Everyone).local(NAS));
    assert!(!door("http://192.168.30.20:7990", Profile::Everyone).local(NAS));
    assert!(
        !door(&format!("http://{NAS}:8080"), Profile::Everyone).local(""),
        "no address of its own: only the loopback names stay"
    );
}

#[test]
fn a_target_is_read_as_pythons_urlsplit_reads_it() {
    // Each as python3.14 gives `Door(...).backend`.
    for (to, host, port) in [
        ("HTTPS://Host.Example", "host.example", 443),
        ("http://x:0", "x", 80),
        ("http://x:99999", "x", 80),
        ("http://x:08080", "x", 8080),
        ("http://[::1]:8080/", "::1", 8080),
        ("http://u@h:81", "h", 81),
        (" http://h:82", "h", 82),
        ("h:83", "", 80),
        ("//h:84", "h", 84),
        ("http://h:+85", "h", 80),
        ("unix:/x", "", 80),
        ("", "", 80),
        ("http://[fe80::1%25ETH0]:8", "fe80::1%25ETH0", 8),
        ("http://h:80:90", "h", 80),
        ("http://h:٤٤", "h", 80),
        ("ftp://H%AB:21", "h%AB", 21),
        ("http://h\t:8\n6", "h", 86),
    ] {
        assert_eq!(door(to, Profile::Everyone).backend(), (host.to_string(), port), "{to:?}");
    }
}

#[test]
fn a_door_is_read_as_the_watcher_wrote_it_and_an_odd_name_as_python_said_it() {
    let written =
        json!({"name": "vault.lan.example", "ports": [443], "to": "http://127.0.0.1:18100", "profile": [["deny", "all"]]});
    let vault = Door::of(written.as_object().unwrap());
    assert_eq!(
        (vault.name.as_str(), vault.ports.as_slice(), vault.profile),
        ("vault.lan.example", [json!(443)].as_slice(), lines(json!([["deny", "all"]])))
    );
    // Python's `str()` said `None` and `5`; its `tuple("443")` made three ports of letters, and here ports that are no list are none.
    let odd = Door::of(json!({"name": null, "to": 5, "ports": "443", "profile": "unread"}).as_object().unwrap());
    assert_eq!(
        (odd.name.as_str(), odd.to.as_str(), odd.ports.len(), odd.profile),
        ("None", "5", 0, Profile::Unread(json!("unread")))
    );
    assert_eq!(Door::all(Some(&json!([written, 7, null]))).len(), 1, "an item that is no table is no door");
}

// --- GateTest ---------------------------------------------------------------------------------------------------------------------------

use crate::containers::{Containers, Written};
use crate::model::{Network, Segment};
use crate::roads::{Opening, Road, Roads, RuleRef, Table, Width};
use crate::tongue::Shelf;

/// 2026-10-04T20:00:00+00:00.
const NOW: f64 = 1_791_144_000.0;

fn segment(key: &str, network: &str) -> Segment {
    Segment {
        key: key.into(),
        title: key.into(),
        network: network.into(),
        gateway: network.replace("0/24", "1"),
        vlan: None,
        trusted: false,
        temporary: false,
        lists: Vec::new(),
        outside: false,
    }
}

fn opening(source: &str, target: &str, protocol: &str, ports: &str) -> Opening {
    Opening {
        source: source.into(),
        target: target.into(),
        protocol: protocol.into(),
        ports: ports.into(),
        by_default: false,
        rules: Vec::new(),
        source_spans: space(source),
        target_spans: space(target),
    }
}

fn road(source: &str, target: &str, width: Width, openings: Vec<Opening>) -> Road {
    Road { openings, ..Road::new(source, target, width) }
}

/// Guests reach the whole NAS network; the NAS reaches caravan in the lab on 7990 only; the UPS reaches the chat on the NAS and nothing
/// else. Nothing leads from the guests into the lab.
struct GateCase {
    network: Network,
    roads: Roads,
    doors: Value,
}

impl GateCase {
    fn new() -> Self {
        let segments =
            [("guests", "192.168.10.0/24"), ("nas", "192.168.20.0/24"), ("lab", "192.168.30.0/24"), ("ups", "192.168.40.0/24")];
        let network = Network {
            taken: "taken".into(),
            segments: segments.iter().map(|(key, network)| segment(key, network)).collect(),
            devices: Vec::new(),
            puzzles: Vec::new(),
            outpost: None,
        };
        let roads = vec![
            road("guests", "nas", Width::All, vec![opening("192.168.10.0/24", "192.168.20.0/24", "any", Space::ANY_PORT)]),
            road("nas", "lab", Width::Ports, vec![opening("192.168.20.0/24", "192.168.30.20", "tcp", "7990")]),
            road("ups", "nas", Width::Ports, vec![opening("192.168.40.0/24", NAS, "tcp", "8065")]),
            road("guests", "lab", Width::Shut, Vec::new()),
        ];
        let doors = json!([
            {"name": "vault.lan.example", "ports": [443], "to": "http://127.0.0.1:18100", "profile": [["allow", "192.168.10.0/24"], ["deny", "all"]]},
            {"name": "caravan.lan.example", "ports": [443], "to": "http://192.168.30.20:7990", "profile": null},
            {"name": "ha.lan.example", "ports": [443], "to": "http://192.168.20.40:8123", "profile": null},
        ]);
        Self { network, roads: Roads { taken: "taken".into(), roads, findings: Vec::new(), notes: Vec::new() }, doors }
    }

    fn payload(&self, written: Option<Value>, roads: &Roads, here: &str) -> Value {
        let containers = Containers::new(written.map_or(Written::NoFile, Written::of), NOW);
        let english = Shelf::of([("en".to_string(), serde_json::from_str(include_str!("../../../web/lang/en.json")).unwrap())])
            .tongue("en");
        Gate::of(&containers, &self.network, roads, here).payload(&english)
    }

    fn told(&self, doors: Option<Value>, here: &str, roads: Option<&Roads>) -> Map<String, Value> {
        let firewall = json!({"missing": "", "on": false, "profile": "default", "rules": 0});
        let written = json!({"taken": "2026-10-04T19:50:00+00:00", "every": 3600,
                             "gate": {"missing": "", "doors": doors.unwrap_or_else(|| self.doors.clone()), "firewall": firewall}});
        let payload = self.payload(Some(written), roads.unwrap_or(&self.roads), here);
        payload["doors"].as_array().unwrap().iter().map(|one| (one["name"].as_str().unwrap().to_string(), one.clone())).collect()
    }

    fn door(&self, name: &str) -> Value {
        self.told(None, NAS, None)[name].clone()
    }
}

/// The NAS's own network arrives without the router and is turned away; the UPS never gets as far as port 443, so the profile has nothing
/// to say to it.
#[test]
fn dsm_turns_away_only_those_the_router_lets_reach_the_nas() {
    let vault = GateCase::new().door("vault.lan.example");
    assert_eq!(vault["refuses"], json!([{"segment": "nas", "whole": true, "space": "192.168.20.0/24"}]));
    assert_eq!(vault["past"], json!([]));
}

#[test]
fn a_name_led_on_to_another_machine_is_a_way_past_the_router() {
    let caravan = GateCase::new().door("caravan.lan.example");
    assert_eq!(
        (&caravan["local"], &caravan["beyond"], &caravan["to"]),
        (&json!(false), &json!("lab"), &json!("192.168.30.20:7990"))
    );
    assert_eq!(caravan["past"], json!([{"segment": "guests", "whole": true, "space": "192.168.10.0/24"}]));
}

#[test]
fn a_machine_the_guests_reach_anyway_is_no_way_past_anything() {
    assert_eq!(GateCase::new().door("ha.lan.example")["past"], json!([]));
}

#[test]
fn a_name_the_nas_itself_cannot_reach_leads_nobody_anywhere() {
    let case = GateCase::new();
    let roads =
        Roads { roads: case.roads.roads.iter().filter(|road| road.source != "nas").cloned().collect(), ..case.roads.clone() };
    assert_eq!(case.told(None, NAS, Some(&roads))["caravan.lan.example"]["past"], json!([]));
}

#[test]
fn a_profile_turns_away_part_of_a_network_by_its_addresses() {
    let doors = json!([{"name": "half", "ports": [443], "to": "http://127.0.0.1:1", "profile": [["deny", "192.168.10.0/25"]]}]);
    assert_eq!(
        GateCase::new().told(Some(doors), NAS, None)["half"]["refuses"],
        json!([{"segment": "guests", "whole": false, "space": "192.168.10.0-192.168.10.127"}])
    );
}

#[test]
fn an_unread_rule_on_the_way_is_unclear_not_open() {
    let case = GateCase::new();
    let puzzle =
        RuleRef { table: Table::Filter, index: 9, action: "accept".into(), comment: "?".into(), packets: 1, id: String::new() };
    let mut roads = case.roads.clone();
    roads.roads[0] = Road { puzzles: vec![puzzle], ..Road::new("guests", "nas", Width::Puzzle) };
    let vault = case.told(None, NAS, Some(&roads))["vault.lan.example"].clone();
    assert_eq!(
        (&vault["refuses"], &vault["unclear"]),
        (&json!([{"segment": "nas", "whole": true, "space": "192.168.20.0/24"}]), &json!(["guests"]))
    );
}

#[test]
fn without_its_own_address_the_map_tells_the_names_and_judges_nothing() {
    let vault = GateCase::new().told(None, "", None)["vault.lan.example"].clone();
    assert_eq!(
        (&vault["refuses"], &vault["past"], &vault["profile"]),
        (&json!([]), &json!([]), &json!([["allow", "192.168.10.0/24"], ["deny", "all"]]))
    );
}

#[test]
fn what_the_watcher_did_not_read_is_named() {
    let case = GateCase::new();
    let missing = |written: Option<Value>| case.payload(written, &case.roads, NAS)["missing"].clone();
    assert_eq!(missing(None), json!("gate.no-snapshot"));
    assert_eq!(missing(Some(json!({"taken": "2026-10-04T19:50:00+00:00"}))), json!("gate.not-read"));
    assert_eq!(
        missing(Some(json!({"taken": "2026-10-04T19:50:00+00:00", "gate": {"missing": "gate.not-mounted"}}))),
        json!("gate.not-mounted")
    );
}

#[test]
fn the_firewall_is_one_sentence_and_an_unread_one_says_so() {
    let case = GateCase::new();
    let wall = |firewall: Value| {
        let written = json!({"taken": "x", "gate": {"missing": "", "doors": [], "firewall": firewall}});
        case.payload(Some(written), &case.roads, NAS)["wall"].as_str().unwrap().to_string()
    };
    assert_eq!(wall(json!({"missing": "", "on": false, "profile": "default", "rules": 0})), "DSM's firewall is off.");
    assert!(wall(json!({"missing": "", "on": true, "profile": "custom", "rules": 3})).contains("rules: 3"));
    assert!(wall(json!({"missing": "gate.firewall-not-mounted"})).contains("does not know"));
    assert!(wall(json!({})).contains("does not know"));
}
