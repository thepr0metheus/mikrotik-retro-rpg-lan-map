//! What changed since the last snapshot: who appeared, who vanished, which rules differ.
//!
//! Two snapshots are kept: the fresh one and the one before. That is enough to answer "so what changed?" and not enough to keep a
//! chronicle — and no chronicle was promised.
//!
//! Facts are compared, not pictures: devices by MAC, rules by their conditions. A rule that merely moved one line up is not a change: the
//! router does read the order, but the condition stayed the same.

use crate::atlas::Atlas;
use crate::model::{Device, Network};
use crate::said::{Part, Said};
use crate::snapshot::{BadSnapshot, Snapshot};

/// The changes between two snapshots.
#[derive(Debug, Clone, PartialEq)]
pub struct Changes {
    /// When the snapshot compared against was taken; empty means there was nothing to compare.
    pub before: String,
    /// What changed, one by one.
    pub list: Vec<Change>,
}

/// One change.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    /// What happened.
    pub kind: ChangeKind,
    /// What it happened to, as it is called: a subnet's title, a device's name and place, a rule in words.
    pub what: Part,
    /// The device it happened to, by its key on the map; empty for a subnet and for a rule.
    pub device: String,
}

/// What can happen between two snapshots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    /// A subnet that was not there before.
    CastleCame,
    /// A subnet that is there no more.
    CastleGone,
    /// A device the map had not met.
    DeviceCame,
    /// A device the map has lost: no lease, no trace.
    DeviceGone,
    /// A known device that is offline now.
    WentOffline,
    /// A known device that is online again.
    CameOnline,
    /// A rule of the filter that was not there before, or was another one.
    RuleNew,
    /// A rule of the filter that is there no more, or is another one now.
    RuleGone,
}

impl ChangeKind {
    /// Every kind, in the order the changes are told.
    pub const EVERY: [ChangeKind; 8] = [
        Self::CastleCame,
        Self::CastleGone,
        Self::DeviceCame,
        Self::DeviceGone,
        Self::WentOffline,
        Self::CameOnline,
        Self::RuleNew,
        Self::RuleGone,
    ];

    /// The code, as the page and the dictionary know it: the phrase is under `change.`, the journal's word for many of them under `news.`.
    pub fn code(self) -> &'static str {
        match self {
            Self::CastleCame => "castle-came",
            Self::CastleGone => "castle-gone",
            Self::DeviceCame => "device-came",
            Self::DeviceGone => "device-gone",
            Self::WentOffline => "went-offline",
            Self::CameOnline => "came-online",
            Self::RuleNew => "rule-new",
            Self::RuleGone => "rule-gone",
        }
    }

    /// The hole of its phrase that what changed goes into.
    fn hole(self) -> &'static str {
        match self {
            Self::CastleCame | Self::CastleGone => "title",
            Self::DeviceCame | Self::DeviceGone | Self::WentOffline | Self::CameOnline => "who",
            Self::RuleNew | Self::RuleGone => "rule",
        }
    }
}

impl Change {
    fn of(kind: ChangeKind, what: impl Into<Part>) -> Self {
        Self { kind, what: what.into(), device: String::new() }
    }

    fn of_device(kind: ChangeKind, device: &Device) -> Self {
        Self { device: device.key.clone(), ..Self::of(kind, Changes::name(device)) }
    }

    /// The change as a phrase.
    pub fn said(&self) -> Said {
        Said::of(&format!("change.{}", self.kind.code())).with(self.kind.hole(), self.what.clone())
    }
}

/// A rule's fate, the fields of `Changes::RULE` in their order.
type Mark = Vec<String>;

impl Changes {
    /// The fields of a rule that decide its fate. The order of rules is not one of them.
    pub const RULE: [&'static str; 15] = [
        "chain",
        "action",
        "comment",
        "src-address",
        "dst-address",
        "src-address-list",
        "dst-address-list",
        "protocol",
        "dst-port",
        "in-interface",
        "out-interface",
        "in-interface-list",
        "out-interface-list",
        "connection-state",
        "disabled",
    ];

    /// What changed from `before` to `after`; nothing when there is no snapshot before.
    pub fn between(before: Option<&Snapshot>, after: &Snapshot, atlas: &Atlas) -> Result<Self, BadSnapshot> {
        let Some(before) = before else {
            return Ok(Self { before: String::new(), list: Vec::new() });
        };
        let (was, now) = (Network::of(before, atlas)?, Network::of(after, atlas)?);
        let mut list = Self::castles(&was, &now);
        list.extend(Self::houses(&was, &now));
        list.extend(Self::rules(before, after));
        Ok(Self { before: before.taken().to_string(), list })
    }

