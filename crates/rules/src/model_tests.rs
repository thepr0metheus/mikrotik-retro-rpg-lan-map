//! The tests of the network's picture: tests/test_model.py, case for case.

use super::*;
use crate::samples::Samples as S;
use serde_json::{Value, json};

fn net(tables: Value) -> Network {
    Network::of(&S::snapshot(tables), &Atlas::empty()).unwrap()
}

fn net_with(tables: Value, atlas: Value) -> Network {
    Network::of(&S::snapshot(tables), &Atlas::from_payload(&atlas).unwrap()).unwrap()
}

fn ips(device: &Device) -> Vec<&str> {
    device.seats.iter().map(|seat| seat.ip.as_str()).collect()
}

#[test]
fn a_castle_per_network_and_the_private_one_outside_is_a_yard_not_ours() {
    let net = net(json!({
        "ip/address": [S::home(), S::address("192.168.0.2/24", "ether5", "192.168.0.0", "true")],
        "interface/list/member": [{"list": "WAN", "interface": "ether5"}, {"list": "LAN", "interface": "bridge_main"}],
    }));
    let keys: Vec<(&str, bool)> = net.segments.iter().map(|segment| (segment.key.as_str(), segment.outside)).collect();
    assert_eq!(keys, [("bridge_main", false), ("ether5", true)]);
    assert_eq!(net.segments[0].lists, ["LAN"]);
    let beyond = &net.segments[1];
    assert_eq!((beyond.network.as_str(), beyond.gateway.as_str(), beyond.temporary), ("192.168.0.0/24", "192.168.0.2", false));
}

#[test]
fn vlan_and_a_castle_that_appears_with_the_vpn() {
    let net = net(json!({
        "ip/address": [S::lab(), S::address("192.168.216.1/24", "back-to-home-vpn", "192.168.216.0", "true")],
        "interface/vlan": [{"name": "vlan20_lab", "vlan-id": "20", "interface": "bridge_main"}],
    }));
    assert_eq!((net.segments[0].vlan, net.segments[0].temporary), (Some(20), false));
    assert_eq!((net.segments[1].vlan, net.segments[1].temporary), (None, true));
}

#[test]
fn the_atlas_names_castles_but_invents_nothing() {
    let tables = json!({"ip/address": [S::home()]});
    let plain = net(tables.clone()).segments.remove(0);
    let named = net_with(tables, json!({"segments": {"bridge_main": {"title": "Home", "trusted": true}}})).segments.remove(0);
    assert_eq!((plain.title.as_str(), plain.trusted), ("bridge_main", false));
    assert_eq!((named.title.as_str(), named.trusted), ("Home", true));
}

#[test]
fn a_device_is_found_by_lease_and_by_arp() {
    let net = net(json!({
        "ip/address": [S::home()], "ip/dhcp-server": S::servers(),
        "ip/dhcp-server/lease": [S::lease("192.168.88.10", "home", "AA:BB:CC:00:00:01", "ноутбук")],
        "ip/arp": [{"address": "192.168.88.20", "interface": "bridge_main", "mac-address": "AA:BB:CC:00:00:02", "complete": "true"}],
    }));
    let mut names: Vec<&str> = net.devices.iter().map(|device| device.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["", "ноутбук"]);
    assert!(net.devices.iter().all(Device::online));
}

#[test]
fn one_name_in_two_castles_is_one_device() {
    let net = net(json!({
        "ip/address": [S::home(), S::lab()], "ip/dhcp-server": S::servers(),
        "ip/dhcp-server/lease": [S::lease("192.168.88.200", "home", "AA:BB:CC:00:00:10", "nas"),
                                 S::lease("192.168.20.30", "lab", "AA:BB:CC:00:00:11", "nas")],
    }));
    assert_eq!(net.devices.len(), 1);
    assert!(net.devices[0].in_two_castles());
    let mut seats = ips(&net.devices[0]);
    seats.sort_unstable();
    assert_eq!(seats, ["192.168.20.30", "192.168.88.200"]);
}

