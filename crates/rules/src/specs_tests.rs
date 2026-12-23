//! Cards of characteristics: what a device is made of, as somebody wrote it down. Ported from `tests/test_specs.py`; the file's own
//! test is `files::specs_file`'s.

use super::*;
use crate::tongue::{Shelf, Tongue};
use serde_json::json;

const NOW: &str = "2026-10-10T18:00:00+00:00";
const LATER: &str = "2026-11-03T14:00:00+00:00";
const MAC: &str = "02:00:00:00:00:3E";
const IP: &str = "192.168.20.10";

fn tongue(code: &str) -> Tongue {
    let book = |text: &str| -> Value { serde_json::from_str(text).unwrap() };
    Shelf::of([
        ("en".to_string(), book(include_str!("../../../web/lang/en.json"))),
        ("ru".to_string(), book(include_str!("../../../web/lang/ru.json"))),
    ])
    .tongue(code)
}

fn fields(fields: Value) -> Map<String, Value> {
    fields.as_object().unwrap().clone()
}

fn specs(cards: Value) -> Specs {
    Specs::from_payload(&json!({"devices": cards})).unwrap()
}

fn written(specs: &Specs, keys: &[&str], sent: Value, by: &str, now: &str) -> Specs {
    specs.with_card(keys, &fields(sent), &json!(by), now).unwrap()
}

fn card(specs: &Specs, key: &str) -> Value {
    Value::Object(specs.found(&[key]).unwrap().1.clone())
}

fn device(key: &str, name: &str, ips: &[&str], online: bool) -> Holder {
    Holder {
        key: key.into(),
        name: name.into(),
        kind: "mac-mini".into(),
        addresses: ips.iter().map(|ip| ip.to_string()).collect(),
        online,
    }
}

/// An atlas that knows the names of these keys.
struct Atlas(Vec<(&'static str, &'static str)>);

impl KnownDevices for Atlas {
    fn device(&self, key: &str) -> Known {
        let name = self.0.iter().find(|(have, _)| *have == key).map(|(_, name)| name.to_string());
        Known { name: name.unwrap_or_default(), kind: String::new() }
    }
}

fn keys(value: &Value) -> Vec<&str> {
    value.as_object().unwrap().keys().map(String::as_str).collect()
}

#[test]
fn lines_sent_are_set_empty_ones_wiped_and_the_rest_kept() {
    let first = written(&Specs::default(), &[MAC, IP], json!({"os": "macOS", "cores": 8, "ram_gb": 16}), "claude", NOW);
    let second = written(&first, &[MAC, IP], json!({"os": "", "os_version": "15.1"}), "", NOW);
    assert_eq!(
        card(&second, MAC),
        json!({
            "os_version": "15.1", "cores": 8, "ram_gb": 16,
            "stamps": {"os_version": {"updated": NOW}, "cores": {"updated": NOW, "by": "claude"},
                       "ram_gb": {"updated": NOW, "by": "claude"}},
            "updated": NOW})
    );
}

#[test]
fn the_card_keeps_the_order_of_its_lines_and_says_who_and_when() {
    let sent = json!({"ram_gb": 16, "model": "Mac mini", "cpu": "Apple M1"});
    let card = card(&written(&Specs::default(), &[MAC], sent, "hermes", NOW), MAC);
    assert_eq!(keys(&card), ["model", "cpu", "ram_gb", "stamps", "updated", "by"]);
    assert_eq!(keys(&card["stamps"]), ["model", "cpu", "ram_gb"]);
    assert_eq!((&card["updated"], &card["by"]), (&json!(NOW), &json!("hermes")));
}

#[test]
fn a_card_written_by_address_moves_to_the_mac_once_the_router_knows_it() {
    let by_address = written(&Specs::default(), &[IP], json!({"os": "macOS"}), "", NOW);
    let moved = written(&by_address, &[MAC, IP], json!({"cores": 8}), "", NOW);
    let kept: Vec<&str> = moved.cards().iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(kept, [MAC]);
    assert_eq!(card(&moved, MAC)["os"], json!("macOS"));
}

