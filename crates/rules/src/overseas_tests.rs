//! Who is at the far end of a walk out of the island, from `tests/test_overseas.py`: each case with its values.

use super::*;
use crate::json_form::JsonForm;
use serde_json::json;
use std::collections::BTreeSet;

fn sea() -> Overseas {
    Overseas::new()
}

fn network(text: &str) -> Network {
    Network::parse(text).unwrap()
}

// --- by name ---------------------------------------------------------------------------------

#[test]
fn a_house_owns_everything_under_its_domain() {
    assert_eq!(sea().by_name("rr2.sn-h5bupjvh-ucnr.googlevideo.com"), Some("YouTube"));
    assert_eq!(sea().by_name("imap.gmail.com"), Some("Gmail"));
}

/// He stores a resolved name as "17.courier2-push-apple.com.akadns.net." — with the dot.
#[test]
fn the_root_dot_the_router_writes_is_no_obstacle() {
    assert_eq!(sea().by_name("17.courier2-push-apple.com.akadns.net."), Some("Akamai"));
}

/// googlevideo.com is not under google.com, but the order must not decide this anyway.
#[test]
fn the_longest_ending_wins() {
    assert_eq!(sea().by_name("something.youtube.com"), Some("YouTube"));
    assert_eq!(sea().by_name("www.googleapis.com"), Some("Google"));
}

#[test]
fn a_name_nobody_claims_is_left_alone() {
    for stranger in ["router.lan", "example.org", "", "...", "com"] {
        assert_eq!(sea().by_name(stranger), None, "{stranger}");
    }
}

/// notgoogle.com ends with the same letters and belongs to somebody else entirely.
#[test]
fn a_house_next_door_is_not_this_house() {
    assert_eq!(sea().by_name("notgoogle.com"), None);
}

// --- by block --------------------------------------------------------------------------------

#[test]
fn an_address_is_read_by_the_water_it_floats_in() {
    assert_eq!(sea().by_block("17.57.146.22"), Some("Apple"));
    assert_eq!(sea().by_block("142.251.151.6"), Some("Google"));
    assert_eq!(sea().by_block("149.154.167.41"), Some("Telegram"));
}

#[test]
fn water_nobody_owns_stays_water() {
    for stranger in ["213.157.200.141", "192.168.88.10", "not an address", ""] {
        assert_eq!(sea().by_block(stranger), None, "{stranger}");
    }
}

/// 8.8.8.8/32 sits inside nobody here, but the order is what keeps it that way.
#[test]
fn the_narrowest_block_answers_first() {
    let widths: Vec<u8> = sea().waters().iter().map(|(block, _)| block.prefix()).collect();
    let mut sorted = widths.clone();
    sorted.sort_by(|one, other| other.cmp(one));
    assert_eq!(widths, sorted);
}

// --- whose -----------------------------------------------------------------------------------

/// That cache stands in the provider's own network, and it is still YouTube.
#[test]
fn a_name_beats_the_water() {
    assert_eq!(
        sea().whose("rr2.sn-h5bupjvh-ucnr.googlevideo.com", "213.157.200.141", false).payload(),
        json!({"house": "YouTube", "guessed": false, "by": "name"})
    );
}

#[test]
fn without_a_name_the_water_is_all_there_is_and_it_is_a_guess() {
    assert_eq!(sea().whose("", "142.251.151.6", false).payload(), json!({"house": "Google", "guessed": true, "by": "block"}));
}

#[test]
fn nobody_is_nobody() {
    let whose = sea().whose("", "213.157.200.141", false);
    assert_eq!(whose, Whose { house: None, guessed: true, by: None });
    assert_eq!(JsonForm::TEXT.write(&whose.payload()), r#"{"house": "", "guessed": true, "by": ""}"#);
}

/// The router gave that name to this address before; the address may have moved on.
#[test]
fn a_remembered_name_names_the_house_but_only_as_a_guess() {
    assert_eq!(
        sea().whose("rr2.sn-h5bupjvh-ucnr.googlevideo.com", "142.251.151.6", true).payload(),
        json!({"house": "YouTube", "guessed": true, "by": "memory"})
    );
}

/// The page then shows the name itself: `by` tells it the house came from the block.
#[test]
fn a_remembered_name_nobody_claims_leaves_the_house_to_the_water() {
    assert_eq!(
        sea().whose("http-intake.logs.us5.datadoghq.com", "142.251.151.6", true).payload(),
        json!({"house": "Google", "guessed": true, "by": "block"})
    );
}

// --- the table itself ------------------------------------------------------------------------

/// One name, one answer: two would make the answer depend on the order of the list.
#[test]
fn no_ending_belongs_to_two_houses() {
    let endings: Vec<&str> = House::ALL.iter().flat_map(|house| house.names.iter().copied()).collect();
    assert_eq!(endings.len(), endings.iter().collect::<BTreeSet<_>>().len());
}

/// Each block is written as the network it is, as `ip_network` would have refused it otherwise; none is written twice.
#[test]
fn no_block_is_written_twice() {
    let blocks: Vec<&str> = House::ALL.iter().flat_map(|house| house.blocks.iter().copied()).collect();
    for block in &blocks {
        assert_eq!(network(block).to_string(), *block);
    }
    assert_eq!(blocks.len(), blocks.iter().map(|block| network(block)).collect::<BTreeSet<_>>().len());
    assert_eq!(sea().waters().len(), blocks.len());
}

#[test]
fn every_house_is_known_by_something() {
    for house in House::ALL {
        assert!(!house.name.is_empty());
        assert!(!house.names.is_empty() || !house.blocks.is_empty(), "{}", house.name);
    }
}

/// A block covering a private range would name our own castles after a stranger.
#[test]
fn no_house_claims_the_water_at_home() {
    let home = [network("192.168.0.0/16"), network("10.0.0.0/8"), network("172.16.0.0/12")];
    let overlaps = |one: &Network, other: &Network| {
        one.contains(&Address::from(other.first())) || other.contains(&Address::from(one.first()))
    };
    for (block, name) in sea().waters() {
        assert!(!home.iter().any(|ours| overlaps(block, ours)), "{name} {block}");
    }
}

// --- the domain ------------------------------------------------------------------------------
// A name without a house is grouped by the domain somebody registered.

#[test]
fn the_last_two_labels_make_the_domain() {
    assert_eq!(Overseas::domain("http-intake.logs.us5.datadoghq.com."), "datadoghq.com");
}

#[test]
fn a_country_s_shared_second_level_takes_a_third_label() {
    assert_eq!(Overseas::domain("www.bbc.co.uk"), "bbc.co.uk");
}

#[test]
fn a_short_name_is_its_own_domain() {
    assert_eq!(Overseas::domain("featureassets.org"), "featureassets.org");
}

// --- the five asked for ----------------------------------------------------------------------

#[test]
fn they_are_all_there() {
    for (name, under) in [
        ("Pinterest", "www.pinterest.com"),
        ("AliExpress", "ae01.alicdn.com"),
        ("Ozon", "cdn1.ozone.ru"),
        ("Wildberries", "basket-12.wbbasket.ru"),
        ("X (Twitter)", "api.twitter.com"),
    ] {
        assert_eq!(sea().by_name(under), Some(name), "{name}");
    }
}