#[test]
fn the_same_name_twice_in_one_castle_is_two_devices() {
    let net = net(json!({
        "ip/address": [S::home(), S::lab()], "ip/dhcp-server": S::servers(),
        "ip/dhcp-server/lease": [S::lease("192.168.88.60", "home", "AA:BB:CC:00:00:20", "iPhone"),
                                 S::lease("192.168.88.61", "home", "AA:BB:CC:00:00:21", "iPhone"),
                                 S::lease("192.168.20.61", "lab", "AA:BB:CC:00:00:22", "iPhone")],
    }));
    assert_eq!(net.devices.len(), 3);
    assert!(!net.devices.iter().any(Device::in_two_castles));
}

#[test]
fn an_old_lease_is_not_a_second_home() {
    let net = net(json!({
        "ip/address": [S::home(), S::lab()], "ip/dhcp-server": S::servers(),
        "ip/dhcp-server/lease": [S::lease_with("192.168.88.3", "home", "AA:BB:CC:00:00:30", "телефон", json!({"status": "waiting"})),
                                 S::lease("192.168.20.3", "lab", "AA:BB:CC:00:00:31", "телефон")],
    }));
    let device = &net.devices[0];
    assert_eq!(device.segments().len(), 2);
    assert_eq!(device.homes(), ["vlan20_lab"]);
    assert!(!device.in_two_castles());
}

#[test]
fn a_stale_arp_record_is_not_a_second_home() {
    let net = net(json!({
        "ip/address": [S::home(), S::lab()], "ip/dhcp-server": S::servers(),
        "ip/dhcp-server/lease": [S::lease("192.168.20.40", "lab", "AA:BB:CC:00:00:60", "home assistant")],
        "ip/arp": [{"address": "192.168.88.8", "interface": "bridge_main", "status": "stale", "mac-address": "AA:BB:CC:00:00:60", "complete": "true"}],
    }));
    assert_eq!(net.devices[0].homes(), ["vlan20_lab"]);
    assert!(!net.devices[0].in_two_castles());
}

#[test]
fn a_stale_record_alone_is_not_proof_that_the_device_is_here() {
    let net = net(json!({
        "ip/address": [S::home()],
        "ip/arp": [{"address": "192.168.88.30", "interface": "bridge_main", "status": "stale", "mac-address": "AA:BB:CC:00:00:61", "complete": "true"}],
    }));
    assert!(!net.devices[0].online());
}

#[test]
fn the_wifi_list_vouches_for_a_stale_record() {
    let net = net(json!({
        "ip/address": [S::home()],
        "ip/arp": [{"address": "192.168.88.30", "interface": "bridge_main", "status": "stale", "mac-address": "AA:BB:CC:00:00:61", "complete": "true"}],
        "interface/wifi/registration-table": [{"mac-address": "AA:BB:CC:00:00:61"}],
    }));
    assert!(net.devices[0].online());
}

#[test]
fn a_place_remembers_when_it_was_last_seen() {
    let net = net(json!({
        "ip/address": [S::home()], "ip/dhcp-server": S::servers(),
        "ip/dhcp-server/lease": [S::lease_with("192.168.88.11", "home", "AA:BB:CC:00:00:70", "ноутбук", json!({"status": "waiting", "last-seen": "3h20m"}))],
    }));
    let seat = &net.devices[0].seats[0];
    assert!(!seat.online);
    assert_eq!(seat.last, "3h20m");
}

#[test]
fn an_unanswered_arp_record_is_not_a_dweller() {
    let net = net(json!({
        "ip/address": [S::home()],
        "ip/arp": [{"address": "192.168.88.40", "interface": "bridge_main", "status": "failed"},
                   {"address": "192.168.88.41", "interface": "bridge_main", "status": "reachable", "mac-address": "AA:BB:CC:00:00:80", "complete": "true"}],
    }));
    let seats: Vec<&str> = net.devices.iter().flat_map(ips).collect();
    assert_eq!(seats, ["192.168.88.41"]);
}

