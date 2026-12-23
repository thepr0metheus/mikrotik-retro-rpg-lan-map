//! The tests of the walks: tests/test_traffic.py, case for case, with its values; then what Rust reads its own way — the fields of a row,
//! a shout in IPv6's clothes, the order of equal counts, the cut-offs and a range the map cannot read.

use super::*;
use crate::atlas::Atlas;
use crate::model::Segment;
use crate::samples::Samples as S;
use crate::tongue::Shelf;
use serde_json::{Map, Value, json};

const LAB: &str = "vlan20_lab";
const HOME: &str = "bridge_main";
const TUNNEL: &str = "back-to-home-vpn";

fn tunnel() -> Value {
    S::address("192.168.216.1/24", TUNNEL, "192.168.216.0", "false")
}

/// A connection as the router lists it: from a port of the caller's to 443.
fn link_by(source: &str, target: &str, protocol: &str) -> Value {
    json!({"src-address": format!("{source}:51234"), "dst-address": format!("{target}:443"), "protocol": protocol})
}

fn link(source: &str, target: &str) -> Value {
    link_by(source, target, "tcp")
}

fn peer(ip: &str, handshake: &str) -> Value {
    json!({"interface": TUNNEL, "allowed-address": format!("{ip}/32"), "last-handshake": handshake, "disabled": "false"})
}

fn cached(name: &str, data: &str, kind: &str) -> Value {
    json!({"name": name, "data": data, "type": kind, "ttl": "00:04:33"})
}

/// A snapshot, its network and a memory: walks borrow the memory, so the three live together.
struct World {
    snapshot: Snapshot,
    network: Network,
    memory: Memory,
}

impl World {
    fn of(snapshot: Snapshot) -> Self {
        let network = Network::of(&snapshot, &Atlas::empty()).unwrap();
        Self { snapshot, network, memory: Memory::default() }
    }

    fn remembering(mut self, name: &str, address: &str) -> Self {
        self.memory = self.memory.learned(&[cached(name, address, "A")], "2026-09-20T05:00:00+00:00");
        self
    }

    fn traffic(&self) -> Traffic<'_> {
        Traffic::of(&self.snapshot, &self.network, &self.memory).unwrap()
    }
}

/// Home, the lab and the tunnel, with these connections, this cache and these peers.
fn walking_with(links: Value, cache: Value, peers: Value) -> World {
    World::of(S::snapshot(json!({
        "ip/address": [S::home(), S::lab(), tunnel()], "interface/list/member": S::members(),
        "ip/firewall/connection": links, "ip/dns/cache": cache, "interface/wireguard/peers": peers,
    })))
}

fn walking(links: Value) -> World {
    walking_with(links, json!([]), json!([]))
}

/// The counts as Python's dictionary compares them: by pair, whatever the order.
fn counts(traffic: &Traffic<'_>) -> BTreeMap<(String, String), usize> {
    traffic.counts().iter().cloned().collect()
}

fn pairs(expected: &[(&str, &str, usize)]) -> BTreeMap<(String, String), usize> {
    expected.iter().map(|(source, target, count)| ((source.to_string(), target.to_string()), *count)).collect()
}

fn names(walks: &[Walk]) -> Vec<&str> {
    // absent-ok: a far end with no name reads as an empty one, as Python's walk wrote it.
    walks.iter().map(|walk| walk.called.name().unwrap_or("")).collect()
}

// --- tests/test_traffic.py ------------------------------------------------------------------------------------------------------------

#[test]
fn who_walks_between_castles() {
    let world = walking(json!([link("192.168.20.10", "192.168.88.200"), link("192.168.20.11", "192.168.88.200")]));
    assert_eq!(counts(&world.traffic()), pairs(&[(LAB, HOME, 2)]));
}

#[test]
fn a_walk_outside_is_a_walk_to_the_sea() {
    let world = walking(json!([link("192.168.88.10", "142.250.74.14")]));
    assert_eq!(counts(&world.traffic()), pairs(&[(HOME, Roads::INTERNET, 1)]));
}

/// 192.168.88.1 lies inside 192.168.88.0/24, so by range alone the router would pass for a dweller of Home, and a conversation with him
/// would be drawn as a journey there.
#[test]
fn talking_to_the_router_is_not_walking_into_his_network() {
    let world = walking(json!([link("192.168.20.10", "192.168.88.1")]));
    assert_eq!(counts(&world.traffic()), pairs(&[(LAB, Roads::ROUTER, 1)]));
}

