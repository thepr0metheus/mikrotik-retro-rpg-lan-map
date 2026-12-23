//! The tests of the roads: tests/test_roads.py, case for case; then what the dictionary must hold for the codes, the refusals, and the
//! whole of a real house and of a tangle of rules, line by line as Python lays them out.

use super::*;
use crate::atlas::Atlas;
use crate::samples::Samples as S;
use crate::tongue::{Shelf, Tongue};
use serde_json::{Map, Value, json};
use std::collections::{BTreeSet, HashMap};

const LAB: &str = "vlan20_lab";
const HOME: &str = "bridge_main";

fn english() -> Tongue {
    Shelf::of([("en".to_string(), serde_json::from_str(include_str!("../../../web/lang/en.json")).unwrap())]).tongue("en")
}

/// Notes and signs as English: inside the map they travel as phrases without a language.
fn said(lines: &[Said]) -> Vec<String> {
    let english = english();
    lines.iter().map(|line| english.tell(line)).collect()
}

/// A forward rule that fired once, as `tests/samples.py` writes one.
fn rule(action: &str, fields: Value) -> Value {
    S::rule(action, "forward", "1", fields)
}

/// The lab may not reach home at all.
fn lab_stays_out() -> Value {
    rule("drop", json!({"src_address": "192.168.20.0/24", "dst_address": "192.168.88.0/24"}))
}

fn roads_of(taken: &Snapshot) -> Roads {
    Roads::of(taken, &Network::of(taken, &Atlas::empty()).unwrap()).unwrap()
}

/// Home and the lab, with these rules, srcnat rules and address lists.
fn world_with(rules: Value, nat: Value, lists: Value) -> Roads {
    roads_of(&S::snapshot(json!({
        "ip/address": [S::home(), S::lab()], "interface/list/member": S::members(),
        "ip/firewall/filter": rules, "ip/firewall/nat": nat, "ip/firewall/address-list": lists,
    })))
}

fn world(rules: Value) -> Roads {
    world_with(rules, json!([]), json!([]))
}

/// The road from the lab to home.
fn road(rules: Value) -> Road {
    world(rules).between(LAB, HOME).unwrap().clone()
}

fn sources(road: &Road) -> Vec<&str> {
    road.openings.iter().map(|opening| opening.source.as_str()).collect()
}

fn targets(road: &Road) -> BTreeSet<&str> {
    road.openings.iter().map(|opening| opening.target.as_str()).collect()
}

fn set(words: &[&str]) -> BTreeSet<String> {
    words.iter().map(|word| word.to_string()).collect()
}

// --- WidthTest --------------------------------------------------------------------------------------------------------------------------

/// RouterOS forward lets through by default. That must be shown, not passed over.
#[test]
fn without_a_rule_the_road_is_open_and_the_map_says_why() {
    let roads = world(json!([]));
    let open = roads.between(LAB, HOME).unwrap();
    assert_eq!(open.width, Width::All);
    assert!(open.by_default);
    let english = english();
    let heads: Vec<String> =
        roads.findings.iter().map(|finding| english.tell(&finding.said).split(':').next().unwrap().to_string()).collect();
    assert!(heads.contains(&format!("{LAB} → {HOME}")), "{heads:?}");
}

#[test]
fn a_drop_closes_the_road() {
    let shut = road(json!([lab_stays_out()]));
    assert_eq!(shut.width, Width::Shut);
    assert_eq!(shut.openings, []);
}

#[test]
fn an_accept_and_a_drop_leave_a_path() {
    let nas = json!({"src_address": "192.168.20.0/24", "dst_address": "192.168.88.200", "protocol": "tcp", "dst_port": "445"});
    let path = road(json!([S::rule("accept", "forward", "12", nas), lab_stays_out()]));
    assert_eq!(path.width, Width::Ports);
    assert_eq!(said(&path.signs()), ["tcp 445"]);
    assert_eq!(path.openings[0].target, "192.168.88.200");
    assert_eq!(path.openings[0].rules[0].packets, 12);
}

/// Rules are read in order. The same set in another order is another road.
#[test]
fn the_first_rule_wins() {
    let nas = rule(
        "accept",
        json!({"src_address": "192.168.20.0/24", "dst_address": "192.168.88.200", "protocol": "tcp", "dst_port": "445"}),
    );
    assert_eq!(road(json!([lab_stays_out(), nas.clone()])).width, Width::Shut);
    assert_eq!(road(json!([nas, lab_stays_out()])).width, Width::Ports);
}

#[test]
fn a_switched_off_rule_decides_nothing() {
    let off = rule("drop", json!({"src_address": "192.168.20.0/24", "dst_address": "192.168.88.0/24", "disabled": "true"}));
    assert_eq!(road(json!([off])).width, Width::All);
}

/// established and related answer inside a conversation already begun, not a new road.
#[test]
fn an_answer_in_a_started_talk_opens_nothing() {
    let shut = road(json!([rule("accept", json!({"connection_state": "established,related"})), lab_stays_out()]));
    assert_eq!(shut.width, Width::Shut);
}

#[test]
fn an_unknown_condition_is_not_an_open_road() {
    let minecraft = || rule("accept", json!({"src_address": "192.168.20.0/24", "content": "minecraft"}));
    assert_eq!(road(json!([minecraft(), lab_stays_out()])).width, Width::Puzzle);
    assert!(said(&world(json!([minecraft()])).notes).iter().any(|note| note.contains("content")));
}

/// "Unread" is not "shut": a shut road is simply not drawn on the map.
#[test]
fn a_rule_we_cannot_read_never_turns_into_a_closed_road() {
    assert_ne!(road(json!([rule("drop", json!({"src_address": "192.168.20.0/24", "content": "x"}))])).width, Width::Shut);
}

// --- WhoTest ----------------------------------------------------------------------------------------------------------------------------

#[test]
fn only_the_named_hosts_get_through() {
    let two = json!({"src_address": "192.168.20.10-192.168.20.11", "dst_address": "192.168.88.200", "protocol": "tcp", "dst_port": "445"});
    let path = road(json!([rule("accept", two), lab_stays_out()]));
    assert_eq!(sources(&path), ["192.168.20.10-192.168.20.11"]);
}

/// The list exists and holds no addresses. In the router such a rule never fires.
#[test]
fn an_empty_address_list_matches_nobody() {
    let roads = world_with(
        json!([rule("accept", json!({"src_address_list": "друзья", "dst_address": "192.168.88.200"})), lab_stays_out()]),
        json!([]),
        json!([{"list": "другой", "address": "192.168.20.5", "disabled": "false"}]),
    );
    assert_eq!(roads.between(LAB, HOME).unwrap().width, Width::Shut);
    assert!(roads.findings.iter().any(|finding| finding.kind.code() == "nobody-rule"));
}

#[test]
fn a_list_with_addresses_opens_the_road_for_them() {
    let roads = world_with(
        json!([
            rule(
                "accept",
                json!({"src_address_list": "друзья", "dst_address": "192.168.88.200", "protocol": "tcp", "dst_port": "445"})
            ),
            lab_stays_out(),
        ]),
        json!([]),
        json!([{"list": "друзья", "address": "192.168.20.5", "disabled": "false"}]),
    );
    assert_eq!(sources(roads.between(LAB, HOME).unwrap()), ["192.168.20.5"]);
}