/// A line sent again is dated anew though its value is the same: that is how it is checked again. A line not sent keeps its date; a
/// line wiped loses it.
#[test]
fn each_line_says_when_it_was_last_written_and_by_whom() {
    let first = written(&Specs::default(), &[MAC], json!({"os": "macOS", "cpu": "Apple M1", "notes": "x"}), "hermes", NOW);
    let card = card(&written(&first, &[MAC], json!({"cpu": "Apple M1", "notes": ""}), "claude", LATER), MAC);
    assert_eq!(card["stamps"], json!({"os": {"updated": NOW, "by": "hermes"}, "cpu": {"updated": LATER, "by": "claude"}}));
    assert_eq!((&card["updated"], &card["by"]), (&json!(LATER), &json!("claude")));
}

#[test]
fn a_line_written_before_lines_had_dates_has_none_until_it_is_written_again() {
    let old = specs(json!({MAC: {"os": "macOS", "cpu": "Apple M1", "updated": NOW, "by": "hermes"}}));
    let card = card(&written(&old, &[MAC], json!({"cpu": "Apple M2"}), "claude", LATER), MAC);
    assert_eq!(card["stamps"], json!({"cpu": {"updated": LATER, "by": "claude"}}));
    assert_eq!(card["os"], json!("macOS"));
}

/// Model, slot and wear: an agent was refused at forty characters and moved them to notes.
#[test]
fn a_disk_or_an_adapter_may_be_told_in_a_long_line() {
    let words = "SSD NVMe Samsung 980, M.2_1 on the processor's lanes, PCIe 3.0 x4, 84 % life left";
    let sent = json!({"disks": [{"size_gb": 500, "type": words}], "nics": [{"mbps": 2500, "model": words}]});
    let card = card(&written(&Specs::default(), &[MAC], sent, "", NOW), MAC);
    assert_eq!((&card["disks"][0]["type"], &card["nics"][0]["model"]), (&json!(words), &json!(words)));
}

#[test]
fn a_card_left_with_no_lines_is_dropped() {
    let written = written(&Specs::default(), &[MAC], json!({"os": "macOS"}), "", NOW);
    assert!(written.with_card(&[MAC], &fields(json!({"os": null})), &json!(""), NOW).unwrap().cards().is_empty());
}

#[test]
fn numbers_and_sizes_are_kept_as_numbers() {
    let sent = json!({"ram_gb": 15.5, "disks": [{"size_gb": 512.0, "type": " SSD   NVMe "}]});
    let card = card(&written(&Specs::default(), &[MAC], sent, "", NOW), MAC);
    assert_eq!((&card["ram_gb"], &card["disks"]), (&json!(15.5), &json!([{"size_gb": 512, "type": "SSD NVMe"}])));
}

#[test]
fn the_board_the_clocks_the_modules_and_the_network_adapters_are_lines_of_their_own() {
    let sent = json!({"board": "ASUS  PRIME B650", "cpu_ghz": 5.4, "ram_mhz": 5600, "ram_modules": 2,
                      "nics": [{"mbps": 2500.0, "model": " Intel  I226-V "}, {"mbps": 1000}]});
    let card = card(&written(&Specs::default(), &[MAC], sent.clone(), "", NOW), MAC);
    let kept: Map<String, Value> = keys(&sent).into_iter().map(|key| (key.to_string(), card[key].clone())).collect();
    assert_eq!(
        Value::Object(kept),
        json!({"board": "ASUS PRIME B650", "cpu_ghz": 5.4, "ram_mhz": 5600, "ram_modules": 2,
               "nics": [{"mbps": 2500, "model": "Intel I226-V"}, {"mbps": 1000}]})
    );
}

#[test]
fn a_list_line_is_described_with_its_row_for_whoever_builds_a_form() {
    let described: Vec<Value> = Specs::described();
    let line = |key: &str| described.iter().find(|one| one["key"] == key).unwrap().clone();
    assert_eq!(
        line("nics")["row"],
        json!({"number": "mbps", "most": 1_000_000, "text": "model", "text_most": 120, "units": [["mbps", 1], ["gbps", 1000]]})
    );
    assert!(line("cpu").get("row").is_none());
    assert_eq!(line("notes"), json!({"key": "notes", "kind": "long", "most": 2000}));
}

