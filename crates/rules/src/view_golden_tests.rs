//! The whole lump, against the one the Python map sent for the same snapshot, byte for byte but for the one mistake `put_right` names.
//!
//! `crates/rules/fixtures/view-*.json` were made by the Python map itself, `crates/rules/fixtures/views.py` in git history before the
//! Python package left: Python's `json.dumps(View.of(...).payload(), ensure_ascii=False)` and a newline. Two pictures, each in English and
//! in Russian: `fixtures/snapshot.json` as tests/test_view.py draws it, and the same snapshot with the live connections, the DNS cache,
//! the atlas, the memory of names and the snapshot before of `crates/rules/fixtures/walks.json` — the input both sides read. The same
//! script keeps `story-fixture.*.md`: the first picture told in words by Python's scribe, which the Rust one must tell alike.
//!
//! Where they part, the first difference is named by its path in the lump, so a failure reads as one field rather than as a page of text.

use super::*;
use crate::json_form::JsonForm;
use crate::samples::Samples as S;
use crate::tongue::Shelf;

const WALKS: &str = include_str!("../fixtures/walks.json");

fn shelf() -> Shelf {
    Shelf::of([
        ("en".to_string(), serde_json::from_str(include_str!("../../../web/lang/en.json")).unwrap()),
        ("ru".to_string(), serde_json::from_str(include_str!("../../../web/lang/ru.json")).unwrap()),
    ])
}

fn sprites() -> Sprites {
    Sprites::of(&serde_json::from_str(include_str!("../../../web/sprites.json")).unwrap()).unwrap()
}

fn walks() -> Value {
    serde_json::from_str(WALKS).unwrap()
}

/// The fixture with the live connections and the DNS cache of `walks.json` in it.
fn walked() -> Snapshot {
    let mut payload = S::fixture().payload();
    payload["tables"]["ip/firewall/connection"] = walks()["connection"].clone();
    payload["tables"]["ip/dns/cache"] = walks()["cache"].clone();
    Snapshot::from_payload(&payload).unwrap()
}

/// The fixture as it was before: taken earlier, without the rows `walks.json` names.
fn before() -> Snapshot {
    let walks = walks();
    let mut payload = S::fixture().payload();
    payload["taken"] = walks["before"]["taken"].clone();
    for (path, dropped) in walks["before"]["drop"].as_object().unwrap() {
        let dropped: Vec<usize> =
            dropped.as_array().unwrap().iter().map(|at| usize::try_from(at.as_u64().unwrap()).unwrap()).collect();
        let rows = payload["tables"][path].as_array().unwrap().clone();
        let kept = rows.into_iter().enumerate().filter(|(at, _)| !dropped.contains(at)).map(|(_, row)| row);
        payload["tables"][path] = kept.collect();
    }
    Snapshot::from_payload(&payload).unwrap()
}

/// Where two lumps first part: a path into them and both sides; `None` when they are the same. Keys are compared in their order, and a
/// value as the text it is written as: 1 and 1.0 differ, as they would to the page.
fn parting(path: &str, expected: &Value, actual: &Value) -> Option<String> {
    match (expected, actual) {
        (Value::Object(expected), Value::Object(actual)) => {
            let keys = |table: &Map<String, Value>| table.keys().cloned().collect::<Vec<_>>();
            if keys(expected) != keys(actual) {
                return Some(format!("{path}: keys {:?}, Rust {:?}", keys(expected), keys(actual)));
            }
            expected.iter().zip(actual).find_map(|((key, one), (_, other))| parting(&format!("{path}.{key}"), one, other))
        }
        (Value::Array(expected), Value::Array(actual)) => {
            let first = expected
                .iter()
                .zip(actual)
                .enumerate()
                .find_map(|(at, (one, other))| parting(&format!("{path}[{at}]"), one, other));
            first.or_else(|| {
                (expected.len() != actual.len()).then(|| format!("{path}: {} items, Rust {}", expected.len(), actual.len()))
            })
        }
        _ => {
            let (one, other) = (JsonForm::TEXT.write(expected), JsonForm::TEXT.write(actual));
            (one != other).then(|| format!("{path}: Python {one}, Rust {other}"))
        }
    }
}

/// Python's lump with its one mistake put right: it sent the line that removes a srcnat rule to the filter, where the same id names another
/// rule. Each srcnat rule of the sample has a caption of its own, so the line finds the rule by it.
fn put_right(mut lump: Value) -> Value {
    let right = |rules: &mut Value| {
        for rule in rules.as_array_mut().unwrap() {
            rule["command"] = json!(format!("/ip firewall nat remove [find comment=\"{}\"]", rule["comment"].as_str().unwrap()));
        }
    };
    for road in lump["roads"].as_array_mut().unwrap() {
        right(&mut road["renamed"]);
    }
    for finding in lump["findings"].as_array_mut().unwrap() {
        if finding["kind"] == "renamed" {
            right(&mut finding["rules"]);
        }
    }
    lump
}