/// `!list` over a list nobody ever filled lets everybody through — the opposite of the same list without the mark. Read the other way
/// round, the map hides a wide-open road and swears the door is shut, which is worse than saying nothing at all.
#[test]
fn everyone_except_an_empty_list_is_everyone() {
    let roads = world_with(
        json!([rule("accept", json!({"src_address_list": "!враги", "dst_address": "192.168.88.200"})), lab_stays_out()]),
        json!([]),
        json!([{"list": "другой", "address": "192.168.20.5", "disabled": "false"}]),
    );
    let path = roads.between(LAB, HOME).unwrap();
    assert_eq!((path.width, sources(path)), (Width::Most, vec!["192.168.20.0/24"]));
}

#[test]
fn everyone_except_the_listed_hosts() {
    let roads = world_with(
        json!([
            rule(
                "accept",
                json!({"src_address_list": "!враги", "dst_address": "192.168.88.200", "protocol": "tcp", "dst_port": "445"})
            ),
            lab_stays_out(),
        ]),
        json!([]),
        json!([{"list": "враги", "address": "192.168.20.5", "disabled": "false"}]),
    );
    assert_eq!(sources(roads.between(LAB, HOME).unwrap()), ["192.168.20.0-192.168.20.4, 192.168.20.6-192.168.20.255"]);
}

/// The mark belongs to `src-address` too, not only to lists and interfaces.
#[test]
fn everyone_except_this_address() {
    let path = road(json!([
        rule(
            "accept",
            json!({"src_address": "!192.168.20.5", "dst_address": "192.168.88.200", "protocol": "tcp", "dst_port": "445"})
        ),
        lab_stays_out(),
    ]));
    assert_eq!(sources(&path), ["192.168.20.0-192.168.20.4, 192.168.20.6-192.168.20.255"]);
}

/// `!LAN` means "through any but these". Home is on the LAN list, Lab is not.
#[test]
fn everyone_except_these_interfaces() {
    let roads = world(json!([
        S::rule("accept", "input", "1", json!({"protocol": "udp", "dst_port": "53"})),
        S::rule("drop", "input", "1", json!({"in_interface_list": "!LAN"})),
    ]));
    assert_eq!(roads.between(HOME, Roads::ROUTER).unwrap().width, Width::All);
    let lab = roads.between(LAB, Roads::ROUTER).unwrap();
    assert_eq!((lab.width, said(&lab.signs())), (Width::Ports, vec!["udp 53".to_string()]));
}

// --- PierTest ---------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_way_out_is_open_except_where_it_is_not() {
    let roads = world(json!([
        rule("drop", json!({"src_address": "192.168.20.0/24", "dst_address": "10.0.0.0/8"})),
        rule("accept", json!({"src_address": "192.168.20.0/24", "out_interface_list": "WAN"})),
    ]));
    let pier = roads.between(LAB, Roads::INTERNET).unwrap();
    assert_eq!(pier.width, Width::Most);
    assert_eq!(pier.shut_to(), "10.0.0.0/8");
}

/// Two rules shut two networks: each network is told its own rule, not both of them.
#[test]
fn each_shut_piece_names_the_rules_that_shut_it_there() {
    let roads = world(json!([
        rule("drop", json!({"src_address": "192.168.20.0/24", "dst_address": "10.0.0.0/8", "comment": "ten"})),
        rule("drop", json!({"src_address": "192.168.20.0/24", "dst_address": "192.168.0.0/24", "comment": "tp-link"})),
        rule("accept", json!({"src_address": "192.168.20.0/24", "out_interface_list": "WAN"})),
    ]));
    let pier = roads.between(LAB, Roads::INTERNET).unwrap();
    assert_eq!(pier.width, Width::Most);
    let pieces: Vec<(&str, Vec<&str>)> = pier
        .shut
        .iter()
        .map(|piece| (piece.place.as_str(), piece.rules.iter().map(|one| one.comment.as_str()).collect()))
        .collect();
    assert_eq!(pieces, [("10.0.0.0/8", vec!["ten"]), ("192.168.0.0/24", vec!["tp-link"])]);
    assert_eq!(pier.shut_to(), "10.0.0.0/8, 192.168.0.0/24");
}

/// A private network behind the WAN port: home may go there, the lab may not, nobody's road starts there, and the internet no longer
/// counts it among the places it leaves out.
#[test]
fn the_yard_beyond_the_gate_is_reached_but_never_a_start() {
    let taken = S::snapshot(json!({
        "ip/address": [S::home(), S::lab(), S::address("192.168.0.2/24", "ether5", "192.168.0.0", "false")],
        "interface/list/member": S::members(),
        "ip/firewall/filter": [
            rule("accept", json!({"src_address": "192.168.88.0/24", "dst_address": "192.168.0.0/24", "out_interface_list": "WAN"})),
            rule("drop", json!({"src_address": "192.168.20.0/24", "dst_address": "192.168.0.0/24", "out_interface_list": "WAN"})),
            rule("accept", json!({"out_interface_list": "WAN"})),
        ],
    }));
    let roads = roads_of(&taken);
    assert_eq!(roads.roads.iter().filter(|road| road.source == "ether5").collect::<Vec<_>>(), Vec::<&Road>::new());
    assert_eq!(roads.between(HOME, "ether5").unwrap().width, Width::All);
    assert_eq!(roads.between(LAB, "ether5").unwrap().width, Width::Shut);
    assert_eq!(roads.between(LAB, Roads::INTERNET).unwrap().width, Width::All);
}

#[test]
fn a_name_changed_on_the_way_is_said_out_loud() {
    let roads = world_with(
        json!([]),
        json!([{"chain": "srcnat", "action": "masquerade", "packets": "5", "src-address": "192.168.20.0/24",
                "out-interface": "bridge_main"}]),
        json!([]),
    );
    assert!(!roads.between(LAB, HOME).unwrap().renamed.is_empty());
    assert!(roads.findings.iter().any(|finding| finding.kind.code() == "renamed"));
}

// --- AsideTest: what the map does not count it says out loud — without frightening anyone needlessly -------------------------------------

fn notes_of(tables: Value) -> Vec<String> {
    let mut all = json!({"ip/address": [S::home(), S::lab()], "interface/list/member": S::members()});
    for (path, rows) in tables.as_object().unwrap() {
        all[path] = rows.clone();
    }
    said(&roads_of(&S::snapshot(all)).notes)
}

#[test]
fn a_rule_in_raw_is_named_because_we_do_not_read_it() {
    let notes = notes_of(json!({"ip/firewall/raw": [S::rule("drop", "prerouting", "1", json!({}))]}));
    assert!(notes.iter().any(|note| note.contains("raw") && note.contains('1')), "{notes:?}");
}