#[test]
fn whatever_has_no_place_on_a_card_is_refused_rather_than_dropped() {
    let refused = [
        json!({"colour": "red"}), // no such line
        json!({"cores": "8"}),
        json!({"cores": true}),
        json!({"cores": 0}),
        json!({"cores": 1.5}),
        json!({"ram_gb": -1}),
        json!({"ram_gb": 70000}),
        json!({"ram_gb": "16"}),
        json!({"os": "x".repeat(61)}),
        json!({"os": 7}),
        json!({"disks": [{"size_gb": 0}]}),
        json!({"disks": [{"type": "SSD"}]}),
        json!({"disks": [{"size_gb": 1, "speed": 3}]}),
        json!({"disks": vec![json!({"size_gb": 1}); 17]}),
        json!({"disks": "512 GB"}),
        json!({"cpu_ghz": 0}),
        json!({"cpu_ghz": 11}),
        json!({"ram_mhz": 5600.5}),
        json!({"ram_modules": 0}),
        json!({"board": "x".repeat(121)}),
        json!({"nics": [{"mbps": 0}]}),
        json!({"nics": [{"model": "Intel I226-V"}]}),
        json!({"nics": [{"mbps": 1000, "type": "x"}]}),
        json!({"nics": [{"mbps": true}]}),
        json!({"nics": [{"mbps": 1000, "model": "x".repeat(121)}]}),
        json!({"nics": {"mbps": 1000}}),
        json!({"disks": [{"size_gb": 1, "type": "x".repeat(121)}]}),
    ];
    for sent in refused {
        assert!(Specs::default().with_card(&[MAC], &fields(sent.clone()), &json!(""), NOW).is_err(), "{sent}");
    }
    assert!(Specs::default().with_card(&[MAC], &fields(json!({"os": "macOS"})), &json!("x".repeat(61)), NOW).is_err());
}

/// The phrase of each refusal and what fills it, as the Python map said them.
#[test]
fn a_refusal_says_which_line_and_how_much_it_may_hold() {
    let refused = |sent: Value, by: Value| Specs::default().with_card(&[MAC], &fields(sent), &by, NOW).unwrap_err().said;
    let all = Specs::keys().join(", ");
    for (sent, said) in [
        (
            json!({"colour": "red", "zebra": 1, "os": 7}),
            Said::of("refuse.specs-unknown-field").with("field", "colour").with("fields", all),
        ),
        (json!({"os": 7, "cores": 0}), Said::of("refuse.specs-text").with("field", "os").with("most", "60")),
        (json!({"cores": "8"}), Said::of("refuse.specs-count").with("field", "cores").with("most", "1024")),
        (json!({"ram_gb": 70000}), Said::of("refuse.specs-number").with("field", "ram_gb").with("most", "65536")),
        (
            json!({"disks": [{"size_gb": 0}]}),
            Said::of("refuse.specs-disks").with("most", "16").with("number_most", "1000000").with("text_most", "120"),
        ),
        (
            json!({"nics": [{"mbps": 1000, "type": "x"}]}),
            Said::of("refuse.specs-nics").with("most", "16").with("number_most", "1000000").with("text_most", "120"),
        ),
        (json!({"notes": 5}), Said::of("refuse.specs-text").with("field", "notes").with("most", "2000")),
    ] {
        assert_eq!(refused(sent, json!("")), said);
    }
    assert_eq!(refused(json!({"os": "x"}), json!(5)), Said::of("refuse.specs-by").with("most", "60"));
}

