//! The tests of `spans`: those of tests/test_spans.py, case for case, then the edges of reading and saying, each value as python3.14
//! gives it.

use super::*;

fn guests() -> Space {
    Space::addresses("192.168.40.0/24").unwrap()
}

fn kids() -> Space {
    Space::addresses("192.168.40.107-192.168.40.108").unwrap()
}

fn address(octets: [u8; 4]) -> u32 {
    u32::from_be_bytes(octets)
}

// --- ReadingTest ------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_forms_a_rule_uses() {
    assert_eq!(Space::addresses("192.168.88.200").unwrap().size(), 1);
    assert_eq!(Space::addresses("192.168.20.0/24").unwrap().size(), 256);
    assert_eq!(Space::addresses("192.168.40.107-192.168.40.108").unwrap().size(), 2);
    assert_eq!(Space::addresses("192.168.88.10,192.168.88.20").unwrap().size(), 2);
}

#[test]
fn no_port_means_any_port() {
    assert_eq!(Space::ports("").unwrap().size(), u64::from(Space::PORT_HIGH) + 1);
    assert_eq!(Space::ports("8100-8199").unwrap().size(), 100);
    assert_eq!(Space::ports("25565,25566").unwrap().ports_text(), "25565-25566");
}

/// `!192.168.88.0/24` the router reads as "everything but" — and so do we.
#[test]
fn a_condition_can_be_turned_inside_out() {
    let rest = Space::addresses("!192.168.88.0/24").unwrap();
    assert!(!rest.contains(address([192, 168, 88, 7])));
    assert!(rest.contains(address([192, 168, 20, 7])));
    assert_eq!(Space::ports("!445").unwrap().size(), u64::from(Space::PORT_HIGH));
}

#[test]
fn what_we_do_not_understand_we_say_so() {
    for text in ["почта", "192.168.88.300", "192.168.88.0/33"] {
        assert!(Space::addresses(text).is_err(), "{text}");
    }
    for text in ["много", "70000", "445,"] {
        assert!(Space::ports(text).is_err(), "{text}");
    }
}

// --- CountingTest -----------------------------------------------------------------------------------------------------------------------

#[test]
fn what_is_left_after_taking_a_piece_out() {
    let (guests, kids) = (guests(), kids());
    let rest = &guests - &kids;
    assert_eq!(rest.size(), 254);
    assert_eq!((&rest & &kids).size(), 0);
    assert_eq!(&rest | &kids, guests);
}

#[test]
fn pieces_cover_the_whole_and_never_straddle_a_bound() {
    let (guests, kids) = (guests(), kids());
    let pieces = guests.split(&kids.bounds());
    let mut whole = Space::default();
    for piece in &pieces {
        whole = &whole | piece;
        assert!([0, piece.size()].contains(&(piece & &kids).size()), "a piece is cut by a rule's bound");
    }
    assert_eq!(whole, guests);
}

#[test]
fn a_space_without_rules_stays_one_piece() {
    assert_eq!(guests().split(&BTreeSet::new()), vec![guests()]);
}

// --- SayingTest -------------------------------------------------------------------------------------------------------------------------

#[test]
fn a_range_that_is_a_network_is_called_a_network() {
    assert_eq!(Space::addresses("192.168.20.0/24").unwrap().address_text(), "192.168.20.0/24");
    assert_eq!(Space::addresses("192.168.88.200").unwrap().address_text(), "192.168.88.200");
    assert_eq!(Space::addresses("192.168.40.107-192.168.40.108").unwrap().address_text(), "192.168.40.107-192.168.40.108");
}

/// These are codes, not words: which language says them is decided much later.
#[test]
fn nothing_is_called_nothing() {
    assert_eq!(Space::default().address_text(), Space::NOBODY);
    assert_eq!(Space::default().ports_text(), Space::NO_PORTS);
    assert_eq!(Space::ports("").unwrap().ports_text(), Space::ANY_PORT);
}

// --- the edges, as python3.14 reads and says them ---------------------------------------------------------------------------------------

fn why(read: fn(&str) -> Result<Space, Unclear>, text: &str) -> Said {
    read(text).unwrap_err().said
}