/// The map's lump without what it has learnt to say since Python left: the changes as the journal gathers them, and the road a finding
/// speaks of. Each has a test of its own in view_tests.rs.
fn as_python_knew(mut lump: Value) -> Value {
    lump["changes"].as_object_mut().unwrap().shift_remove("news").unwrap();
    for finding in lump["findings"].as_array_mut().unwrap() {
        finding.as_object_mut().unwrap().shift_remove("road").unwrap();
    }
    lump
}

fn same_as_python(view: &View<'_>, golden: &str) {
    let python: Value = serde_json::from_str(golden).unwrap();
    assert!(format!("{}\n", JsonForm::TEXT.write(&python)) == golden, "Python's own values, written otherwise");
    if let Some(parting) = parting("lump", &put_right(python), &as_python_knew(view.payload())) {
        panic!("{parting}");
    }
}

fn the_fixture_as_python_drew_it(code: &str, golden: &str) {
    let (snapshot, atlas, sprites, tongue, overseas, memory) =
        (S::fixture(), Atlas::empty(), sprites(), shelf().tongue(code), Overseas::new(), Memory::default());
    assert_eq!(tongue.code(), code);
    let view = View::of(&snapshot, &atlas, &sprites, None, &tongue, &overseas, &memory).unwrap();
    same_as_python(&view, golden);
}

fn the_walks_as_python_drew_them(code: &str, golden: &str) {
    let walks = walks();
    let (snapshot, before, sprites, tongue, overseas) = (walked(), before(), sprites(), shelf().tongue(code), Overseas::new());
    let atlas = Atlas::from_payload(&walks["atlas"]).unwrap();
    let memory = Memory::from_payload(&walks["memory"]).unwrap();
    let view = View::of(&snapshot, &atlas, &sprites, Some(&before), &tongue, &overseas, &memory).unwrap();
    same_as_python(&view, golden);
}

#[test]
fn the_fixture_in_english_is_the_lump_python_sent() {
    the_fixture_as_python_drew_it("en", include_str!("../fixtures/view-fixture.en.json"));
}

#[test]
fn the_fixture_in_russian_is_the_lump_python_sent() {
    the_fixture_as_python_drew_it("ru", include_str!("../fixtures/view-fixture.ru.json"));
}

#[test]
fn the_walks_in_english_are_the_lump_python_sent() {
    the_walks_as_python_drew_them("en", include_str!("../fixtures/view-walks.en.json"));
}

#[test]
fn the_walks_in_russian_are_the_lump_python_sent() {
    the_walks_as_python_drew_them("ru", include_str!("../fixtures/view-walks.ru.json"));
}

/// The fixture's lump told in words is the story Python told of it, line for line: `story-fixture.*.md`, made by the same script.
fn the_story_as_python_told_it(code: &str, golden: &str) {
    let (snapshot, atlas, sprites, tongue, overseas, memory) =
        (S::fixture(), Atlas::empty(), sprites(), shelf().tongue(code), Overseas::new(), Memory::default());
    let payload = View::of(&snapshot, &atlas, &sprites, None, &tongue, &overseas, &memory).unwrap().payload();
    let story = crate::scribe::Scribe::of(&payload, &tongue).markdown();
    for (at, (python, rust)) in golden.lines().zip(story.lines()).enumerate() {
        assert_eq!(rust, python, "line {}", at + 1);
    }
    assert_eq!(story, golden, "the same lines, joined otherwise");
}

#[test]
fn the_story_in_english_is_the_one_python_told() {
    the_story_as_python_told_it("en", include_str!("../fixtures/story-fixture.en.md"));
}

#[test]
fn the_story_in_russian_is_the_one_python_told() {
    the_story_as_python_told_it("ru", include_str!("../fixtures/story-fixture.ru.md"));
}

/// The comparison itself can go red: a field moved, a number written as a float, a word changed.
#[test]
fn the_comparison_names_where_two_lumps_part() {
    let lump = json!({"roads": [{"count": 1, "who": "a"}]});
    assert_eq!(parting("lump", &lump, &lump), None);
    let moved = json!({"roads": [{"who": "a", "count": 1}]});
    assert!(parting("lump", &lump, &moved).unwrap().starts_with("lump.roads[0]: keys"));
    let float = json!({"roads": [{"count": 1.0, "who": "a"}]});
    assert_eq!(parting("lump", &lump, &float).unwrap(), "lump.roads[0].count: Python 1, Rust 1.0");
    let longer = json!({"roads": [{"count": 1, "who": "a"}, {}]});
    assert_eq!(parting("lump", &lump, &longer).unwrap(), "lump.roads: 1 items, Rust 2");
}