#[test]
fn a_value_is_kept_as_the_python_map_kept_it() {
    let sent = json!({"notes": "  one  \n\n two \t\n", "ram_gb": 0.0004, "cpu_ghz": 2.0005, "os": "   ",
                      "disks": [{"size_gb": 512, "type": 0}, {"size_gb": 1.5, "type": null}, {"size_gb": 2, "type": "  "}]});
    let clean: Map<String, Value> = Specs::clean(&fields(sent))
        .unwrap()
        .into_iter()
        .map(|(line, value)| (line.key.to_string(), value.unwrap_or(Value::Null)))
        .collect();
    assert_eq!(keys(&Value::Object(clean.clone())), ["notes", "ram_gb", "cpu_ghz", "os", "disks"]);
    assert_eq!(
        Value::Object(clean),
        json!({"notes": "one\n\n two", "ram_gb": 0, "cpu_ghz": 2.001, "os": null,
               "disks": [{"size_gb": 512}, {"size_gb": 1.5}, {"size_gb": 2}]})
    );
    assert_eq!(Specs::signed(&json!("  her\tmes ")).unwrap(), "her mes");
    assert_eq!(Specs::signed(&json!(null)).unwrap(), "");
}

#[test]
fn a_card_with_no_device_to_go_to_is_refused() {
    let refused = Specs::default().with_card(&[], &fields(json!({"os": "macOS"})), &json!(""), NOW).unwrap_err();
    assert_eq!(refused.said.key(), "refuse.want-device");
}

const CARD: &str = r#"{"model": "Mac mini (M1, 2020)", "os": "macOS", "os_version": "15.1", "arch": "arm64",
    "cpu": "Apple M1", "cpu_ghz": 3.2, "cores": 8, "threads": 8, "ram_gb": 16, "ram_type": "LPDDR4X",
    "ram_mhz": 4266, "disks": [{"size_gb": 512, "type": "SSD"}, {"size_gb": 4000, "type": "HDD"}],
    "nics": [{"mbps": 2500, "model": "Intel I226-V"}, {"mbps": 100}],
    "gpu": "Apple M1, 8 cores", "stamps": {"cpu": {"updated": "2026-11-03T14:00:00+00:00", "by": "claude"}},
    "updated": "2026-11-03T14:00:00+00:00", "by": "claude"}"#;

fn telling() -> Card {
    serde_json::from_str(CARD).unwrap()
}