#[test]
fn the_router_speaking_out_starts_at_his_own_square() {
    let world = walking(json!([link("192.168.88.1", "216.239.35.4")]));
    assert_eq!(counts(&world.traffic()), pairs(&[(Roads::ROUTER, Roads::INTERNET, 1)]));
}

/// Home to 192.168.88.1 is a walk out of Home, not a walk inside it: the two ends differ.
#[test]
fn a_castle_talking_to_its_own_gateway_still_leaves_the_castle() {
    let world = walking(json!([link("192.168.88.10", "192.168.88.1")]));
    assert_eq!(counts(&world.traffic()), pairs(&[(HOME, Roads::ROUTER, 1)]));
}

/// Neighbour calls neighbour past the router. What he never saw, the map will not show.
#[test]
fn inside_one_castle_the_router_sees_nothing() {
    assert_eq!(counts(&walking(json!([link("192.168.88.10", "192.168.88.11")])).traffic()), pairs(&[]));
}

/// The router keeps an established TCP connection for a day after its last packet. A phone whose tunnel went quiet an hour ago cannot send
/// a thing — WireGuard carries nothing without a fresh handshake — yet its connections are all still in the table.
#[test]
fn a_device_that_left_walks_nowhere() {
    let world = walking_with(
        json!([
            link("192.168.216.3", "149.154.167.223"),
            link("192.168.216.3", "149.154.166.111"),
            link("192.168.216.4", "142.250.74.14"),
        ]),
        json!([]),
        json!([peer("192.168.216.3", "51m18s"), peer("192.168.216.4", "1m30s")]),
    );
    let traffic = world.traffic();
    assert_eq!(counts(&traffic), pairs(&[(TUNNEL, Roads::INTERNET, 1)]));
    assert_eq!(traffic.walkers(), ["192.168.216.4"]);
}

#[test]
fn nobody_walks_to_a_device_that_left_either() {
    let world =
        walking_with(json!([link("192.168.20.10", "192.168.216.3")]), json!([]), json!([peer("192.168.216.3", "51m18s")]));
    assert_eq!(counts(&world.traffic()), pairs(&[]));
}

/// Unknown is not gone. Only a known absence silences a connection.
#[test]
fn an_address_the_map_never_saw_still_walks() {
    let world =
        walking_with(json!([link("192.168.20.77", "142.250.74.14")]), json!([]), json!([peer("192.168.216.3", "51m18s")]));
    assert_eq!(counts(&world.traffic()), pairs(&[(LAB, Roads::INTERNET, 1)]));
}

#[test]
fn an_address_we_could_not_read_is_skipped() {
    let world = walking(json!([{"src-address": "почта", "dst-address": "192.168.88.200:443"}]));
    assert_eq!(counts(&world.traffic()), pairs(&[]));
}

#[test]
fn a_table_that_was_not_taken_is_said_out_loud() {
    let bare = S::snapshot(json!({"ip/address": [S::home()]}));
    let mut tables = bare.tables().clone();
    tables.shift_remove(Traffic::TABLE);
    let world = World::of(Snapshot::new(bare.taken(), tables, Map::new()));
    let traffic = world.traffic();
    assert_eq!(traffic.missing().map(Said::key), Some("traffic.not-taken"));
    assert_eq!(counts(&traffic), pairs(&[]));
}

/// A cart needs a rider: it carries the icon of whoever really walks the road.
#[test]
fn the_road_says_who_rides_it() {
    let world = walking(json!([
        link("192.168.20.10", "192.168.88.200"),
        link("192.168.20.10", "192.168.88.201"),
        link("192.168.20.11", "192.168.88.200"),
    ]));
    let rows = world.traffic().rows();
    let who = &rows.first().unwrap().who;
    assert_eq!(who.iter().map(|one| one.ip.as_str()).collect::<Vec<_>>(), ["192.168.20.10", "192.168.20.11"]);
    assert_eq!(who.iter().map(|one| one.count).collect::<Vec<_>>(), [2, 1]);
}

