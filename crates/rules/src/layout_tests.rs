//! The layout's checks, ported from `tests/test_layout.py` (`CheckingTest`); its reading and writing are `files::layout_file`'s.

use super::*;
use serde_json::json;

fn refused(result: Result<impl fmt::Debug, LayoutError>) -> Said {
    result.unwrap_err().said
}

#[test]
fn a_place_is_two_numbers() {
    assert_eq!(Layout::checked(&json!({"router": [10, 20.25]})).unwrap(), [("router".to_string(), Spot { x: 10.0, y: 20.2 })]);
}

/// The ends were renamed into codes; a layout written before that still means the same.
#[test]
fn a_place_named_by_an_older_map_keeps_its_spot() {
    assert_eq!(
        Layout::checked(&json!({"\u{440}\u{43e}\u{443}\u{442}\u{435}\u{440}": [10, 20]})).unwrap(),
        [("router".to_string(), Spot { x: 10.0, y: 20.0 })]
    );
}

#[test]
fn what_is_not_a_place_is_refused() {
    for (places, key) in [
        (json!([]), "layout.want-places"),
        (json!({"": [1, 2]}), "layout.odd-place-name"),
        (json!({"a": [1]}), "layout.want-xy"),
        (json!({"a": "10,20"}), "layout.want-xy"),
        (json!({"a": [1, true]}), "layout.not-a-number"),
        (json!({"a": [1, "2"]}), "layout.not-a-number"),
        (json!({"a": [0, 99999]}), "layout.off-the-edge"),
        (json!({"a".repeat(200): [1, 2]}), "layout.odd-place-name"),
    ] {
        assert_eq!(refused(Layout::checked(&places)).key(), key, "{places}");
    }
}

#[test]
fn a_crowd_of_places_is_refused() {
    let places: Map<String, Value> = (0..501).map(|number| (number.to_string(), json!([1, 2]))).collect();
    assert_eq!(refused(Layout::checked(&Value::Object(places))).key(), "layout.too-many-places");
}

#[test]
fn a_strange_name_is_quoted_and_the_first_number_is_checked_whole_before_the_second() {
    assert_eq!(refused(Layout::checked(&json!({"": [1, 2]}))), Said::of("layout.odd-place-name").with("name", "''"));
    assert_eq!(refused(Layout::checked(&json!({"a": [99999, "x"]}))).key(), "layout.off-the-edge");
    assert_eq!(refused(Layout::checked(&json!({"a": [null, 1]}))).key(), "layout.not-a-number");
}

#[test]
fn a_name_met_twice_keeps_its_first_place_and_its_last_spot_and_a_spot_is_kept_to_a_tenth() {
    let places =
        Layout::checked(&json!({"\u{440}\u{43e}\u{443}\u{442}\u{435}\u{440}": [1, 2], "router": [3, 4], "a": [0.15, -0.04]}));
    let places = places.unwrap();
    assert_eq!(places, [("router".to_string(), Spot { x: 3.0, y: 4.0 }), ("a".to_string(), Spot { x: 0.1, y: -0.0 })]);
}

#[test]
fn a_yard_keeps_what_was_chosen_for_it_in_one_order_and_an_old_sort_by_its_code() {
    let looks = Layout::checked_looks(&json!({"main": {"columns": 0, "sort": "kind", "folded": false}, "guests": {}})).unwrap();
    assert_eq!(looks, [("main".to_string(), Look { folded: Some(false), sort: Some("kind".into()), columns: Some(0) })]);
    let old = Layout::checked_looks(&json!({"main": {"sort": "\u{43f}\u{43e} \u{438}\u{43c}\u{435}\u{43d}\u{438}"}})).unwrap();
    assert_eq!(old, [("main".to_string(), Look { sort: Some("name".into()), ..Look::default() })]);
}