fn table<T>(pairs: &[(&'static str, T)], payload: impl Fn(&T) -> Value) -> Value {
    Value::Object(pairs.iter().map(|(key, value)| ((*key).to_string(), payload(value))).collect())
}

/// A cell of the table each: one fact in one cell, a list line a row of words each.
#[test]
fn a_card_is_told_a_cell_for_each_line_in_its_order_and_signed() {
    let (card, en) = (telling(), tongue("en"));
    let cells = CardText::new(&card, &en).cells();
    assert_eq!(
        table(&cells, Told::payload),
        json!({
            "model": "Mac mini (M1, 2020)", "os": "macOS", "os_version": "15.1", "arch": "arm64",
            "cpu": "Apple M1", "cpu_ghz": "3.2", "cores": "8", "threads": "8", "ram_gb": "16",
            "ram_type": "LPDDR4X", "ram_mhz": "4266", "gpu": "Apple M1, 8 cores",
            "disks": ["512 GB SSD", "4 TB HDD"], "nics": ["2.5 Gbit/s Intel I226-V", "100 Mbit/s"],
            "written": "2026-11-03 14:00 UTC, claude"})
    );
    let order: Vec<&str> = cells.iter().map(|(key, _)| *key).collect();
    let python = [
        "model",
        "os",
        "os_version",
        "arch",
        "cpu",
        "cpu_ghz",
        "cores",
        "threads",
        "ram_gb",
        "ram_type",
        "ram_mhz",
        "gpu",
        "disks",
        "nics",
        "written",
    ];
    assert_eq!(order, python);
}

#[test]
fn each_line_has_its_day_and_a_line_with_no_date_says_so() {
    let (card, en) = (telling(), tongue("en"));
    let told = CardText::new(&card, &en);
    let dates = table(&told.dates(), Dated::payload);
    assert_eq!(dates["cpu"], json!({"day": "2026-11-03", "told": "2026-11-03 14:00 UTC, claude"}));
    assert_eq!(dates["model"], json!({"day": "no date", "told": ""}));
    assert!(dates.get("board").is_none());
    let mut dated = keys(&dates);
    let mut cells: Vec<&str> = told.cells().iter().map(|(key, _)| *key).filter(|key| *key != "written").collect();
    dated.sort_unstable();
    cells.sort_unstable();
    assert_eq!(dated, cells);
}

#[test]
fn the_details_tell_a_card_as_two_columns_in_the_readers_language() {
    let (card, ru) = (telling(), tongue("ru"));
    let rows: Vec<Value> = CardText::new(&card, &ru).rows().iter().map(Labelled::payload).collect();
    let row = |key: &str| rows.iter().find(|row| row["key"] == key).unwrap().clone();
    assert_eq!(
        row("model"),
        json!({"key": "model", "label": "Модель", "value": "Mac mini (M1, 2020)", "day": "без даты", "told": ""})
    );
    assert_eq!((&row("cpu")["label"], &row("cpu")["day"]), (&json!("Процессор"), &json!("2026-11-03")));
    assert_eq!(row("nics")["value"], json!(["2.5 Гбит/с Intel I226-V", "100 Мбит/с"]));
    assert_eq!(
        row("written"),
        json!({"key": "written", "label": "Записано", "value": "2026-11-03 14:00 UTC, claude", "day": "", "told": ""})
    );
    assert_eq!(rows.last().unwrap()["key"], json!("written"));
}

#[test]
fn a_number_is_told_in_the_largest_unit_it_reaches() {
    let (card, en) = (Card::new(), tongue("en"));
    let told = CardText::new(&card, &en);
    let cases = [
        (999.0, Specs::BYTES, "999 GB"),
        (1000.0, Specs::BYTES, "1 TB"),
        (7680.0, Specs::BYTES, "7.68 TB"),
        (0.5, Specs::BYTES, "0.5 GB"),
        (100.0, Specs::RATES, "100 Mbit/s"),
        (5764.0, Specs::RATES, "5.76 Gbit/s"),
        // Below every unit, past an integer's reach, a negative zero, a fraction past its two places: as the Python map told them.
        (0.0, Specs::BYTES, "0 GB"),
        (-5.0, Specs::BYTES, "-5 GB"),
        (1e20, Specs::BYTES, "100000000000000000 TB"),
        (-0.001, Specs::BYTES, "0 GB"),
        (1234.5678, Specs::RATES, "1.23 Gbit/s"),
    ];
    for (number, units, words) in cases {
        assert_eq!(told.amount(number, &units), words, "{number}");
    }
}

#[test]
fn an_empty_card_says_nothing() {
    let (empty, en) = (Card::new(), tongue("en"));
    assert!(CardText::new(&empty, &en).cells().is_empty());
    let stamped = fields(json!({"updated": NOW, "by": "hermes"}));
    assert!(CardText::new(&stamped, &en).rows().is_empty());
}

#[test]
fn the_list_puts_cards_first_and_keeps_a_card_whose_device_is_gone() {
    let specs = specs(json!({MAC: {"os": "macOS", "updated": NOW}, "gone-key": {"os": "Ubuntu", "updated": NOW}}));
    let atlas = Atlas(vec![("gone-key", "old box")]);
    let devices = [device("02:00:00:00:00:99", "aaa", &["192.168.20.99"], false), device(MAC, "mac-mini", &[IP], true)];
    let listed = specs.listed(&devices, &atlas, &tongue("en"));
    let seen: Vec<(&str, bool, bool)> =
        listed.iter().map(|one| (one.device.as_str(), one.present, one.specs.is_some())).collect();
    assert_eq!(seen, [(MAC, true, true), ("gone-key", false, true), ("02:00:00:00:00:99", true, false)]);
    assert_eq!(listed[1].name, "old box");
    assert_eq!(table(&listed[0].cells, Told::payload), json!({"os": "macOS", "written": "2026-10-10 18:00 UTC"}));
    assert_eq!(table(&listed[0].dates, Dated::payload), json!({"os": {"day": "no date", "told": ""}}));
}

#[test]
fn the_text_for_agents_tells_the_cards_the_rest_and_how_to_write() {
    let specs = specs(json!({MAC: {"cpu": "Apple M1", "os": "macOS", "stamps": {"cpu": {"updated": NOW, "by": "hermes"}},
                                   "updated": NOW}}));
    let devices = [device(MAC, "mac-mini", &[IP], true), device("02:00:00:00:00:99", "", &["192.168.20.99"], false)];
    let (en, nobody) = (tongue("en"), Atlas(Vec::new()));
    let listed = specs.listed(&devices, &nobody, &en);
    let text = SpecsText::new(&listed, &en, "").markdown();
    for line in [
        format!("## mac-mini — {IP}"),
        format!("- Key: `{MAC}`"),
        "- Processor: Apple M1 (written 2026-10-10 18:00 UTC, hermes)".to_string(),
        "- System (OS): macOS (no date written)".to_string(),
        "- Written: 2026-10-10 18:00 UTC".to_string(),
        "An old date is a reason to check again".to_string(),
        "that is how a line is marked as checked again".to_string(),
        "## Without characteristics".to_string(),
        "Devices: 1. nameless (192.168.20.99)".to_string(),
        "PUT /api/specs".to_string(),
    ] {
        assert!(text.contains(&line), "{line}");
    }
    for key in ["device", "name", "by"].into_iter().chain(Specs::keys()) {
        assert!(text.contains(&format!("- `{key}` — ")), "{key}");
    }
}

#[test]
fn the_list_answers_as_the_python_map_answered() {
    let specs = specs(json!({MAC: {"cpu": "Apple M1", "os": "macOS", "stamps": {"cpu": {"updated": NOW, "by": "hermes"}},
                                   "updated": NOW}}));
    let devices = [device(MAC, "mac-mini", &[IP], true), device("02:00:00:00:00:99", "", &["192.168.20.99"], false)];
    let listed = specs.listed(&devices, &Atlas(Vec::new()), &tongue("en"));
    let payload: Vec<Value> = listed.iter().map(Entry::payload).collect();
    assert_eq!(
        Value::from(payload),
        json!([
            {"device": MAC, "name": "mac-mini", "kind": "mac-mini", "addresses": [IP], "online": true, "present": true,
             "specs": {"cpu": "Apple M1", "os": "macOS"}, "stamps": {"cpu": {"updated": NOW, "by": "hermes"}}, "updated": NOW,
             "by": "", "cells": {"os": "macOS", "cpu": "Apple M1", "written": "2026-10-10 18:00 UTC"},
             "dates": {"os": {"day": "no date", "told": ""}, "cpu": {"day": "2026-10-10", "told": "2026-10-10 18:00 UTC, hermes"}}},
            {"device": "02:00:00:00:00:99", "name": "", "kind": "mac-mini", "addresses": ["192.168.20.99"], "online": false,
             "present": true, "specs": null, "stamps": {}, "updated": "", "by": "", "cells": {}, "dates": {}}
        ])
    );
    assert_eq!(
        keys(&listed[0].payload()),
        ["device", "name", "kind", "addresses", "online", "present", "specs", "stamps", "updated", "by", "cells", "dates"]
    );
}

#[test]
fn a_file_that_holds_no_cards_says_what_is_wrong() {
    assert_eq!(Specs::from_payload(&json!({})).unwrap(), Specs::default());
    for payload in [json!([]), json!({"devices": []}), json!({"devices": {MAC: "macOS"}})] {
        assert!(Specs::from_payload(&payload).is_err(), "{payload}");
    }
    let written = written(&Specs::default(), &[MAC], json!({"os": "macOS"}), "me", NOW);
    assert_eq!(Specs::from_payload(&written.payload()).unwrap(), written);
}

#[test]
fn the_atlas_names_a_card_whose_device_the_snapshot_does_not_hold() {
    let atlas = crate::atlas::Atlas::from_payload(&json!({"devices": {"AA:00:00:00:00:10": {"name": "nas01", "kind": "nas"},
                                                                       "192.168.88.7": {"hidden": true}}}))
    .unwrap();
    let known = |key: &str| KnownDevices::device(&atlas, key);
    assert_eq!(known("AA:00:00:00:00:10"), Known { name: "nas01".into(), kind: "nas".into() });
    assert_eq!(known("192.168.88.7"), Known::default());
    assert_eq!(known("nobody"), Known::default());
}