/// A cart's caption asks "what do you carry on this road": the answer is matched by the road's key, so the walk has to know it. Working the
/// castle out from the address a second time, in the page, would be the same answer at twice the price.
#[test]
fn a_walk_remembers_which_road_it_belongs_to() {
    let world = walking(json!([
        link("192.168.20.10", "192.168.88.1"),
        link("192.168.20.10", "192.168.88.200"),
        link("192.168.20.10", "8.8.8.8"),
    ]));
    let walks: BTreeMap<String, String> =
        world.traffic().walks("192.168.20.10").into_iter().map(|walk| (walk.to, walk.road)).collect();
    let expected = [("192.168.88.1", Roads::ROUTER), ("192.168.88.200", HOME), ("8.8.8.8", Roads::INTERNET)];
    assert_eq!(walks, expected.into_iter().map(|(to, road)| (to.to_string(), road.to_string())).collect());
}

/// The road ends where it started: the router saw it, so the details may show it.
#[test]
fn a_walk_inside_ones_own_castle_is_still_a_walk() {
    let world = walking(json!([link("192.168.88.10", "192.168.88.11")]));
    let roads: Vec<String> = world.traffic().walks("192.168.88.10").into_iter().map(|walk| walk.road).collect();
    assert_eq!(roads, [HOME]);
}

/// He looked the name up for somebody on this very network: the map only reads it back.
#[test]
fn a_walk_is_named_by_what_the_router_himself_resolved() {
    let world = walking_with(
        json!([link("192.168.88.10", "17.248.213.65")]),
        json!([cached("gateway.icloud.com", "17.248.213.65", "A")]),
        json!([]),
    );
    assert_eq!(names(&world.traffic().walks("192.168.88.10")), ["gateway.icloud.com"]);
}

/// A reader knows push.apple.com; use1-pp-st-vs-sc.push.apple.com only makes him squint.
#[test]
fn of_many_names_at_one_address_the_shortest_is_taken() {
    let world = walking_with(
        json!([link("192.168.88.10", "17.248.213.65")]),
        json!([cached("use1-pp-st-vs-sc.push.apple.com", "17.248.213.65", "A"), cached("push.apple.com", "17.248.213.65", "A")]),
        json!([]),
    );
    assert_eq!(world.traffic().names()["17.248.213.65"], "push.apple.com");
}

/// A CNAME holds a name in its data, not an address: taken for one it would name nobody.
#[test]
fn a_name_that_answers_with_another_name_is_no_address() {
    let world = walking_with(
        json!([link("192.168.88.10", "17.248.213.65")]),
        json!([cached("push.apple.com", "17.courier.apple.com.akadns.net.", "CNAME")]),
        json!([]),
    );
    assert!(world.traffic().names().is_empty());
}

/// A router that keeps no cache is not a fault: the map says the address and no more.
#[test]
fn without_the_cache_an_address_stays_a_number() {
    let taken = S::snapshot(json!({
        "ip/address": [S::home(), S::lab()], "interface/list/member": S::members(),
        "ip/firewall/connection": [link("192.168.88.10", "8.8.8.8")],
    }));
    let world = World::of(S::without(&taken, Memory::CACHE, json!({"key": "router.no-menu"})));
    let traffic = world.traffic();
    assert!(traffic.names().is_empty());
    let walks = traffic.walks("192.168.88.10");
    assert_eq!(names(&walks), [""]);
    assert_eq!(walks.first().map(|walk| &walk.called), Some(&Called::Unnamed));
}

/// 255.255.255.255 is not a place in the sea, and a cart sent there meets nobody.
#[test]
fn a_shout_to_everybody_is_no_journey() {
    assert_eq!(counts(&walking(json!([link("192.168.88.10", "255.255.255.255")])).traffic()), pairs(&[]));
}

/// 224.0.0.251 is mdns asking the whole yard at once — no castle stands at that address.
#[test]
fn a_shout_to_a_crowd_is_no_journey_either() {
    assert_eq!(counts(&walking(json!([link_by("192.168.88.10", "224.0.0.251", "udp")])).traffic()), pairs(&[]));
}

