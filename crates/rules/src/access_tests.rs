//! The doorman's rules: `lan_map/access.py`, and the cases of `tests/test_server.py` about who may look and who may move that need no HTTP.
//! Every request of that test site comes through its proxy, 127.0.0.1, with `X-Forwarded-For` naming the device.

use super::*;
use crate::tongue::Shelf;

const HOME: &str = "192.168.88.10";
const GUEST: &str = "192.168.40.7";
const ROUTER_ADDRESS: &str = "192.168.88.1";
const PROXY: &str = "127.0.0.1";

fn net(text: &str) -> Network {
    Network::parse(text).unwrap()
}

fn nets(texts: &[&str]) -> Vec<Network> {
    texts.iter().map(|text| net(text)).collect()
}

/// The test site's doorman: home moves things, the router's own address does not.
fn doorman(proxies: &[&str]) -> Doorman {
    Doorman::new(nets(&["192.168.88.0/24"]), nets(&["192.168.88.1/32"]), nets(proxies))
}

/// Who the test site shows the map to: home and the guest network.
fn show() -> Vec<Network> {
    nets(&["192.168.88.0/24", "192.168.20.0/24"])
}

fn shelf() -> Shelf {
    Shelf::of([
        ("en".to_string(), serde_json::from_str(include_str!("../../../web/lang/en.json")).unwrap()),
        ("ru".to_string(), serde_json::from_str(include_str!("../../../web/lang/ru.json")).unwrap()),
    ])
}

fn told(verdict: &Verdict, code: &str) -> String {
    shelf().tongue(code).tell(verdict.reason().unwrap())
}

fn address(text: &str) -> Address {
    Address::parse(text).unwrap()
}

#[test]
fn a_guest_is_not_shown_the_map() {
    let verdict = doorman(&["127.0.0.0/8"]).may_see(PROXY, Some(GUEST), &show());
    assert!(!verdict.allowed());
    assert!(told(&verdict, "en").contains(GUEST));
    assert_eq!(
        told(&verdict, "en"),
        "you may look at the map from the networks 192.168.88.0/24, 192.168.20.0/24, and this is 192.168.40.7"
    );
    assert_eq!(told(&verdict, "ru"), "смотреть карту можно из сетей 192.168.88.0/24, 192.168.20.0/24, а это 192.168.40.7");
}

#[test]
fn the_lab_may_look_but_not_move() {
    let doorman = doorman(&["127.0.0.0/8"]);
    assert!(doorman.may_see(PROXY, Some(ROUTER_ADDRESS), &show()).allowed());
    let moving = doorman.may_move(PROXY, Some(ROUTER_ADDRESS));
    assert!(!moving.allowed());
    assert!(told(&moving, "en").contains(ROUTER_ADDRESS));
    assert_eq!(
        told(&moving, "en"),
        "from 192.168.88.1 you may not move things on the map",
        "denied, though its network may move"
    );
}

#[test]
fn home_moves_things() {
    let doorman = doorman(&["127.0.0.0/8"]);
    let moving = doorman.may_move(PROXY, Some(HOME));
    assert!(moving.allowed() && moving.reason().is_none());
    assert_eq!(moving.address(), Some(address(HOME)));
    assert!(doorman.may_see(PROXY, Some(HOME), &show()).allowed());
}

#[test]
fn a_guest_cannot_repaint_the_map_nor_open_it_to_everyone() {
    let moving = doorman(&["127.0.0.0/8"]).may_move(PROXY, Some(GUEST));
    assert!(!moving.allowed());
    assert_eq!(told(&moving, "en"), "you may move things on the map from the networks 192.168.88.0/24, and this is 192.168.40.7");
}

#[test]
fn from_a_network_that_may_not_move_things_a_device_may_still_look() {
    let doorman = doorman(&["127.0.0.0/8"]);
    assert!(doorman.may_see(PROXY, Some("192.168.20.10"), &show()).allowed());
    let moving = doorman.may_move(PROXY, Some("192.168.20.10"));
    assert!(!moving.allowed());
    assert!(told(&moving, "en").contains("192.168.20.10"));
}

#[test]
fn a_stranger_cannot_call_himself_home() {
    // A proxy appends X-Forwarded-For. From anyone who is not a proxy it is just words.
    let verdict = doorman(&[]).may_see(PROXY, Some(HOME), &show());
    assert!(!verdict.allowed());
    assert!(told(&verdict, "en").contains("127.0.0.1"));
    assert_eq!(verdict.address(), Some(address("127.0.0.1")));
}

#[test]
fn the_list_of_watchers_is_the_one_handed_in_now() {
    let (doorman, home_only) = (doorman(&["127.0.0.0/8"]), nets(&["192.168.88.0/24"]));
    assert!(doorman.may_see(PROXY, Some("192.168.20.7"), &show()).allowed());
    assert!(!doorman.may_see(PROXY, Some("192.168.20.7"), &home_only).allowed());
    assert!(doorman.may_see(PROXY, Some(HOME), &home_only).allowed());
}

#[test]
fn an_empty_list_lets_nobody_in_and_says_it_is_empty() {
    // The doorman of the tests that never ask for the door: `Doorman((), (), (), ())`.
    let doorman = Doorman::new(vec![], vec![], vec![]);
    let verdict = doorman.may_see(HOME, None, &[]);
    assert_eq!(told(&verdict, "en"), "you may look at the map from the networks (the list is empty), and this is 192.168.88.10");
    assert_eq!(told(&verdict, "ru"), "смотреть карту можно из сетей (список пуст), а это 192.168.88.10");
    assert!(!doorman.may_move(HOME, None).allowed());
}