#[test]
fn what_is_not_understood_is_named_with_the_part_that_was_not() {
    let said = |key: &str, text: &str| Said::of(key).with("text", text);
    for (text, reason) in [
        ("почта", said("span.not-address", "почта")),
        ("192.168.88.300", said("span.not-address", "192.168.88.300")),
        ("192.168.88.0/33", said("span.not-network", "192.168.88.0/33")),
        ("1.2.3.4, !5.6.7.8", said("span.negated", "1.2.3.4, !5.6.7.8")),
        ("192.168.40.107 - 192.168.40.300", said("span.not-address", " 192.168.40.300")),
        ("", said("span.empty-part", "")),
        ("!", said("span.empty-part", "")),
        ("192.168.88.1-", said("span.not-address", "")),
        ("192.168.88.1-192.168.88.2-192.168.88.3", said("span.not-address", "192.168.88.2-192.168.88.3")),
        ("fd00::/8", said("span.not-network", "fd00::/8")),
        ("::ffff:192.168.1.5", said("span.not-address", "::ffff:192.168.1.5")),
        ("192.168.88.0/24/8", said("span.not-network", "192.168.88.0/24/8")),
        ("192.168.1.10-192.168.1.5", Said::of("span.backwards").with("low", "3232235786").with("high", "3232235781")),
    ] {
        assert_eq!(why(Space::addresses, text), reason, "{text:?}");
    }
    for (text, reason) in [
        ("много", said("span.not-port", "много")),
        ("70000", said("span.port-out-of-range", "70000")),
        ("65536", said("span.port-out-of-range", "65536")),
        ("445,", said("span.empty-part", "445,")),
        ("22,!23", said("span.negated", "22,!23")),
        ("1--5", said("span.port-out-of-range", "-5")),
        ("-0", said("span.not-port", "")),
        ("10-5", Said::of("span.backwards").with("low", "10").with("high", "5")),
        ("1--0", Said::of("span.backwards").with("low", "1").with("high", "0")),
    ] {
        assert_eq!(why(Space::ports, text), reason, "{text:?}");
    }
    assert_eq!(
        Space::of([(5, 9), (7, 3), (4, 2)]).unwrap_err().to_string(),
        "span.backwards",
        "the error says its key, as Python's did"
    );
}

#[test]
fn a_condition_reads_in_every_form_python_reads() {
    let spans = |text: &str| Space::addresses(text).unwrap().spans().to_vec();
    let home = vec![(3232258048, 3232258303)];
    for text in ["!!192.168.88.0/24", "192.168.88.0/255.255.255.0", "192.168.88.5/24"] {
        assert_eq!(spans(text), home, "{text}");
    }
    assert_eq!(spans("10.0.0.0/0.0.0.255"), [(167772160, 167772415)]);
    assert_eq!(spans(" 192.168.88.1 , 192.168.88.2"), [(3232258049, 3232258050)], "neighbours join into one run");
    assert_eq!(spans("0.0.0.0/0"), [(0, Space::ADDRESS_HIGH)]);
    let ports = |text: &str| Space::ports(text).unwrap().spans().to_vec();
    for (text, read) in [
        ("8100-", vec![(8100, 8100)]),
        ("!", vec![]),
        ("+445", vec![(445, 445)]),
        ("4_45", vec![(445, 445)]),
        ("\u{664}\u{664}\u{665}", vec![(445, 445)]),
        ("1-+5", vec![(1, 5)]),
        (" 22 ", vec![(22, 22)]),
        ("! 22", vec![(0, 21), (23, 65535)]),
        ("0", vec![(0, 0)]),
        ("65535", vec![(65535, 65535)]),
        ("22, 80-81", vec![(22, 22), (80, 81)]),
    ] {
        assert_eq!(ports(text), read, "{text:?}");
    }
}

#[test]
fn a_network_is_named_from_a_slash_24_up_and_runs_stand_in_order() {
    for (text, said) in [
        ("192.168.20.10-192.168.20.11", "192.168.20.10-192.168.20.11"),
        ("192.168.20.0/23", "192.168.20.0/23"),
        ("192.168.20.0-192.168.21.255", "192.168.20.0/23"),
        ("192.168.20.0-192.168.20.127", "192.168.20.0-192.168.20.127"),
        ("10.0.0.0/8", "10.0.0.0/8"),
        ("!192.168.88.0/24", "0.0.0.0-192.168.87.255, 192.168.89.0-255.255.255.255"),
        (
            "192.168.88.200,192.168.20.0/24,192.168.40.107-192.168.40.108",
            "192.168.20.0/24, 192.168.40.107-192.168.40.108, 192.168.88.200",
        ),
    ] {
        assert_eq!(Space::addresses(text).unwrap().address_text(), said, "{text}");
    }
    assert_eq!(Space::whole(Space::ADDRESS_HIGH).address_text(), "0.0.0.0/0");
    assert_eq!(Space::ports("22, 80-81,443").unwrap().ports_text(), "22, 80-81, 443");
    assert_eq!(Space::ports("!22").unwrap().ports_text(), "0-21, 23-65535");
}

#[test]
fn the_mark_after_the_last_address_cuts_nothing() {
    let whole = Space::whole(Space::ADDRESS_HIGH);
    assert_eq!(whole.bounds(), BTreeSet::from([0, 1 << 32]));
    assert_eq!(whole.split(&whole.bounds()), vec![whole.clone()]);
    assert_eq!(whole.size(), 1 << 32);
}

#[test]
fn it_is_shown_as_python_showed_it() {
    assert_eq!(format!("{:?}", Space::addresses("192.168.20.0/24").unwrap()), "Space([(3232240640, 3232240895)])");
}

#[test]
fn overlapping_is_what_both_hold() {
    let (guests, kids) = (guests(), kids());
    assert!(guests.overlaps(&kids) && kids.overlaps(&guests));
    assert!(!(&guests - &kids).overlaps(&kids));
    assert!(!Space::default().overlaps(&guests));
}