/// The router saw it, and next to the one who shouts it is worth reading. It only has no road: the walk is marked as belonging to nobody,
/// so no cart can pick it up.
#[test]
fn a_shout_is_still_a_walk_and_is_shown_as_one() {
    let world = walking(json!([link_by("192.168.88.10", "224.0.0.251", "udp")]));
    let walks: Vec<(String, String)> =
        world.traffic().walks("192.168.88.10").into_iter().map(|walk| (walk.to, walk.road)).collect();
    assert_eq!(walks, [("224.0.0.251".to_string(), Roads::SHOUT.to_string())]);
}

/// The shout must not swallow ordinary addresses on its way past.
#[test]
fn the_sea_is_still_the_sea() {
    let world = walking(json!([link("192.168.88.10", "223.255.255.255")]));
    assert_eq!(counts(&world.traffic()), pairs(&[(HOME, Roads::INTERNET, 1)]));
}

#[test]
fn the_busiest_road_comes_first() {
    let world = walking(json!([
        link("192.168.20.10", "192.168.88.200"),
        link("192.168.20.11", "192.168.88.200"),
        link("192.168.88.10", "8.8.8.8"),
    ]));
    assert_eq!(world.traffic().rows().iter().map(|row| row.count).collect::<Vec<_>>(), [2, 1]);
}

// --- what Rust reads its own way ------------------------------------------------------------------------------------------------------

/// The busiest road comes first even when it is met last: Python's case above meets it first, and would pass unsorted.
#[test]
fn the_busiest_road_comes_first_even_when_met_last() {
    let world = walking(json!([
        link("192.168.88.10", "8.8.8.8"),
        link("192.168.20.10", "192.168.88.200"),
        link("192.168.20.11", "192.168.88.200"),
    ]));
    let rows: Vec<(String, usize)> = world.traffic().rows().into_iter().map(|row| (row.source, row.count)).collect();
    assert_eq!(rows, [(LAB.to_string(), 2), (HOME.to_string(), 1)]);
}

/// Of two equally busy roads the one met first comes first, as Python's counter kept them: sorting by name would put Home first.
#[test]
fn equally_busy_roads_keep_the_order_they_were_met() {
    let world = walking(json!([link("192.168.20.10", "8.8.8.8"), link("192.168.88.10", "8.8.8.8")]));
    let rows: Vec<(String, String)> = world.traffic().rows().into_iter().map(|row| (row.source, row.target)).collect();
    let expected = [(LAB, Roads::INTERNET), (HOME, Roads::INTERNET)];
    assert_eq!(rows, expected.map(|(source, target)| (source.to_string(), target.to_string())));
}

/// Twelve walks an address, three riders a road; of equal counts, the smaller far end and the smaller address, as text.
#[test]
fn the_details_and_the_cart_stop_where_they_would_turn_into_a_bedsheet() {
    let far: Vec<Value> = (1..=13).map(|last| link("192.168.88.10", &format!("198.51.100.{last}"))).collect();
    let riders: Vec<Value> = (10..=14).map(|last| link(&format!("192.168.20.{last}"), "192.168.88.200")).collect();
    let world = walking(Value::Array(far.into_iter().chain(riders).collect()));
    let traffic = world.traffic();
    let walks: Vec<String> = traffic.walks("192.168.88.10").into_iter().map(|walk| walk.to).collect();
    assert_eq!(walks.len(), Traffic::WALKS);
    assert_eq!(walks.first().map(String::as_str), Some("198.51.100.1"));
    assert_eq!(walks.get(1).map(String::as_str), Some("198.51.100.10"));
    assert!(!walks.contains(&"198.51.100.9".to_string()), "the last as text is the one left out");
    let who: Vec<String> = traffic.who(LAB, HOME).into_iter().map(|one| one.ip).collect();
    assert_eq!(who, ["192.168.20.10", "192.168.20.11", "192.168.20.12"]);
}

/// The busiest walk comes first, whatever its address.
#[test]
fn the_most_frequent_walk_comes_first() {
    let world =
        walking(json!([link("192.168.88.10", "1.1.1.1"), link("192.168.88.10", "9.9.9.9"), link("192.168.88.10", "9.9.9.9"),]));
    let walks: Vec<(String, usize)> =
        world.traffic().walks("192.168.88.10").into_iter().map(|walk| (walk.to, walk.count)).collect();
    assert_eq!(walks, [("9.9.9.9".to_string(), 2), ("1.1.1.1".to_string(), 1)]);
}