#[test]
fn a_device_with_no_address_is_turned_away_and_named_by_none() {
    let verdict = doorman(&["127.0.0.0/8"]).may_see("nonsense", None, &show());
    assert_eq!((verdict.allowed(), verdict.address()), (false, None));
    assert_eq!(verdict.reason(), Some(&Said::of("door.no-address")));
    assert_eq!(
        verdict.payload(&shelf().tongue("en")),
        json!({"allowed": false, "address": null, "reason": "could not work out the device's address"})
    );
    let forged = doorman(&["127.0.0.0/8"]).may_move(PROXY, Some("home, sweet home"));
    assert_eq!((forged.allowed(), forged.address()), (false, None), "the proxy named nobody it could be");
}

#[test]
fn the_payload_tells_the_reason_in_the_readers_language_and_a_yes_has_none() {
    let doorman = doorman(&["127.0.0.0/8"]);
    let yes = doorman.may_move(PROXY, Some(HOME));
    assert_eq!(yes.payload(&shelf().tongue("ru")), json!({"allowed": true, "address": HOME, "reason": ""}));
    let no = doorman.may_move(PROXY, Some(ROUTER_ADDRESS));
    assert_eq!(
        no.payload(&shelf().tongue("ru")),
        json!({"allowed": false, "address": ROUTER_ADDRESS, "reason": "с адреса 192.168.88.1 двигать вещи на карте нельзя"})
    );
}

#[test]
fn the_reason_waits_for_a_language_with_its_parts_named() {
    let verdict = doorman(&["127.0.0.0/8"]).may_see(PROXY, Some(GUEST), &show());
    assert_eq!(
        verdict.reason().unwrap().payload(),
        json!({"key": "door.wrong-network", "parts": {
            "address": GUEST, "what": {"key": "door.look", "parts": {}}, "where": "192.168.88.0/24, 192.168.20.0/24"}})
    );
}

#[test]
fn a_trusted_proxy_speaks_through_the_last_entry_alone() {
    let doorman = doorman(&["127.0.0.0/8"]);
    assert_eq!(doorman.address(PROXY, Some("10.6.6.6, 192.168.30.102")), Some(address("192.168.30.102")));
    assert_eq!(
        doorman.address(PROXY, Some("192.168.88.10,  192.168.40.7 ")),
        Some(address(GUEST)),
        "what the client wrote is not him"
    );
    assert_eq!(
        doorman.address(PROXY, Some("\u{1c}192.168.88.10\u{a0}")),
        Some(address(HOME)),
        "spaces as Python's strip takes them"
    );
}

#[test]
fn an_untrusted_peer_is_itself_whatever_it_forwards() {
    assert_eq!(doorman(&["127.0.0.0/8"]).address("192.168.10.100", Some("192.168.30.102")), Some(address("192.168.10.100")));
}

#[test]
fn no_forwarding_and_an_empty_header_mean_the_peer() {
    let doorman = doorman(&["127.0.0.0/8"]);
    assert_eq!(doorman.address(PROXY, None), Some(address(PROXY)));
    assert_eq!(doorman.address(PROXY, Some("")), Some(address(PROXY)));
}

#[test]
fn garbage_is_unknown_not_guessed() {
    let doorman = doorman(&["127.0.0.0/8"]);
    assert_eq!(doorman.address(PROXY, Some("not-an-address")), None);
    assert_eq!(doorman.address(PROXY, Some("192.168.40.7,")), None, "the last entry is empty");
    assert_eq!(doorman.address("nonsense", None), None);
    assert_eq!(doorman.address("nonsense", Some(HOME)), None, "a peer with no address is no proxy");
    assert_eq!(doorman.address("192.168.088.10", None), None, "leading zeros are refused, as ipaddress refuses them");
}

#[test]
fn an_ipv4_mapped_address_is_the_ipv4_one() {
    let doorman = doorman(&["127.0.0.0/8"]);
    assert_eq!(doorman.address("::ffff:192.168.88.105", None), Some(address("192.168.88.105")));
    assert_eq!(
        doorman.address("::ffff:127.0.0.1", Some("10.0.0.1")),
        Some(address("10.0.0.1")),
        "mapped, it is the proxy it maps to"
    );
    assert!(doorman.may_move("::ffff:192.168.88.10", None).allowed());
}

#[test]
fn an_ipv6_scope_is_read_and_dropped() {
    let doorman = doorman(&["127.0.0.0/8"]);
    assert_eq!(doorman.address("fe80::1%eth0", None), Some(address("fe80::1")));
    assert_eq!(doorman.address("::ffff:192.168.88.10%eth0", None), Some(address(HOME)));
    for text in ["192.168.88.10%eth0", "fe80::1%", "fe80::1%a%b", "fe80::1 %eth0"] {
        assert_eq!(doorman.address(text, None), None, "{text}");
    }
}

#[test]
fn an_ipv6_device_lies_in_no_ipv4_network() {
    let verdict = doorman(&["127.0.0.0/8"]).may_see(PROXY, Some("fd00::5"), &show());
    assert!(!verdict.allowed());
    assert_eq!(verdict.address(), Some(address("fd00::5")));
    assert!(doorman(&["127.0.0.0/8"]).may_see(PROXY, Some("fd00::5"), &nets(&["fd00::/8"])).allowed());
}