#[test]
fn the_atlas_gives_a_name_and_a_kind() {
    let tables = json!({"ip/address": [S::lab()], "ip/dhcp-server": S::servers(),
                        "ip/dhcp-server/lease": [S::lease("192.168.20.20", "lab", "AA:BB:CC:00:00:40", "")]});
    let device =
        net_with(tables.clone(), json!({"devices": {"192.168.20.20": {"name": "box", "kind": "server"}}})).devices.remove(0);
    assert_eq!((device.name.as_str(), device.kind.as_str()), ("box", "server"));
    assert_eq!(net(tables).devices[0].name, "");
}

#[test]
fn the_atlas_can_join_two_addresses_by_hand() {
    let tables = json!({"ip/address": [S::home(), S::lab()], "ip/dhcp-server": S::servers(),
                        "ip/dhcp-server/lease": [S::lease("192.168.88.7", "home", "AA:BB:CC:00:00:50", ""),
                                                 S::lease("192.168.20.7", "lab", "AA:BB:CC:00:00:51", "")]});
    assert_eq!(net(tables.clone()).devices.len(), 2);
    let joined = net_with(tables, json!({"same": [["192.168.88.7", "192.168.20.7"]]})).devices;
    assert_eq!(joined.len(), 1);
    assert!(joined[0].in_two_castles());
}

#[test]
fn a_missing_wifi_table_is_said_out_loud() {
    let bare = S::snapshot(json!({"ip/address": [S::home()]}));
    let without = S::without(&bare, "interface/wifi/registration-table", json!("the router did not answer"));
    let net = Network::of(&without, &Atlas::empty()).unwrap();
    assert!(net.puzzles.iter().any(|puzzle| puzzle.key() == "puzzle.no-wifi"));
}

fn wan() -> Value {
    json!([{"list": "WAN", "interface": "ether5"}, {"list": "LAN", "interface": "bridge_main"}])
}

#[test]
fn a_private_network_behind_the_gate_is_seen() {
    let net = net(json!({
        "ip/address": [S::home(), S::address("192.168.0.2/24", "ether5", "192.168.0.0", "true")],
        "interface/list/member": wan(),
        "ip/arp": [{"address": "192.168.0.1", "interface": "ether5", "status": "reachable", "mac-address": "02:00:00:00:01:01", "complete": "true"}],
        "ip/route": [{"dst-address": "0.0.0.0/0", "gateway": "192.168.0.1"}],
    }));
    let post = net.outpost.unwrap();
    assert_eq!((post.network.as_str(), post.ours.as_str(), post.gate.as_str()), ("192.168.0.0/24", "192.168.0.2", "192.168.0.1"));
    assert_eq!(post.neighbours, [("192.168.0.1".to_string(), "02:00:00:00:01:01".to_string())]);
}

#[test]
fn the_neighbour_behind_a_private_gate_lives_in_the_yard_beyond_it() {
    let net = net(json!({
        "ip/address": [S::home(), S::address("192.168.0.2/24", "ether5", "192.168.0.0", "true")],
        "interface/list/member": wan(),
        "ip/arp": [{"address": "192.168.0.1", "interface": "ether5", "status": "reachable", "mac-address": "02:00:00:00:01:01", "complete": "true"}],
    }));
    let devices: Vec<(&str, Vec<String>)> = net.devices.iter().map(|device| (device.key.as_str(), device.homes())).collect();
    assert_eq!(devices, [("02:00:00:00:01:01", vec!["ether5".to_string()])]);
    assert!(net.puzzles.is_empty());
}

#[test]
fn a_real_internet_address_means_there_is_no_outpost() {
    let net = net(json!({
        "ip/address": [S::home(), S::address("95.24.13.7/24", "ether5", "95.24.13.0", "true")],
        "interface/list/member": wan(),
        "ip/arp": [{"address": "95.24.13.1", "interface": "ether5", "status": "reachable", "mac-address": "02:00:00:00:01:02", "complete": "true"}],
    }));
    assert!(net.outpost.is_none());
    assert_eq!(net.segments.iter().map(|segment| segment.key.as_str()).collect::<Vec<_>>(), ["bridge_main"]);
    assert!(net.devices.is_empty() && net.puzzles.is_empty());
}