/// The router writes the port as its own field when the address carries none, and an end under `orig-` when the plain one is not there.
#[test]
fn a_row_is_read_from_whichever_field_the_router_filled() {
    let taken = S::snapshot(json!({"ip/firewall/connection": [
        {"src-address": "192.168.40.101:5000", "dst-address": "192.168.20.20", "dst-port": "8100", "protocol": "tcp"},
        {"orig-src-address": "192.168.30.200:40000", "orig-dst-address": "52.94.236.248:443"},
        {"src-address": "", "orig-src-address": " 192.168.88.2 :1", "dst-address": "8.8.4.4", "orig-dst-port": "53"},
        {"src-address": "192.168.88.102:0", "dst-address": "8.8.4.4", "protocol": "icmp"},
    ]}));
    let rows = taken.rows(Traffic::TABLE).unwrap();
    let read: Vec<(String, String, String)> =
        rows.iter().map(|row| (Traffic::address(row, "src"), Traffic::address(row, "dst"), Traffic::port(row))).collect();
    let expected = [
        ("192.168.40.101", "192.168.20.20", "8100"),
        ("192.168.30.200", "52.94.236.248", "443"),
        ("192.168.88.2", "8.8.4.4", "53"),
        ("192.168.88.102", "8.8.4.4", ""),
    ];
    assert_eq!(read, expected.map(|(from, to, port)| (from.to_string(), to.to_string(), port.to_string())));
}

/// As Python 3.14's `ipaddress` asks it: an IPv4 multicast address in IPv6's clothes is still a shout; an address with spaces around it or
/// a zero in front is no address at all.
#[test]
fn a_shout_is_asked_by_its_range_as_python_asks_it() {
    for (address, shouted) in [
        ("255.255.255.255", true),
        ("224.0.0.251", true),
        ("239.255.255.250", true),
        ("ff02::1", true),
        ("::ffff:224.0.0.1", true),
        ("223.255.255.255", false),
        ("192.168.88.255", false),
        (" 224.0.0.1", false),
        ("224.0.0.01", false),
        ("", false),
    ] {
        assert_eq!(Traffic::shouted(address), shouted, "{address:?}");
    }
}

/// A name is now, remembered, or none; the router's answer now outranks what the map remembers.
#[test]
fn a_far_end_is_named_now_or_from_memory_or_not_at_all() {
    let world = walking_with(json!([]), json!([cached("now.example.com", "203.0.113.5", "A")]), json!([]))
        .remembering("then.example.com", "203.0.113.5")
        .remembering("far.example.com", "203.0.113.6");
    let traffic = world.traffic();
    assert_eq!(traffic.called("203.0.113.5"), Called::Now("now.example.com".into()));
    assert_eq!(traffic.called("203.0.113.6"), Called::Remembered("far.example.com".into()));
    assert_eq!(traffic.called("203.0.113.7"), Called::Unnamed);
}

/// A table the router could not give is said with his own reason, in the reader's language.
#[test]
fn a_table_the_router_refused_is_said_with_his_reason() {
    let why = json!({"key": "router.not-json", "parts": {"path": "ip/firewall/connection"}});
    let world = World::of(S::without(&S::snapshot(json!({})), Traffic::TABLE, why));
    let traffic = world.traffic();
    let english =
        Shelf::of([("en".to_string(), serde_json::from_str(include_str!("../../../web/lang/en.json")).unwrap())]).tongue("en");
    let said = traffic.missing().unwrap();
    assert_eq!(said.key(), "traffic.no-table");
    assert_eq!(
        english.tell(said),
        "the router gave no table of live connections: the router's answer to ip/firewall/connection is not JSON"
    );
}

/// A castle whose range cannot be read is a snapshot the map cannot read: no walk is counted against a hole.
#[test]
fn a_castle_the_map_cannot_read_is_a_refusal() {
    let world = walking(json!([link("192.168.88.10", "8.8.8.8")]));
    let mut network = world.network.clone();
    let broken = Segment { network: "192.168.88.0/24x".into(), ..network.segments.first().unwrap().clone() };
    network.segments.insert(0, broken);
    let refused = Traffic::of(&world.snapshot, &network, &world.memory).unwrap_err();
    assert!(refused.0.contains("192.168.88.0/24x"), "{}", refused.0);
}