    fn castles(was: &Network, now: &Network) -> Vec<Change> {
        let came = now.segments.iter().filter(|one| !was.segments.iter().any(|other| other.key == one.key));
        let gone = was.segments.iter().filter(|one| !now.segments.iter().any(|other| other.key == one.key));
        came.map(|segment| Change::of(ChangeKind::CastleCame, &segment.title))
            .chain(gone.map(|segment| Change::of(ChangeKind::CastleGone, &segment.title)))
            .collect()
    }

    fn houses(was: &Network, now: &Network) -> Vec<Change> {
        let find = |devices: &'_ [Device], key: &str| devices.iter().find(|device| device.key == key).cloned();
        let mut list: Vec<Change> = now
            .devices
            .iter()
            .filter(|device| find(&was.devices, &device.key).is_none())
            .map(|device| Change::of_device(ChangeKind::DeviceCame, device))
            .collect();
        list.extend(
            was.devices
                .iter()
                .filter(|device| find(&now.devices, &device.key).is_none())
                .map(|device| Change::of_device(ChangeKind::DeviceGone, device)),
        );
        for device in &now.devices {
            match find(&was.devices, &device.key) {
                Some(older) if older.online() && !device.online() => {
                    list.push(Change::of_device(ChangeKind::WentOffline, device))
                }
                Some(older) if !older.online() && device.online() => list.push(Change::of_device(ChangeKind::CameOnline, device)),
                _ => {}
            }
        }
        list
    }

    /// A device as a change speaks of it: its name and where, or where alone.
    pub fn name(device: &Device) -> Said {
        let place = device.seats.first().map_or(device.key.as_str(), |seat| seat.ip.as_str());
        if device.name.is_empty() {
            Said::of("change.nameless").with("where", place)
        } else {
            Said::of("change.named").with("name", &device.name).with("where", place)
        }
    }

    fn rules(before: &Snapshot, after: &Snapshot) -> Vec<Change> {
        let was = Self::counted(before);
        let now = Self::counted(after);
        let new = Self::beyond(&now, &was).into_iter().map(|mark| Change::of(ChangeKind::RuleNew, Self::said(&mark)));
        let gone = Self::beyond(&was, &now).into_iter().map(|mark| Change::of(ChangeKind::RuleGone, Self::said(&mark)));
        new.chain(gone).collect()
    }

    /// Each rule's mark and how many rules carry it, in the order the marks were first met: Python's `Counter`.
    fn counted(snapshot: &Snapshot) -> Vec<(Mark, usize)> {
        let mut counted: Vec<(Mark, usize)> = Vec::new();
        for row in snapshot.rows_if_any("ip/firewall/filter") {
            let mark: Mark = Self::RULE.iter().map(|field| row.text(field).to_string()).collect();
            match counted.iter_mut().find(|(have, _)| *have == mark) {
                Some((_, count)) => *count += 1,
                None => counted.push((mark, 1)),
            }
        }
        counted
    }

    /// The marks `one` has more of than `other`, each as many times as it has more: `(one - other).elements()`.
    fn beyond(one: &[(Mark, usize)], other: &[(Mark, usize)]) -> Vec<Mark> {
        one.iter()
            .flat_map(|(mark, count)| {
                // absent-ok: a mark the other side never met it has none of.
                let theirs = other.iter().find(|(have, _)| have == mark).map_or(0, |(_, count)| *count);
                std::iter::repeat_n(mark.clone(), count.saturating_sub(theirs))
            })
            .collect()
    }