#[test]
fn without_a_route_table_we_do_not_name_the_gate() {
    let net = net(json!({
        "ip/address": [S::home(), S::address("192.168.0.2/24", "ether5", "192.168.0.0", "true")],
        "interface/list/member": wan(),
    }));
    assert_eq!(net.outpost.unwrap().gate, "");
}

fn real() -> Network {
    Network::of(&S::fixture(), &Atlas::empty()).unwrap()
}

#[test]
fn five_castles_one_with_the_vpn_and_the_yard_beyond_the_gate() {
    let net = real();
    assert_eq!(net.segments.len(), 6);
    let outside: Vec<&str> =
        net.segments.iter().filter(|segment| segment.outside).map(|segment| segment.network.as_str()).collect();
    assert_eq!(outside, ["192.168.0.0/24"]);
    let vpn: Vec<&Segment> = net.segments.iter().filter(|segment| segment.temporary).collect();
    assert_eq!(vpn.iter().map(|segment| segment.network.as_str()).collect::<Vec<_>>(), ["192.168.216.0/24"]);
    assert!(vpn[0].lists.iter().any(|list| list == "LAN"));
}

#[test]
fn only_the_nas_lives_in_two_castles() {
    let net = real();
    let doubles: Vec<&Device> = net.devices.iter().filter(|device| device.in_two_castles()).collect();
    assert_eq!(doubles.len(), 1);
    let mut homes = doubles[0].homes();
    homes.sort();
    assert_eq!(homes, ["bridge_main", "vlan20_lab"]);
}

#[test]
fn nothing_is_left_unexplained() {
    assert!(real().puzzles.is_empty());
}

#[test]
fn devices_without_a_name_are_counted_not_invented() {
    assert_eq!(real().devices.iter().filter(|device| device.name.is_empty()).count(), 13);
}

fn vpn_net(peers: Value) -> Network {
    net(
        json!({"ip/address": [S::home(), S::address("192.168.216.1/24", "wg", "192.168.216.0", "true")], "interface/wireguard/peers": peers}),
    )
}

fn peer(fields: Value) -> Value {
    let mut row =
        json!({"interface": "wg", "allowed-address": "192.168.216.3/32", "comment": "wg iPhone", "last-handshake": "00:00:16"});
    for (field, value) in fields.as_object().unwrap() {
        row[field] = value.clone();
    }
    row
}

#[test]
fn a_peer_is_a_device_in_the_network_of_its_own_address() {
    let devices = vpn_net(json!([peer(json!({}))])).devices;
    assert_eq!(devices.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["iPhone"]);
    let seat = &devices[0].seats[0];
    assert_eq!(
        (seat.ip.as_str(), seat.segment.as_str(), seat.online, seat.seen.clone()),
        ("192.168.216.3", "wg", true, vec![Seen::Peer])
    );
}

#[test]
fn a_peer_with_no_name_of_its_own_is_left_nameless() {
    assert_eq!(vpn_net(json!([peer(json!({"comment": "wg"}))])).devices[0].name, "");
}

#[test]
fn a_peer_that_has_gone_quiet_is_not_online() {
    let seat = vpn_net(json!([peer(json!({"last-handshake": "01:00:00"}))])).devices.remove(0).seats.remove(0);
    assert!(!seat.online);
    assert_eq!(seat.last, "1h");
}

#[test]
fn a_peer_that_never_shook_hands_is_not_online_and_says_nothing() {
    let seat = vpn_net(json!([peer(json!({"last-handshake": ""}))])).devices.remove(0).seats.remove(0);
    assert!(!seat.online);
    assert_eq!(seat.last, "");
}

#[test]
fn a_peer_allowed_a_whole_network_is_nobody_in_particular() {
    assert!(vpn_net(json!([peer(json!({"allowed-address": "192.168.220.0/24"}))])).devices.is_empty());
}

