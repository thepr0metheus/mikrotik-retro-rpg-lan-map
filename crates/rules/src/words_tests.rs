//! Everything the map can say from its own tables is written down: the dictionaries, checked as strictly as the code.
//!
//! A missing line is not a crash: the map says the key out loud and carries on. That is the right behaviour at three in the morning and the
//! wrong one in a repository, so the gap is caught here instead. Keys spelled out in the code are found by `tests/test_tongue.py`, which
//! reads the sources and holds every language to English's keys; the keys built from the map's own tables — doors, the lines of a card,
//! pictures, sightings — are checked here, in English, from those very tables. Widths and findings are checked beside the roads.

use crate::model::Seen;
use crate::ports::Door;
use crate::specs::{Kind, Specs};
use crate::sprites::Sprites;
use serde_json::{Map, Value};

/// The keys missing from English, the dictionary every other falls back to.
fn missing(keys: &[String]) -> Vec<String> {
    let english: Map<String, Value> = serde_json::from_str(include_str!("../../../web/lang/en.json")).unwrap();
    keys.iter().filter(|key| english.get(*key).and_then(Value::as_str).is_none_or(str::is_empty)).cloned().collect()
}

#[test]
fn every_door_has_a_line_and_every_door_named_by_a_key_has_that_key() {
    let doors = Door::DOORS.iter().chain(&Door::AFIELD).chain(&Door::BY_UDP);
    let mut keys: Vec<String> = Door::DOORS.iter().map(Door::about).collect();
    keys.extend(doors.filter(|door| door.name.contains('.')).map(|door| door.name.to_string()));
    assert_eq!(missing(&keys), Vec::<String>::new(), "a door with no caption");
}

#[test]
fn every_line_of_a_card_has_a_label_a_field_and_its_words() {
    let mut keys: Vec<String> = ["specs.label.device", "specs.label.written"].map(str::to_string).to_vec();
    for key in Specs::keys() {
        keys.extend(["specs.label", "specs.field"].map(|part| format!("{part}.{key}")));
    }
    for line in Specs::LINES {
        if let Kind::Rows(row) = line.kind {
            keys.extend([format!("refuse.specs-{}", line.key), format!("specs.add.{}", line.key)]);
            keys.extend(["number", "text"].map(|part| format!("specs.row.{}.{part}", line.key)));
            keys.extend(row.units.iter().map(|(unit, _)| format!("specs.unit.{unit}")));
        }
    }
    assert_eq!(missing(&keys), Vec::<String>::new(), "a line of a card nobody can name");
}

#[test]
fn every_picture_has_a_name() {
    let sprites = Sprites::of(&serde_json::from_str(include_str!("../../../web/sprites.json")).unwrap()).unwrap();
    let keys: Vec<String> = sprites.kinds().iter().map(|kind| format!("kind.{kind}")).collect();
    assert!(!keys.is_empty());
    assert_eq!(missing(&keys), Vec::<String>::new(), "a picture nobody can name");
}

#[test]
fn every_way_a_device_is_seen_has_a_word() {
    let keys: Vec<String> =
        [Seen::Lease, Seen::Arp, Seen::Peer, Seen::Netmap].map(|seen| format!("seen.{}", seen.code())).to_vec();
    assert_eq!(missing(&keys), Vec::<String>::new(), "a sighting with no word");
}

#[test]
fn a_key_nobody_wrote_is_caught() {
    assert_eq!(missing(&["no.such.key".to_string(), "door.22".to_string()]), ["no.such.key"]);
}