    /// A rule in words: its chain and action, its caption, where it leads, whether it is off.
    fn said(mark: &[String]) -> Said {
        let field =
            |name: &str| Self::RULE.iter().position(|one| *one == name).and_then(|at| mark.get(at)).map_or("", String::as_str);
        let place: Vec<&str> = [field("src-address"), field("dst-address")].into_iter().filter(|part| !part.is_empty()).collect();
        let place = place.join(" \u{2192} ");
        let comment: Part =
            if field("comment").is_empty() { Said::of("change.uncaptioned").into() } else { field("comment").into() };
        let place: Part = if place.is_empty() { "".into() } else { Said::of("change.rule-where").with("where", place).into() };
        let off: Part = if field("disabled") == "true" { Said::of("change.rule-off").into() } else { "".into() };
        Said::of("change.rule")
            .with("chain", field("chain"))
            .with("action", field("action"))
            .with("comment", comment)
            .with("where", place)
            .with("off", off)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples::Samples as S;
    use crate::tongue::{Shelf, Tongue};
    use serde_json::{Value, json};

    fn english() -> Tongue {
        Shelf::of([("en".to_string(), serde_json::from_str(include_str!("../../../web/lang/en.json")).unwrap())]).tongue("en")
    }

    fn said(changes: &Changes) -> Vec<String> {
        let english = english();
        changes.list.iter().map(|change| english.tell(&change.said())).collect()
    }

    fn world(leases: Value, rules: Value, addresses: Value) -> Snapshot {
        S::snapshot(json!({"ip/address": addresses, "ip/dhcp-server": S::servers(), "interface/list/member": S::members(),
                           "ip/dhcp-server/lease": leases, "ip/firewall/filter": rules}))
    }

    fn phone() -> Value {
        S::lease("192.168.88.10", "home", "AA:BB:CC:00:00:01", "телефон")
    }

    fn laptop() -> Value {
        S::lease("192.168.88.11", "home", "AA:BB:CC:00:00:02", "ноутбук")
    }

    fn drop_rule() -> Value {
        S::rule("drop", "forward", "1", json!({"src_address": "192.168.20.0/24", "dst_address": "192.168.88.0/24"}))
    }

    fn home() -> Value {
        json!([S::home()])
    }

    #[test]
    fn without_a_previous_snapshot_we_say_nothing() {
        let changes = Changes::between(None, &world(json!([phone()]), json!([]), home()), &Atlas::empty()).unwrap();
        assert_eq!((changes.before.as_str(), changes.list.len()), ("", 0));
    }

    #[test]
    fn a_new_house_and_a_gone_one() {
        let changes = Changes::between(
            Some(&world(json!([phone()]), json!([]), home())),
            &world(json!([laptop()]), json!([]), home()),
            &Atlas::empty(),
        )
        .unwrap();
        assert!(said(&changes).iter().any(|line| line.contains("arrived: ноутбук")));
        assert!(said(&changes).iter().any(|line| line.contains("gone: телефон")));
        let whose: Vec<(ChangeKind, &str)> = changes.list.iter().map(|one| (one.kind, one.device.as_str())).collect();
        assert_eq!(whose, [(ChangeKind::DeviceCame, "AA:BB:CC:00:00:02"), (ChangeKind::DeviceGone, "AA:BB:CC:00:00:01")]);
    }

    /// The journal gathers the changes by kind: a kind with no word of its own would reach the reader as a bare key.
    #[test]
    fn every_kind_of_change_has_its_phrase_and_its_word_in_the_journal() {
        let english = english();
        for kind in ChangeKind::EVERY {
            for key in [format!("change.{}", kind.code()), format!("news.{}", kind.code())] {
                assert!(english.has(&key), "{key}");
            }
            let told = english.tell(&Change::of(kind, "what it was").said());
            assert!(told.contains("what it was"), "{kind:?} loses what changed: {told}");
        }
    }

    #[test]
    fn a_house_that_only_went_offline() {
        let away = S::lease_with("192.168.88.10", "home", "AA:BB:CC:00:00:01", "телефон", json!({"status": "waiting"}));
        let changes = Changes::between(
            Some(&world(json!([phone()]), json!([]), home())),
            &world(json!([away]), json!([]), home()),
            &Atlas::empty(),
        )
        .unwrap();
        assert!(said(&changes).iter().any(|line| line.contains("left the network: телефон")));
        assert!(!said(&changes).iter().any(|line| line.starts_with("gone:")));
    }

    #[test]
    fn a_new_rule_and_a_removed_one() {
        let (bare, ruled) = (world(json!([phone()]), json!([]), home()), world(json!([phone()]), json!([drop_rule()]), home()));
        let changes = Changes::between(Some(&bare), &ruled, &Atlas::empty()).unwrap();
        assert!(said(&changes).iter().any(|line| line.contains("new rule") && line.contains("forward drop")));
        let back = Changes::between(Some(&ruled), &bare, &Atlas::empty()).unwrap();
        assert!(said(&back).iter().any(|line| line.contains("rule removed")));
    }

    #[test]
    fn a_rule_that_only_moved_is_not_a_change() {
        let other = S::rule("accept", "forward", "1", json!({"src_address": "192.168.88.0/24", "dst_address": "192.168.20.30"}));
        let changes = Changes::between(
            Some(&world(json!([phone()]), json!([drop_rule(), other.clone()]), home())),
            &world(json!([phone()]), json!([other, drop_rule()]), home()),
            &Atlas::empty(),
        )
        .unwrap();
        assert!(!changes.list.iter().any(|change| [ChangeKind::RuleNew, ChangeKind::RuleGone].contains(&change.kind)));
    }

    #[test]
    fn a_castle_that_appeared_named_by_the_atlas_when_it_names_it() {
        let (before, after) =
            (world(json!([phone()]), json!([]), home()), world(json!([phone()]), json!([]), json!([S::home(), S::lab()])));
        let plain = Changes::between(Some(&before), &after, &Atlas::empty()).unwrap();
        assert!(said(&plain).iter().any(|line| line.contains("a subnet appeared: vlan20_lab")));
        let named = Atlas::from_payload(&json!({"segments": {"vlan20_lab": {"title": "Lab"}}})).unwrap();
        let changes = Changes::between(Some(&before), &after, &named).unwrap();
        assert!(said(&changes).iter().any(|line| line.contains("a subnet appeared: Lab")));
    }
}