#[test]
fn a_disabled_peer_is_not_there() {
    assert!(vpn_net(json!([peer(json!({"disabled": "true"}))])).devices.is_empty());
}

#[test]
fn without_the_menu_the_map_says_nothing_about_peers() {
    let taken = S::snapshot(json!({"ip/address": [S::home()]}));
    let without = S::without(&taken, "interface/wireguard/peers", json!({"key": "router.no-menu"}));
    assert!(Network::of(&without, &Atlas::empty()).unwrap().devices.is_empty());
}

fn netmap_rule(fields: Value) -> Value {
    let mut rule = json!({"chain": "srcnat", "action": "netmap", "in-interface": "wg", "to-addresses": "192.168.100.0/24", "out-interface": "!wg"});
    for (field, value) in fields.as_object().unwrap() {
        if value.is_null() {
            rule.as_object_mut().unwrap().shift_remove(field);
        } else {
            rule[field] = value.clone();
        }
    }
    rule
}

fn netmapped(rules: Value) -> Network {
    net(json!({
        "ip/address": [S::home(), S::address("192.168.216.1/24", "wg", "192.168.216.0", "true"), S::address("192.168.100.1/24", "vlan100", "192.168.100.0", "false")],
        "interface/wireguard/peers": [{"interface": "wg", "allowed-address": "192.168.216.3/32", "comment": "wg iPhone", "last-handshake": "00:00:16"}],
        "ip/firewall/nat": rules,
    }))
}

#[test]
fn a_netmapped_device_stands_in_both_networks() {
    let device = netmapped(json!([netmap_rule(json!({}))])).devices.remove(0);
    let seats: Vec<(&str, &str, Vec<Seen>)> =
        device.seats.iter().map(|seat| (seat.ip.as_str(), seat.segment.as_str(), seat.seen.clone())).collect();
    assert_eq!(seats, [("192.168.216.3", "wg", vec![Seen::Peer]), ("192.168.100.3", "vlan100", vec![Seen::Netmap])]);
    assert!(device.in_two_castles());
}

#[test]
fn without_the_rule_it_stands_in_one_and_a_rule_that_does_not_fit_shows_nothing() {
    for rules in [
        json!([]),
        json!([netmap_rule(json!({"disabled": "true"}))]),
        json!([netmap_rule(json!({"in-interface": "bridge_main"}))]),
        json!([netmap_rule(json!({"in-interface": null, "in-interface-list": "SEGMENTS"}))]),
        json!([netmap_rule(json!({"to-addresses": "192.168.100.0/25"}))]),
    ] {
        assert_eq!(ips(&netmapped(rules.clone()).devices[0]), ["192.168.216.3"], "{rules}");
    }
}

#[test]
fn a_broken_table_is_a_refusal_not_a_picture_with_a_hole() {
    let broken = S::snapshot(json!({"ip/address": [{"interface": "bridge_main"}]}));
    assert!(Network::of(&broken, &Atlas::empty()).is_err());
}

#[test]
fn a_stale_record_the_wifi_vouches_for_is_still_no_second_home_when_the_device_lives_elsewhere() {
    // The air says the MAC is here, but the router last met it in Home long ago, and a lease puts it firmly in the lab now: the Home
    // seat is a memory of a move, not a second home.
    let net = net(json!({
        "ip/address": [S::home(), S::lab()], "ip/dhcp-server": S::servers(),
        "ip/dhcp-server/lease": [S::lease("192.168.20.40", "lab", "AA:BB:CC:00:00:60", "home assistant")],
        "ip/arp": [{"address": "192.168.88.8", "interface": "bridge_main", "status": "stale", "mac-address": "AA:BB:CC:00:00:60", "complete": "true"}],
        "interface/wifi/registration-table": [{"mac-address": "AA:BB:CC:00:00:60"}],
    }));
    assert_eq!(net.devices[0].homes(), ["vlan20_lab"]);
    let home = net.devices[0].seats.iter().find(|seat| seat.segment == "bridge_main").unwrap();
    assert!(!home.online);
}