/// A bookkeeping counter changes no packet's fate, and that is what should be said.
#[test]
fn a_counter_in_mangle_scares_nobody() {
    let notes = notes_of(json!({"ip/firewall/mangle": [S::rule("passthrough", "forward", "1", json!({}))]}));
    assert!(notes.iter().any(|note| note.contains("bookkeeping counters")), "{notes:?}");
}

#[test]
fn a_missing_table_is_not_the_same_as_an_empty_one() {
    let bare = S::snapshot(json!({"ip/address": [S::home()]}));
    let mut tables = bare.tables().clone();
    tables.shift_remove("ip/firewall/raw");
    let without = Snapshot::new(bare.taken(), tables, Map::new());
    let notes = said(&roads_of(&without).notes);
    assert!(notes.iter().any(|note| note.contains("holds no") && note.contains("raw")), "{notes:?}");
    assert!(!notes_of(json!({})).iter().any(|note| note.contains("raw")));
}

#[test]
fn a_living_ipsec_policy_is_a_reason_to_look_closer() {
    let alive = notes_of(json!({"ip/ipsec/policy": [{"template": "false", "disabled": "false"}]}));
    assert!(alive.iter().any(|note| note.contains("may well fire")), "{alive:?}");
    let template = notes_of(json!({"ip/ipsec/policy": [{"template": "true"}]}));
    assert!(template.iter().any(|note| note.contains("only the template")), "{template:?}");
}

// --- RealRulesTest: real rules from the house, such a tangle could never be invented for a test -----------------------------------------

fn real() -> Roads {
    roads_of(&S::fixture())
}

#[test]
fn lab_reaches_home_only_through_named_ports_of_the_nas() {
    let roads = real();
    let lab = roads.between("vlan20_lab", "bridge_main").unwrap();
    assert_eq!(lab.width, Width::Ports);
    assert_eq!(
        said(&lab.signs()).into_iter().collect::<BTreeSet<_>>(),
        set(&["icmp", "tcp 443", "tcp 445", "tcp 2222", "tcp 3000", "tcp 8065"])
    );
    assert_eq!(targets(lab), BTreeSet::from(["192.168.88.200"]));
}

#[test]
fn lab_and_iot_do_not_see_each_other() {
    let roads = real();
    assert_eq!(roads.between("vlan20_lab", "vlan30_iot").unwrap().width, Width::Shut);
    assert_eq!(roads.between("vlan30_iot", "vlan20_lab").unwrap().width, Width::Shut);
}

/// A finding: there is no "Lab → guests" rule at all, and RouterOS lets through.
#[test]
fn lab_reaches_the_guests_because_nobody_forbade_it() {
    let roads = real();
    let guests = roads.between("vlan20_lab", "vlan40_homenet").unwrap();
    assert_eq!((guests.width, guests.by_default), (Width::All, true));
}

#[test]
fn the_guests_road_to_the_lab_is_the_minecraft_one_and_it_is_mossy() {
    let roads = real();
    let road = roads.between("vlan40_homenet", "vlan20_lab").unwrap();
    assert_eq!(targets(road), BTreeSet::from(["192.168.20.30"]));
    assert_eq!(
        said(&road.signs()).into_iter().collect::<BTreeSet<_>>(),
        set(&["tcp 25565", "tcp 25566", "tcp 25567", "udp 19132", "udp 19133", "udp 19134"])
    );
    assert!(road.dead(), "the rules are there and have never fired");
}

#[test]
fn the_guests_go_out_but_not_into_private_networks() {
    let roads = real();
    let pier = roads.between("vlan40_homenet", Roads::INTERNET).unwrap();
    assert_eq!(pier.width, Width::Most);
    for network in ["10.0.0.0/8", "172.16.0.0/12"] {
        assert!(pier.shut_to().contains(network), "{network}");
    }
}

#[test]
fn home_talks_to_the_router_freely_and_the_others_by_ports() {
    let roads = real();
    assert_eq!(roads.between("bridge_main", Roads::ROUTER).unwrap().width, Width::All);
    let lab = roads.between("vlan20_lab", Roads::ROUTER).unwrap();
    assert_eq!(lab.width, Width::Ports);
    assert!(said(&lab.signs()).contains(&"udp 53".to_string()));
}

#[test]
fn thirty_one_rules_have_never_fired() {
    let roads = real();
    let dead: Vec<&Finding> = roads.findings.iter().filter(|finding| finding.kind.code() == "dead-rule").collect();
    assert_eq!(dead[0].rules.len(), 31);
}

#[test]
fn what_we_did_not_read_is_named() {
    let notes = said(&real().notes);
    assert!(notes.iter().any(|note| note.contains("connection-nat-state")));
    assert!(notes.iter().any(|note| note.contains("raw")));
}

// --- the codes the page draws by, and the words for them --------------------------------------------------------------------------------

/// A code with no word would reach the reader as a bare key; tests/test_tongue.py asks the same of the dictionary.
#[test]
fn every_width_and_every_kind_of_finding_has_its_words() {
    let english = english();
    for width in Width::EVERY {
        assert!(english.has(&format!("road.width.{}", width.code())), "{width:?}");
        assert!(english.has(&format!("road.short.{}", width.code())), "{width:?}");
        assert!(width == Width::Shut || english.has(&format!("md.width.{}", width.code())), "{width:?}");
    }
    for kind in FindingKind::EVERY {
        assert!(english.has(&format!("find.kind.{}", kind.code())), "{kind:?}");
        assert!(english.has(&format!("find.short.{}", kind.code())), "{kind:?}");
        assert!(english.has(&format!("find.why.{}", kind.code())), "{kind:?}");
        assert!(english.has(&kind.key()), "{kind:?}");
    }
    let codes: Vec<&str> = Width::EVERY.iter().map(|width| width.code()).collect();
    assert_eq!(codes, ["all", "most", "ports", "shut", "puzzle"]);
    let codes: Vec<&str> = FindingKind::EVERY.iter().map(|kind| kind.code()).collect();
    assert_eq!(codes, ["no-rule", "mossy", "renamed", "dead-rule", "switched-off", "nobody-rule", "puzzle"]);
}

/// A road laid by hand — as the gate's tests lay theirs — reads like one the chain laid: nothing on it, no signs, no moss.
#[test]
fn a_road_laid_by_hand_holds_nothing_it_was_not_given() {
    let road = Road::new("guests", "lab", Width::Shut);
    assert_eq!(
        (road.openings.len(), road.by_default, road.shut_to(), road.dead(), road.signs()),
        (0, false, String::new(), false, vec![])
    );
    let opening = Opening {
        source: "192.168.10.0/24".into(),
        target: "192.168.20.0/24".into(),
        protocol: Opening::ANY_PROTOCOL.into(),
        ports: Space::ANY_PORT.into(),
        by_default: false,
        rules: vec![RuleRef {
            table: Table::Filter,
            index: 9,
            action: "accept".into(),
            comment: "?".into(),
            packets: 0,
            id: String::new(),
        }],
        source_spans: Space::addresses("192.168.10.0/24").unwrap(),
        target_spans: Space::addresses("192.168.20.0/24").unwrap(),
    };
    let road = Road { openings: vec![opening], ..Road::new("guests", "lab", Width::Most) };
    assert!(road.dead());
    assert_eq!(said(&road.signs()), ["any"]);
    assert_eq!(said(&Road { width: Width::All, ..road.clone() }.signs()), Vec::<String>::new());
}