#[test]
fn what_is_no_look_is_refused() {
    let crowd: Map<String, Value> = (0..65).map(|number| (number.to_string(), json!({"folded": true}))).collect();
    for (looks, key) in [
        (json!({"main": {"folded": 1}}), "layout.folded-yes-no"),
        (json!({"main": {"sort": "by colour"}}), "layout.no-such-sort"),
        (json!({"main": {"sort": null}}), "layout.no-such-sort"),
        (json!({"main": {"columns": 9}}), "layout.columns-range"),
        (json!({"main": {"columns": 3.0}}), "layout.columns-range"),
        (json!({"main": {"columns": true}}), "layout.columns-range"),
        (json!({"main": []}), "layout.want-look"),
        (json!({"": {"folded": true}}), "layout.odd-castle-name"),
        (json!([]), "layout.want-looks"),
        (Value::Object(crowd), "layout.too-many-castles"),
    ] {
        assert_eq!(refused(Layout::checked_looks(&looks)).key(), key, "{looks}");
    }
}

#[test]
fn the_size_is_the_usual_one_or_two_sensible_numbers_kept_whole() {
    for size in [json!([]), json!(null), json!(0), json!(""), json!({})] {
        assert_eq!(Layout::checked_field(&size).unwrap(), None, "{size}");
    }
    assert_eq!(Layout::checked_field(&json!([700, 500])).unwrap(), Some([700, 500]));
    assert_eq!(Layout::checked_field(&json!([700.5, 501.5])).unwrap(), Some([700, 502]));
    assert_eq!(
        refused(Layout::checked_field(&json!([700, 2601]))),
        Said::of("layout.size-range").with("least", "500").with("most", "2600")
    );
    for (size, key) in [
        (json!([3600.4, 2600]), "layout.size-range"),
        (json!([699, 500]), "layout.size-range"),
        (json!([700]), "layout.want-size"),
        (json!("ab"), "layout.want-size"),
        (json!({"a": 1}), "layout.want-size"),
        (json!([true, 500]), "layout.size-numbers"),
        (json!([700, "500"]), "layout.size-numbers"),
    ] {
        assert_eq!(refused(Layout::checked_field(&size)).key(), key, "{size}");
    }
}

#[test]
fn a_file_with_parts_left_out_reads_and_one_with_looks_of_null_does_not() {
    let read = Layout::from_payload(&json!({"places": {"a": [1, 2]}, "field": null})).unwrap();
    assert_eq!(read, Layout::new(vec![("a".to_string(), Spot { x: 1.0, y: 2.0 })], vec![], None));
    assert_eq!(Layout::from_payload(&json!({})).unwrap(), Layout::default());
    assert_eq!(refused(Layout::from_payload(&json!({"places": {}, "looks": null}))).key(), "layout.want-looks");
    assert_eq!(refused(Layout::from_payload(&json!([1, 2]))).key(), "layout.want-places");
}

#[test]
fn the_payload_is_what_the_file_and_the_page_hold() {
    let layout = Layout::new(
        Layout::checked(&json!({"\u{437}\u{430}\u{43c}\u{43e}\u{43a}": [1.5, 2.5], "router": [-4000, 0.04]})).unwrap(),
        Layout::checked_looks(&json!({"main": {"columns": 2, "folded": true}})).unwrap(),
        Layout::checked_field(&json!([1024.5, 768])).unwrap(),
    );
    assert_eq!(
        crate::JsonForm::TEXT.indented(1).write(&layout.payload()),
        "{\n \"places\": {\n  \"замок\": [\n   1.5,\n   2.5\n  ],\n  \"router\": [\n   -4000.0,\n   0.0\n  ]\n },\n \"looks\": {\n  \"main\": \
         {\n   \"folded\": true,\n   \"columns\": 2\n  }\n },\n \"field\": [\n  1024,\n  768\n ]\n}"
    );
    assert_eq!(Layout::default().payload(), json!({"places": {}, "looks": {}, "field": []}));
    assert_eq!(Layout::from_payload(&layout.payload()).unwrap(), layout);
}

#[test]
fn a_refusal_names_its_phrase() {
    assert_eq!(LayoutError::unreadable("broken").said, Said::of("layout.unreadable").with("why", "broken"));
    assert_eq!(LayoutError::unreadable("broken").to_string(), "layout.unreadable");
}
