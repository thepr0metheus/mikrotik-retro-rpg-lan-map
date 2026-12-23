//! Reading the router's rules. What the reader fails to understand it records, never discards.

use super::rule::{Faces, Rule, Verdict};
use super::{RuleRef, Table};
use crate::letters::Letters;
use crate::said::Said;
use crate::snapshot::{BadSnapshot, Row, Snapshot};
use crate::spans::{Integer, Space};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

/// The reader of one snapshot's rules, with the lists they name.
pub(super) struct Reader<'a> {
    /// Each address list's addresses, by its name.
    pub(super) lists: &'a HashMap<String, Space>,
    /// Each interface list's interfaces, by its name.
    pub(super) members: &'a HashMap<String, BTreeSet<String>>,
    /// The snapshot does have the address-list table. Then a name missing from it is an empty list, and an empty list in RouterOS matches
    /// nobody.
    pub(super) lists_known: bool,
}

impl Reader<'_> {
    /// Address-translating actions: they do not decide whether to let through, but they change the name of whoever is walking.
    pub(super) const NAT: [&'static str; 6] = ["masquerade", "src-nat", "dst-nat", "netmap", "redirect", "same"];
    /// Actions that decide nothing: the rule counts or marks packets and hands over to the next.
    pub(super) const PASSING: [&'static str; 6] =
        ["passthrough", "log", "fasttrack-connection", "sniff-tzsp", "add-src-to-address-list", "add-dst-to-address-list"];
    /// Fields that change nothing: these are bookkeeping, not conditions.
    const PLAIN: [&'static str; 12] = [
        ".id",
        "action",
        "chain",
        "comment",
        "bytes",
        "packets",
        "dynamic",
        "invalid",
        "disabled",
        "log",
        "log-prefix",
        "place-before",
    ];
    /// Conditions we do read.
    const UNDERSTOOD: [&'static str; 13] = [
        "src-address",
        "dst-address",
        "src-address-list",
        "dst-address-list",
        "in-interface",
        "out-interface",
        "in-interface-list",
        "out-interface-list",
        "protocol",
        "dst-port",
        "src-port",
        "port",
        "connection-state",
    ];
    /// Conditions that have nothing to do with two castles talking, each with its reason, said out loud.
    const ASIDE: [(&'static str, &'static str); 1] = [("ipsec-policy", "aside.ipsec")];

    /// The rules of one chain of a table, in the table's order. Each keeps its row in the whole table, every chain counted.
    pub(super) fn rules(&self, snapshot: &Snapshot, table: Table, chain: &str) -> Result<Vec<Rule>, BadSnapshot> {
        let rows = snapshot.rows(table.path())?;
        let of_chain = rows.iter().enumerate().filter(|(_, row)| row.text("chain") == chain);
        of_chain.map(|(index, row)| self.rule(table, index, row)).collect()
    }

    /// One rule. A count of packets that is no number is a table that cannot be read.
    fn rule(&self, table: Table, index: usize, row: &Row<'_>) -> Result<Rule, BadSnapshot> {
        let action = row.text("action");
        let mut unknown = Self::unknown(row, action);
        let (source, source_trouble) = self.space(row, "src-address", "src-address-list");
        let (target, target_trouble) = self.space(row, "dst-address", "dst-address-list");
        let (ports, ports_trouble) = Self::ports(row);
        let (comes_in, in_trouble) = self.interfaces(row, "in-interface", "in-interface-list");
        let (goes_out, out_trouble) = self.interfaces(row, "out-interface", "out-interface-list");
        unknown.extend([source_trouble, target_trouble, ports_trouble, in_trouble, out_trouble].into_iter().flatten());
        let states: Vec<&str> =
            row.text("connection-state").split(',').map(Letters::strip).filter(|state| !state.is_empty()).collect();
        let packets = Self::packets(row, index)?;
        let reference = RuleRef {
            table,
            index,
            action: action.to_string(),
            comment: row.text("comment").to_string(),
            packets,
            id: row.text(".id").to_string(),
        };
        Ok(Rule {
            index,
            chain: row.text("chain").to_string(),
            action: action.to_string(),
            reference,
            disabled: row.text("disabled") == "true",
            source,
            target,
            protocol: row.text("protocol").to_string(),
            ports,
            comes_in,
            goes_out,
            starts_new: states.is_empty() || states.contains(&"new"),
            aside: Self::fields(row).filter_map(Self::aside).collect(),
            unknown,
        })
    }

    /// The fields of a row, in the order the router gave them.
    fn fields<'r>(row: &Row<'r>) -> impl Iterator<Item = &'r str> {
        row.value().as_object().into_iter().flat_map(|fields| fields.keys().map(String::as_str))
    }

    /// Why a condition is set aside; `None` for one that is not.
    fn aside(field: &str) -> Option<Said> {
        Self::ASIDE.iter().find(|(name, _)| *name == field).map(|(_, why)| Said::of(why))
    }

    /// What the rule says that we do not read: each condition we do not know, then an action we do not know.
    fn unknown(row: &Row<'_>, action: &str) -> Vec<Said> {
        let mut unknown: Vec<Said> = Self::fields(row)
            .filter(|field| !Self::PLAIN.contains(field) && !Self::UNDERSTOOD.contains(field) && Self::aside(field).is_none())
            .map(|field| Said::of("rule.unknown-condition").with("name", field))
            .collect();
        if Verdict::deciding(action).is_none() && !Self::PASSING.contains(&action) && !Self::NAT.contains(&action) {
            unknown.push(Said::of("rule.unknown-action").with("name", action));
        }
        unknown
    }

    /// How many packets the rule caught, as Python's `int(row.get("packets", 0) or 0)` reads it: none written is none caught.
    fn packets(row: &Row<'_>, index: usize) -> Result<i64, BadSnapshot> {
        let refused = |shown: &str| BadSnapshot(format!("{} rule {index}: «{shown}» is no count of packets", row.text("chain")));
        match row.value().get("packets") {
            None | Some(Value::Null) => Ok(0),
            Some(Value::String(text)) if text.is_empty() => Ok(0),
            Some(Value::String(text)) => Integer::read(text).ok_or_else(|| refused(text)),
            Some(Value::Number(number)) => number.as_i64().ok_or_else(|| refused(&number.to_string())),
            Some(other) => Err(refused(&other.to_string())),
        }
    }

    /// `!name` the router reads as "anything but that": the mark is grammar, not part of the name.
    ///
    /// For plain addresses `Space::addresses` reads the same mark itself, and this must not read it a second time — a name and an address
    /// are two grammars, one owner each.
    fn apart(value: &str) -> (&str, bool) {
        (value.trim_start_matches('!'), value.starts_with('!'))
    }

    /// The space, or everything but it.
    fn but(space: &Space, other_way: bool) -> Space {
        if other_way { &Space::whole(Space::ADDRESS_HIGH) - space } else { space.clone() }
    }

    /// The condition's addresses. An unreadable condition widens the rule: silence is worse.
    fn space(&self, row: &Row<'_>, plain: &str, listed: &str) -> (Space, Option<Said>) {
        let mut spaces: Vec<Space> = Vec::new();
        let mut trouble: Option<Said> = None;
        if row.has(plain) {
            match Space::addresses(row.text(plain)) {
                Ok(space) => spaces.push(space),
                Err(error) => trouble = Some(Said::of("rule.bad-condition").with("name", plain).with("why", error.said)),
            }
        }
        if row.has(listed) {
            let (name, other_way) = Self::apart(row.text(listed));
            if let Some(space) = self.lists.get(name) {
                spaces.push(Self::but(space, other_way));
            } else if self.lists_known {
                // An empty list matches nobody, and `!empty` matches everybody. That is the whole difference between a rule that lets the
                // VPN through and one that, read wrongly, silently shuts every door the router keeps open.
                spaces.push(Self::but(&Space::default(), other_way));
            } else {
                trouble = Some(Said::of("rule.no-list").with("name", listed).with("list", name));
            }
        }
        if trouble.is_some() {
            return (Space::whole(Space::ADDRESS_HIGH), trouble);
        }
        let mut spaces = spaces.into_iter();
        match spaces.next() {
            Some(first) => (spaces.fold(first, |found, space| &found & &space), None),
            None => (Space::whole(Space::ADDRESS_HIGH), None),
        }
    }

    /// The ports the rule calls to: `dst-port` when the row has it, otherwise `port`. An unreadable condition widens the rule to every
    /// port, and says so.
    fn ports(row: &Row<'_>) -> (Space, Option<Said>) {
        let text = if row.has("dst-port") { row.text("dst-port") } else { row.text("port") };
        match Space::ports(text) {
            Ok(ports) => (ports, None),
            Err(error) => (
                Space::whole(Space::PORT_HIGH),
                Some(Said::of("rule.bad-condition").with("name", "dst-port").with("why", error.said)),
            ),
        }
    }

    /// The condition's interfaces. `!LAN` the router reads as "any but these" — so do we. `None` when the rule names none, or when what
    /// it names cannot be read, and then the trouble says why.
    fn interfaces(&self, row: &Row<'_>, plain: &str, listed: &str) -> (Option<Faces>, Option<Said>) {
        let mut names: BTreeSet<String> = BTreeSet::new();
        let mut negated: BTreeSet<bool> = BTreeSet::new();
        if row.has(plain) {
            let (name, other_way) = Self::apart(row.text(plain));
            negated.insert(other_way);
            names.insert(name.to_string());
        }
        if row.has(listed) {
            let (name, other_way) = Self::apart(row.text(listed));
            negated.insert(other_way);
            let Some(members) = self.members.get(name) else {
                return (None, Some(Said::of("rule.no-list").with("name", listed).with("list", name)));
            };
            names.extend(members.iter().cloned());
        }
        if names.is_empty() {
            return (None, None);
        }
        match (negated.len(), negated.first()) {
            (1, Some(&other_way)) => (Some(Faces { names, inside: !other_way }), None),
            _ => (None, Some(Said::of("rule.both-ways").with("name", plain).with("other", listed))),
        }
    }
}