/// Without the address-list table a list's name cannot be told from an empty list, so the rule is unread rather than read as matching
/// nobody — or, with `!`, everybody. `Roads::of` never gets this far, since a snapshot without that table is refused first, so the reader
/// is asked directly, as python3.14 answers `Reader({}, {}, lists_known=False)`.
#[test]
fn a_list_the_snapshot_cannot_show_is_unread_not_empty() {
    let (lists, members) = (HashMap::new(), HashMap::new());
    let reader = reader::Reader { lists: &lists, members: &members, lists_known: false };
    let taken = S::snapshot(json!({"ip/firewall/filter": [rule("accept", json!({"src_address_list": "!друзья"}))]}));
    let rules = reader.rules(&taken, Table::Filter, "forward").unwrap();
    assert_eq!(rules[0].source, Space::whole(Space::ADDRESS_HIGH));
    assert_eq!(said(&rules[0].unknown), ["src-address-list: the snapshot holds no list «друзья»"]);
}

// --- refusals: where Python stopped with an error, the roads refuse -----------------------------------------------------------------------

fn refused(tables: Value) -> String {
    let mut all = json!({"ip/address": [S::home(), S::lab()], "interface/list/member": S::members()});
    for (path, rows) in tables.as_object().unwrap() {
        all[path] = rows.clone();
    }
    let taken = S::snapshot(all);
    Roads::of(&taken, &Network::of(&taken, &Atlas::empty()).unwrap()).unwrap_err().0
}

#[test]
fn a_table_the_roads_cannot_read_is_a_refusal_not_a_road_over_a_hole() {
    assert_eq!(
        refused(json!({"ip/firewall/filter": [S::rule("accept", "forward", "many", json!({}))]})),
        "forward rule 0: «many» is no count of packets"
    );
    assert_eq!(
        refused(json!({"ip/firewall/nat": [{"chain": "srcnat", "action": "masquerade", "packets": [1]}]})),
        "srcnat rule 0: «[1]» is no count of packets"
    );
    assert_eq!(
        refused(json!({"ip/firewall/address-list": [{"address": "192.168.20.5"}]})),
        "ip/firewall/address-list: a row without «list»"
    );
    let bare = S::snapshot(json!({"ip/address": [S::home()]}));
    let without = S::without(&bare, "ip/firewall/filter", json!({"key": "router.not-allowed", "parts": {}}));
    let network = Network::of(&without, &Atlas::empty()).unwrap();
    assert_eq!(Roads::of(&without, &network).unwrap_err().0, "ip/firewall/filter: not in this snapshot");
}

/// A count written as Python's `int()` reads one is read so; none written, or written empty, is none caught.
#[test]
fn packets_are_counted_as_python_counts_them() {
    let fired = |packets: Value| {
        let mut row = rule("accept", json!({}));
        if packets.is_null() {
            row.as_object_mut().unwrap().shift_remove("packets");
        } else {
            row["packets"] = packets;
        }
        world(json!([row])).between(LAB, HOME).unwrap().openings[0].rules.first().map(|one| one.packets)
    };
    assert_eq!(fired(json!("1_000")), Some(1000));
    assert_eq!(fired(json!(" 12 ")), Some(12));
    assert_eq!(fired(json!(7)), Some(7));
    assert_eq!(fired(json!("")), Some(0));
    assert_eq!(fired(Value::Null), Some(0));
}

// --- the whole of it, as Python lays it out ----------------------------------------------------------------------------------------------

/// Roads told line by line, as `render_roads.py` told Python's when the golden texts below were written: every road with its width,
/// openings, pieces and rules by their rows, then the findings and the notes in English.
fn told(roads: &Roads) -> String {
    let english = english();
    let refs = |rules: &[RuleRef]| rules.iter().map(|rule| rule.index.to_string()).collect::<Vec<_>>().join(",");
    let mut lines = vec![format!("taken {}", roads.taken)];
    for road in &roads.roads {
        let mut head = format!("{} > {}: {}", road.source, road.target, road.width.code());
        if road.by_default {
            head.push_str(" default");
        }
        if road.dead() {
            head.push_str(" dead");
        }
        lines.push(head);
        for opening in &road.openings {
            let default = if opening.by_default { " default" } else { "" };
            let (from, to, protocol, ports) = (&opening.source, &opening.target, &opening.protocol, &opening.ports);
            lines.push(format!("  open {from} > {to} {protocol} {ports} [{}]{default}", refs(&opening.rules)));
        }
        for piece in &road.shut {
            lines.push(format!("  shut {} [{}]", piece.place, refs(&piece.rules)));
        }
        for (name, rules) in [("shut by", &road.shut_by), ("puzzles", &road.puzzles), ("renamed", &road.renamed)] {
            if !rules.is_empty() {
                lines.push(format!("  {name} [{}]", refs(rules)));
            }
        }
        let signs: Vec<String> = road.signs().iter().map(|sign| english.tell(sign)).collect();
        if !signs.is_empty() {
            lines.push(format!("  signs {}", signs.join(" | ")));
        }
    }
    for finding in &roads.findings {
        lines.push(format!("finding {}: {} [{}]", finding.kind.code(), english.tell(&finding.said), refs(&finding.rules)));
    }
    lines.extend(roads.notes.iter().map(|note| format!("note {}", english.tell(note))));
    lines.join("\n")
}

/// Line for line, so that a difference is named by where it is.
fn same(told: &str, golden: &str) {
    for (at, (have, want)) in told.lines().zip(golden.lines()).enumerate() {
        assert_eq!(have, want, "line {}", at + 1);
    }
    assert_eq!(told.lines().count(), golden.lines().count(), "{told}");
}

#[test]
fn the_whole_house_is_laid_out_as_python_lays_it() {
    same(&told(&real()), HOUSE);
}

#[test]
fn a_tangle_of_rules_is_laid_out_as_python_lays_it() {
    same(&told(&roads_of(&S::snapshot(serde_json::from_str(TANGLE).unwrap()))), TANGLED);
}

// --- the golden texts -------------------------------------------------------------------------------------------------------------------

/// The real house as Python laid it out: `render_roads.py` over fixtures/snapshot.json.
const HOUSE: &str = r#"taken 2026-09-20T05:35:49+00:00
bridge_main > vlan20_lab: all default
  open 192.168.88.0/24 > 192.168.20.0-192.168.20.19 any any-port [] default
  open 192.168.88.0/24 > 192.168.20.0-192.168.20.19 tcp any-port [] default
  open 192.168.88.0/24 > 192.168.20.20 any any-port [] default
  open 192.168.88.0/24 > 192.168.20.20 tcp 0-8099, 8200-65535 [] default
  open 192.168.88.0/24 > 192.168.20.20 tcp 8100-8199 [60]
  open 192.168.88.0/24 > 192.168.20.21-192.168.20.255 any any-port [] default
  open 192.168.88.0/24 > 192.168.20.21-192.168.20.255 tcp any-port [] default
bridge_main > vlan30_iot: all default
  open 192.168.88.0/24 > 192.168.30.0/24 any any-port [] default
bridge_main > vlan40_homenet: all default
  open 192.168.88.0/24 > 192.168.40.0/24 any any-port [] default
bridge_main > back-to-home-vpn: all default
  open 192.168.88.0/24 > 192.168.216.0/24 any any-port [] default
bridge_main > ether5_to_internet: all default
  open 192.168.88.0/24 > 192.168.0.0/24 any any-port [] default
  renamed [8]
bridge_main > internet: all default
  open 192.168.88.0/24 > 0.0.0.0-192.167.255.255 any any-port [] default
  open 192.168.88.0/24 > 192.168.1.0-192.168.19.255 any any-port [] default
  open 192.168.88.0/24 > 192.168.21.0-192.168.29.255 any any-port [] default
  open 192.168.88.0/24 > 192.168.217.0-255.255.255.255 any any-port [] default
  open 192.168.88.0/24 > 192.168.31.0-192.168.39.255 any any-port [] default
  open 192.168.88.0/24 > 192.168.41.0-192.168.87.255 any any-port [] default
  open 192.168.88.0/24 > 192.168.89.0-192.168.215.255 any any-port [] default
  renamed [8]
bridge_main > router: all default
  open 192.168.88.0/24 > 192.168.88.1 any any-port [] default
  open 192.168.88.0/24 > 192.168.88.1 icmp any-port [7]
  open 192.168.88.0/24 > 192.168.88.1 udp 0-37638, 37640-65535 [] default
  open 192.168.88.0/24 > 192.168.88.1 udp 37639 [1]
vlan20_lab > bridge_main: ports
  open 192.168.20.21 > 192.168.88.200 icmp any-port [48]
  open 192.168.20.23 > 192.168.88.200 icmp any-port [52]
  open 192.168.20.0-192.168.20.9, 192.168.20.11-192.168.20.19, 192.168.20.21-192.168.20.22, 192.168.20.24-192.168.20.255 > 192.168.88.200 tcp 2222 [63]
  open 192.168.20.10 > 192.168.88.200 tcp 2222 [46]
  open 192.168.20.20 > 192.168.88.200 tcp 2222 [59]
  open 192.168.20.23 > 192.168.88.200 tcp 2222 [56]
  open 192.168.20.10 > 192.168.88.200 tcp 3000 [57]
  open 192.168.20.20 > 192.168.88.200 tcp 3000 [58]
  open 192.168.20.21 > 192.168.88.200 tcp 3000 [49]
  open 192.168.20.23 > 192.168.88.200 tcp 3000 [55]
  open 192.168.20.0/24 > 192.168.88.200 tcp 443 [64]
  open 192.168.20.0-192.168.20.9, 192.168.20.11-192.168.20.20, 192.168.20.22, 192.168.20.24-192.168.20.255 > 192.168.88.200 tcp 445 [61]
  open 192.168.20.10 > 192.168.88.200 tcp 445 [50]
  open 192.168.20.21 > 192.168.88.200 tcp 445 [47]
  open 192.168.20.23 > 192.168.88.200 tcp 445 [53]
  open 192.168.20.0-192.168.20.9, 192.168.20.11-192.168.20.22, 192.168.20.24-192.168.20.255 > 192.168.88.200 tcp 8065 [62]
  open 192.168.20.10 > 192.168.88.200 tcp 8065 [54]
  open 192.168.20.23 > 192.168.88.200 tcp 8065 [51]
  shut by [65]
  renamed [1,2,3,4,5,7]
  signs icmp | tcp 2222 | tcp 3000 | tcp 443 | tcp 445 | tcp 8065
vlan20_lab > vlan30_iot: shut
  shut by [69]
vlan20_lab > vlan40_homenet: all default
  open 192.168.20.0/24 > 192.168.40.0/24 any any-port [] default
vlan20_lab > back-to-home-vpn: all default
  open 192.168.20.0/24 > 192.168.216.0/24 any any-port [] default
vlan20_lab > ether5_to_internet: all default
  open 192.168.20.0/24 > 192.168.0.0/24 any any-port [] default
  renamed [8]
vlan20_lab > internet: all default
  open 192.168.20.0/24 > 0.0.0.0-192.167.255.255 any any-port [] default
  open 192.168.20.0/24 > 192.168.1.0-192.168.19.255 any any-port [] default
  open 192.168.20.0/24 > 192.168.21.0-192.168.29.255 any any-port [] default
  open 192.168.20.0/24 > 192.168.217.0-255.255.255.255 any any-port [] default
  open 192.168.20.0/24 > 192.168.31.0-192.168.39.255 any any-port [] default
  open 192.168.20.0/24 > 192.168.41.0-192.168.87.255 any any-port [] default
  open 192.168.20.0/24 > 192.168.89.0-192.168.215.255 any any-port [] default
  renamed [8]
vlan20_lab > router: ports
  open 192.168.20.0/24 > 192.168.20.1 icmp any-port [7]
  open 192.168.20.0/24 > 192.168.20.1 tcp 53 [11]
  open 192.168.20.0/24 > 192.168.20.1 udp 123 [19]
  open 192.168.20.0/24 > 192.168.20.1 udp 37639 [1]
  open 192.168.20.0/24 > 192.168.20.1 udp 53 [10]
  open 192.168.20.0/24 > 192.168.20.1 udp 67-68 [14]
  shut by [23]
  signs icmp | tcp 53 | udp 123 | udp 37639 | udp 53 | udp 67-68
vlan30_iot > bridge_main: ports dead
  open 192.168.30.0/24 > 192.168.88.200 tcp 445 [66]
  open 192.168.30.0/24 > 192.168.88.200 tcp 8065 [67]
  shut by [68]
  renamed [6]
  signs tcp 445 | tcp 8065
vlan30_iot > vlan20_lab: shut
  shut by [70]
vlan30_iot > vlan40_homenet: all default
  open 192.168.30.0/24 > 192.168.40.0/24 any any-port [] default
vlan30_iot > back-to-home-vpn: all default
  open 192.168.30.0/24 > 192.168.216.0/24 any any-port [] default
vlan30_iot > ether5_to_internet: all default
  open 192.168.30.0/24 > 192.168.0.0/24 any any-port [] default
  renamed [8]
vlan30_iot > internet: all default
  open 192.168.30.0/24 > 0.0.0.0-192.167.255.255 any any-port [] default
  open 192.168.30.0/24 > 192.168.1.0-192.168.19.255 any any-port [] default
  open 192.168.30.0/24 > 192.168.21.0-192.168.29.255 any any-port [] default
  open 192.168.30.0/24 > 192.168.217.0-255.255.255.255 any any-port [] default
  open 192.168.30.0/24 > 192.168.31.0-192.168.39.255 any any-port [] default
  open 192.168.30.0/24 > 192.168.41.0-192.168.87.255 any any-port [] default
  open 192.168.30.0/24 > 192.168.89.0-192.168.215.255 any any-port [] default
  renamed [8]
vlan30_iot > router: ports
  open 192.168.30.0/24 > 192.168.30.1 icmp any-port [7]
  open 192.168.30.0/24 > 192.168.30.1 tcp 53 [13]
  open 192.168.30.0/24 > 192.168.30.1 udp 123 [20]
  open 192.168.30.0/24 > 192.168.30.1 udp 37639 [1]
  open 192.168.30.0/24 > 192.168.30.1 udp 53 [12]
  open 192.168.30.0/24 > 192.168.30.1 udp 67-68 [9]
  shut by [23]
  signs icmp | tcp 53 | udp 123 | udp 37639 | udp 53 | udp 67-68
vlan40_homenet > bridge_main: ports
  open 192.168.40.0/24 > 192.168.88.200 tcp 443 [42]
  open 192.168.40.0/24 > 192.168.88.200 tcp 50001-50002 [32]
  open 192.168.40.0/24 > 192.168.88.200 tcp 8000 [41]
  shut by [43]
  renamed [9]
  signs tcp 443 | tcp 50001-50002 | tcp 8000
vlan40_homenet > vlan20_lab: ports dead
  open 192.168.40.100, 192.168.40.115 > 192.168.20.30 tcp 25565 [33]
  open 192.168.40.107-192.168.40.108 > 192.168.20.30 tcp 25565 [31]
  open 192.168.40.100, 192.168.40.115 > 192.168.20.30 tcp 25566 [36]
  open 192.168.40.107-192.168.40.108 > 192.168.20.30 tcp 25566 [35]
  open 192.168.40.100, 192.168.40.115 > 192.168.20.30 tcp 25567 [39]
  open 192.168.40.107-192.168.40.108 > 192.168.20.30 tcp 25567 [38]
  open 192.168.40.100, 192.168.40.115 > 192.168.20.30 udp 19132 [34]
  open 192.168.40.100, 192.168.40.115 > 192.168.20.30 udp 19133 [37]
  open 192.168.40.100, 192.168.40.115 > 192.168.20.30 udp 19134 [40]
  shut by [43]
  signs tcp 25565 | tcp 25566 | tcp 25567 | udp 19132 | udp 19133 | udp 19134
vlan40_homenet > vlan30_iot: shut
  shut by [43]
vlan40_homenet > back-to-home-vpn: shut
  shut by [43]
vlan40_homenet > ether5_to_internet: shut
  shut by [43]
  renamed [8]
vlan40_homenet > internet: most
  open 192.168.40.0/24 > 0.0.0.0-9.255.255.255 any any-port [44]
  open 192.168.40.0/24 > 11.0.0.0-172.15.255.255 any any-port [44]
  open 192.168.40.0/24 > 172.32.0.0-192.167.255.255 any any-port [44]
  open 192.168.40.0/24 > 192.169.0.0-255.255.255.255 any any-port [44]
  shut 10.0.0.0/8 [29]
  shut 172.16.0.0/12 [30]
  shut 192.168.1.0-192.168.19.255 [43]
  shut 192.168.21.0-192.168.29.255 [43]
  shut 192.168.31.0-192.168.39.255 [43]
  shut 192.168.41.0-192.168.87.255 [43]
  shut 192.168.89.0-192.168.215.255 [43]
  shut 192.168.217.0-192.168.255.255 [43]
  shut by [29,30,43]
  renamed [8]
  signs any
vlan40_homenet > router: ports
  open 192.168.40.0/24 > 192.168.40.1 icmp any-port [7]
  open 192.168.40.0/24 > 192.168.40.1 tcp 53 [17]
  open 192.168.40.0/24 > 192.168.40.1 udp 123 [21]
  open 192.168.40.0/24 > 192.168.40.1 udp 37639 [1]
  open 192.168.40.0/24 > 192.168.40.1 udp 53 [16]
  open 192.168.40.117 > 192.168.40.1 udp 5353 [3]
  open 192.168.40.0/24 > 192.168.40.1 udp 67-68 [15]
  shut by [22,4]
  signs icmp | tcp 53 | udp 123 | udp 37639 | udp 53 | udp 5353 | udp 67-68
back-to-home-vpn > bridge_main: all default
  open 192.168.216.0/24 > 192.168.88.0/24 any any-port [] default
  renamed [0]
back-to-home-vpn > vlan20_lab: all default
  open 192.168.216.0/24 > 192.168.20.0/24 any any-port [] default
  renamed [0]
back-to-home-vpn > vlan30_iot: all default
  open 192.168.216.0/24 > 192.168.30.0/24 any any-port [] default
  renamed [0]
back-to-home-vpn > vlan40_homenet: all default
  open 192.168.216.0/24 > 192.168.40.0/24 any any-port [] default
  renamed [0]
back-to-home-vpn > ether5_to_internet: all default
  open 192.168.216.0/24 > 192.168.0.0/24 any any-port [] default
  renamed [0,8]
back-to-home-vpn > internet: all default
  open 192.168.216.0/24 > 0.0.0.0-192.167.255.255 any any-port [] default
  open 192.168.216.0/24 > 192.168.1.0-192.168.19.255 any any-port [] default
  open 192.168.216.0/24 > 192.168.21.0-192.168.29.255 any any-port [] default
  open 192.168.216.0/24 > 192.168.217.0-255.255.255.255 any any-port [] default
  open 192.168.216.0/24 > 192.168.31.0-192.168.39.255 any any-port [] default
  open 192.168.216.0/24 > 192.168.41.0-192.168.87.255 any any-port [] default
  open 192.168.216.0/24 > 192.168.89.0-192.168.215.255 any any-port [] default
  renamed [0,8]
back-to-home-vpn > router: all default
  open 192.168.216.0/24 > 192.168.216.1 any any-port [] default
  open 192.168.216.0/24 > 192.168.216.1 icmp any-port [7]
  open 192.168.216.0/24 > 192.168.216.1 udp 0-37638, 37640-65535 [] default
  open 192.168.216.0/24 > 192.168.216.1 udp 37639 [1]
  renamed [0]
finding no-rule: bridge_main → vlan20_lab: open because there is no rule []
finding no-rule: bridge_main → vlan30_iot: open because there is no rule []
finding no-rule: bridge_main → vlan40_homenet: open because there is no rule []
finding no-rule: bridge_main → back-to-home-vpn: open because there is no rule []
finding no-rule: bridge_main → ether5_to_internet: open because there is no rule []
finding no-rule: bridge_main → internet: open because there is no rule []
finding no-rule: vlan20_lab → vlan40_homenet: open because there is no rule []
finding no-rule: vlan20_lab → back-to-home-vpn: open because there is no rule []
finding no-rule: vlan20_lab → ether5_to_internet: open because there is no rule []
finding no-rule: vlan20_lab → internet: open because there is no rule []
finding no-rule: vlan30_iot → vlan40_homenet: open because there is no rule []
finding no-rule: vlan30_iot → back-to-home-vpn: open because there is no rule []
finding no-rule: vlan30_iot → ether5_to_internet: open because there is no rule []
finding no-rule: vlan30_iot → internet: open because there is no rule []
finding no-rule: back-to-home-vpn → bridge_main: open because there is no rule []
finding no-rule: back-to-home-vpn → vlan20_lab: open because there is no rule []
finding no-rule: back-to-home-vpn → vlan30_iot: open because there is no rule []
finding no-rule: back-to-home-vpn → vlan40_homenet: open because there is no rule []
finding no-rule: back-to-home-vpn → ether5_to_internet: open because there is no rule []
finding no-rule: back-to-home-vpn → internet: open because there is no rule []
finding mossy: vlan30_iot → bridge_main: open, but never once needed [66,67]
finding mossy: vlan40_homenet → vlan20_lab: open, but never once needed [33,31,36,35,39,38,34,37,40]
finding renamed: bridge_main → ether5_to_internet: they will see the router, not the guest [8]
finding renamed: vlan20_lab → bridge_main: they will see the router, not the guest [1,2,3,4,5,7]
finding renamed: vlan20_lab → ether5_to_internet: they will see the router, not the guest [8]
finding renamed: vlan30_iot → bridge_main: they will see the router, not the guest [6]
finding renamed: vlan30_iot → ether5_to_internet: they will see the router, not the guest [8]
finding renamed: vlan40_homenet → bridge_main: they will see the router, not the guest [9]
finding renamed: vlan40_homenet → ether5_to_internet: they will see the router, not the guest [8]
finding renamed: back-to-home-vpn → bridge_main: they will see the router, not the guest [0]
finding renamed: back-to-home-vpn → vlan20_lab: they will see the router, not the guest [0]
finding renamed: back-to-home-vpn → vlan30_iot: they will see the router, not the guest [0]
finding renamed: back-to-home-vpn → vlan40_homenet: they will see the router, not the guest [0]
finding renamed: back-to-home-vpn → ether5_to_internet: they will see the router, not the guest [0,8]
finding renamed: back-to-home-vpn → router: they will see the router, not the guest [0]
finding dead-rule: rules that never fired once: 31 [0,24,25,31,32,33,34,35,36,37,38,39,40,42,45,47,48,49,52,55,58,60,66,67,68,70,3,8,13,20,21]
finding nobody-rule: rules with an empty address list: 1 [0]
finding puzzle: rules with a condition I do not know: 1 [45]
note the snapshot holds no «ip/firewall/raw» table: raw rules fire before all the others, so the roads may be narrower
note the snapshot holds no «ip/firewall/mangle» table: mangle marks change a packet's path, so the roads may be narrower
note rule 24: an IPsec rule: traffic between subnets does not go through it
note rule 25: an IPsec rule: traffic between subnets does not go through it
note rule 45: the condition «connection-nat-state»"#;

/// A tangle of rules over home and the lab: every way a rule can be misread, a list with a name in it, `port` for `dst-port`, `reject`,
/// a rule set aside, every table beside the filter, and srcnat rules that do and do not rename. `S::snapshot` fills in the rest, as
/// `snapshot(**tables)` of tests/samples.py does.
const TANGLE: &str = r#"{
 "ip/address": [
  {"address": "192.168.88.1/24", "interface": "bridge_main", "actual-interface": "bridge_main", "network": "192.168.88.0", "dynamic": "false", "disabled": "false"},
  {"address": "192.168.20.1/24", "interface": "vlan20_lab", "actual-interface": "vlan20_lab", "network": "192.168.20.0", "dynamic": "false", "disabled": "false"},
  {"address": "95.24.13.7/24", "interface": "ether5", "actual-interface": "ether5", "network": "95.24.13.0", "dynamic": "true", "disabled": "false"}
 ],
 "interface/list/member": [
  {"list": "LAN", "interface": "bridge_main"},
  {"list": "WAN", "interface": "ether5"},
  {"list": "HOMES", "interface": "bridge_main"},
  {"list": "HOMES", "interface": "vlan20_lab"}
 ],
 "ip/firewall/address-list": [
  {"list": "friends", "address": "192.168.20.7", "disabled": "false"},
  {"list": "blocked", "address": "192.168.20.66", "disabled": "false"},
  {"list": "blocked", "address": "example.com", "disabled": "false"},
  {"list": "blocked", "address": "192.168.20.99", "disabled": "true"}
 ],
 "ip/firewall/filter": [
  {".id": "*1", "chain": "forward", "action": "accept", "connection-state": "established,related", "packets": "900", "comment": ""},
  {".id": "*2", "chain": "forward", "action": "drop", "connection-state": "invalid", "packets": "3", "comment": ""},
  {".id": "*3", "chain": "forward", "action": "accept", "src-address": "192.168.20.0/24", "dst-address": "192.168.88.10", "protocol": "tcp", "dst-port": "22,80-81", "packets": "0", "comment": "ssh and web"},
  {".id": "*4", "chain": "forward", "action": "accept", "src-address": "192.168.20.5", "dst-address": "192.168.88.0/24", "protocol": "udp", "port": "53", "packets": "7", "comment": "dns by port"},
  {".id": "*5", "chain": "forward", "action": "reject", "src-address": "192.168.20.0/24", "dst-address": "192.168.88.0/24", "protocol": "tcp", "packets": "2", "comment": "no tcp"},
  {".id": "*6", "chain": "forward", "action": "accept", "src-address-list": "!blocked", "dst-address": "192.168.88.20", "packets": "4", "comment": "all but blocked"},
  {".id": "*7", "chain": "forward", "action": "accept", "src-address": "192.168.20.0/24", "src-address-list": "friends", "dst-address": "192.168.88.0/24", "packets": "5", "comment": "friends"},
  {".id": "*8", "chain": "forward", "action": "drop", "src-address": "192.168.20.0/24", "dst-address": "192.168.88.0/24", "packets": "8", "comment": "lab stays out"},
  {".id": "*9", "chain": "forward", "action": "drop", "src-address": "192.168.20.0/24", "out-interface-list": "WAN", "packets": "11", "comment": "lab offline"},
  {".id": "*A", "chain": "forward", "action": "drop", "src-address": "192.168.88.0/24", "dst-address": "10.0.0.0/8", "out-interface-list": "WAN", "packets": "1", "comment": "no ten"},
  {".id": "*B", "chain": "forward", "action": "drop", "src-address": "192.168.88.0/24", "dst-address": "172.16.0.0/12", "disabled": "true", "packets": "0", "comment": "off"},
  {".id": "*C", "chain": "forward", "action": "accept", "src-address": "192.168.88.0/24", "dst-address": "192.168.20.0/24", "protocol": "tcp", "dst-port": "nope", "packets": "1", "comment": "bad port"},
  {".id": "*D", "chain": "forward", "action": "accept", "src-address": "192.168.88.300", "dst-address": "192.168.20.0/24", "packets": "1", "comment": "bad address"},
  {".id": "*E", "chain": "forward", "action": "jump", "jump-target": "mine", "src-address": "192.168.88.0/24", "dst-address": "192.168.20.0/24", "packets": "1", "comment": "a jump"},
  {".id": "*F", "chain": "forward", "action": "accept", "ipsec-policy": "in,ipsec", "packets": "0", "comment": "ipsec"},
  {".id": "*10", "chain": "forward", "action": "passthrough", "log": "true", "packets": "6", "comment": "count"},
  {".id": "*11", "chain": "forward", "action": "drop", "src-address": "192.168.88.0/24", "dst-address-list": "nobody-here", "packets": "1", "comment": "empty list"},
  {".id": "*12", "chain": "input", "action": "accept", "protocol": "icmp", "packets": "40", "comment": "ping"},
  {".id": "*13", "chain": "input", "action": "accept", "in-interface-list": "LAN", "packets": "50", "comment": "home"},
  {".id": "*14", "chain": "input", "action": "accept", "src-address": "192.168.20.0/24", "in-interface": "vlan20_lab", "in-interface-list": "!LAN", "packets": "1", "comment": "both ways"},
  {".id": "*15", "chain": "input", "action": "accept", "src-address": "192.168.20.0/24", "in-interface-list": "NOPE", "protocol": "tcp", "dst-port": "8291", "packets": "1", "comment": "no such list"},
  {".id": "*16", "chain": "input", "action": "accept", "protocol": "udp", "dst-port": "53", "connection-state": "new,established", "packets": "9", "comment": "dns"},
  {".id": "*17", "chain": "input", "action": "drop", "in-interface-list": "!LAN", "packets": "0", "comment": "the rest"}
 ],
 "ip/firewall/nat": [
  {".id": "*1", "chain": "srcnat", "action": "masquerade", "out-interface-list": "WAN", "packets": "100", "comment": "out"},
  {".id": "*2", "chain": "srcnat", "action": "masquerade", "src-address": "192.168.20.0/24", "out-interface": "bridge_main", "packets": "3", "comment": "lab as router"},
  {".id": "*3", "chain": "srcnat", "action": "src-nat", "src-address": "192.168.20.0/24", "dst-address": "192.168.88.0/24", "disabled": "true", "packets": "0", "comment": "off"},
  {".id": "*4", "chain": "srcnat", "action": "accept", "src-address": "192.168.88.0/24", "packets": "1", "comment": "not a renaming"},
  {".id": "*5", "chain": "dstnat", "action": "dst-nat", "dst-port": "8080", "packets": "1", "comment": "not srcnat"}
 ],
 "ip/firewall/raw": [
  {"chain": "prerouting", "action": "drop", "src-address": "1.2.3.4"},
  {"chain": "prerouting", "action": "passthrough"}
 ],
 "ip/firewall/mangle": [
  {"chain": "forward", "action": "passthrough"}
 ],
 "ip/ipsec/policy": [
  {"template": "true"},
  {"template": "false", "disabled": "false"}
 ]
}"#;

/// The tangle as Python laid it out: `render_tangle.py`.
const TANGLED: &str = r#"taken 2026-09-20T05:32:28+00:00
bridge_main > vlan20_lab: puzzle
  puzzles [12,11]
bridge_main > internet: most default
  open 192.168.88.0/24 > 0.0.0.0-9.255.255.255 any any-port [] default
  open 192.168.88.0/24 > 11.0.0.0-192.168.19.255 any any-port [] default
  open 192.168.88.0/24 > 192.168.21.0-192.168.87.255 any any-port [] default
  open 192.168.88.0/24 > 192.168.89.0-255.255.255.255 any any-port [] default
  shut 10.0.0.0/8 [9]
  shut by [9]
  renamed [0]
  signs any
bridge_main > router: all
  open 192.168.88.0/24 > 192.168.88.1 any any-port [18]
  open 192.168.88.0/24 > 192.168.88.1 icmp any-port [17]
  open 192.168.88.0/24 > 192.168.88.1 udp any-port [18]
vlan20_lab > bridge_main: ports
  open 192.168.20.7 > 192.168.88.0-192.168.88.9 any any-port [6]
  open 192.168.20.5 > 192.168.88.0-192.168.88.9 udp 53 [3]
  open 192.168.20.7 > 192.168.88.0-192.168.88.9 udp any-port [6]
  open 192.168.20.7 > 192.168.88.10 any any-port [6]
  open 192.168.20.0/24 > 192.168.88.10 tcp 22, 80-81 [2]
  open 192.168.20.5 > 192.168.88.10 udp 53 [3]
  open 192.168.20.7 > 192.168.88.10 udp any-port [6]
  open 192.168.20.7 > 192.168.88.11-192.168.88.19 any any-port [6]
  open 192.168.20.5 > 192.168.88.11-192.168.88.19 udp 53 [3]
  open 192.168.20.7 > 192.168.88.11-192.168.88.19 udp any-port [6]
  open 192.168.20.0-192.168.20.65, 192.168.20.67-192.168.20.255 > 192.168.88.20 any any-port [5]
  open 192.168.20.5 > 192.168.88.20 udp 0-52, 54-65535 [5]
  open 192.168.20.5 > 192.168.88.20 udp 53 [3]
  open 192.168.20.0-192.168.20.4, 192.168.20.6-192.168.20.65, 192.168.20.67-192.168.20.255 > 192.168.88.20 udp any-port [5]
  open 192.168.20.7 > 192.168.88.21-192.168.88.255 any any-port [6]
  open 192.168.20.5 > 192.168.88.21-192.168.88.255 udp 53 [3]
  open 192.168.20.7 > 192.168.88.21-192.168.88.255 udp any-port [6]
  shut by [7,4]
  renamed [1]
  signs any | udp 53 | udp | tcp 22, 80-81 | udp 0-52, 54-65535
vlan20_lab > internet: shut
  shut by [8]
  renamed [0]
vlan20_lab > router: puzzle
  open 192.168.20.0/24 > 192.168.20.1 icmp any-port [17]
  puzzles [19]
finding no-rule: bridge_main → internet: open because there is no rule []
finding renamed: vlan20_lab → bridge_main: they will see the router, not the guest [1]
finding dead-rule: rules that never fired once: 3 [2,14,22]
finding switched-off: switched-off rules: 1 [10]
finding nobody-rule: rules with an empty address list: 1 [16]
finding puzzle: rules with a condition I do not know: 5 [11,12,13,19,20]
note «ip/firewall/raw» holds 1 rules — raw rules fire before all the others, and I do not count them
note «ip/firewall/mangle» holds only bookkeeping counters: they do not touch the roads
note IPsec policies: 1 — I set IPsec rules aside, and with a policy they may well fire
note rule 14: an IPsec rule: traffic between subnets does not go through it
note rule 11: dst-port: not a port: nope
note rule 12: src-address: not an address: 192.168.88.300
note rule 13: the condition «jump-target»
note rule 13: the action «jump»
note rule 19: in-interface/in-interface-list: «through these» and «but these» at once
note rule 20: in-interface-list: the snapshot holds no list «NOPE»"#;
