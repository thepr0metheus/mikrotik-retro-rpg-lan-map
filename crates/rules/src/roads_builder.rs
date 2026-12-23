//! One laying of roads: it holds the snapshot, the castles, the rules read from it, and whatever turned up on the way.

use super::chain::Chain;
use super::reader::Reader;
use super::rule::{Journey, Rule, Verdict};
use super::{Finding, FindingKind, Road, Roads, RuleRef, Table};
use crate::model::{Network, Segment};
use crate::said::Said;
use crate::snapshot::{BadSnapshot, Snapshot};
use crate::spans::Space;
use std::collections::{BTreeSet, HashMap};

/// What a road can be worth a human's eye for: the rules that make it so, or `None` when the road is not.
type OnRoad = fn(&Road) -> Option<Vec<RuleRef>>;

/// Whether a rule is one a finding about the rules counts.
type OnRule = fn(&Rule) -> bool;

/// The builder of one snapshot's roads.
pub(super) struct Builder<'a> {
    snapshot: &'a Snapshot,
    network: &'a Network,
    /// Each interface list's interfaces, by its name.
    members: HashMap<String, BTreeSet<String>>,
    /// The filter's rules: those of forward, then those of input.
    rules: Vec<Rule>,
    forward: Chain,
    inward: Chain,
    /// The srcnat rules: they decide nothing, but rename whoever walks.
    nat: Vec<Rule>,
}

impl<'a> Builder<'a> {
    const ADDRESS_LISTS: &'static str = "ip/firewall/address-list";
    const MEMBERS: &'static str = "interface/list/member";
    const IPSEC: &'static str = "ip/ipsec/policy";

    /// Tables that also decide a packet's fate. We do not count them — and we say so.
    const BESIDE: [(&'static str, &'static str); 2] =
        [("ip/firewall/raw", "beside.raw"), ("ip/firewall/mangle", "beside.mangle")];

    /// The findings about roads, in the order the journal tells them.
    const ON_ROADS: [(FindingKind, OnRoad); 3] = [
        (FindingKind::NoRule, |road| (road.by_default && road.target != Roads::ROUTER).then(Vec::new)),
        (FindingKind::Mossy, |road| {
            road.dead().then(|| road.openings.iter().flat_map(|opening| opening.rules.clone()).collect())
        }),
        (FindingKind::Renamed, |road| (!road.renamed.is_empty() && road.target != Roads::INTERNET).then(|| road.renamed.clone())),
    ];

    /// The findings about the rules themselves, each with the rules it counts, in the order the journal tells them.
    const ON_RULES: [(FindingKind, OnRule); 4] = [
        (FindingKind::DeadRule, |rule| !rule.disabled && rule.reference.packets == 0),
        (FindingKind::SwitchedOff, |rule| rule.disabled),
        (FindingKind::NobodyRule, |rule| !rule.disabled && (rule.source.is_empty() || rule.target.is_empty())),
        (FindingKind::Puzzle, |rule| !rule.unknown.is_empty() && !rule.disabled),
    ];

    /// The builder of this snapshot over these castles, its rules read.
    pub(super) fn new(snapshot: &'a Snapshot, network: &'a Network) -> Result<Self, BadSnapshot> {
        let lists = Self::address_lists(snapshot)?;
        let members = Self::interface_lists(snapshot)?;
        let reader =
            Reader { lists: &lists, members: &members, lists_known: snapshot.why_missing(Self::ADDRESS_LISTS).is_none() };
        let mut rules = reader.rules(snapshot, Table::Filter, "forward")?;
        rules.extend(reader.rules(snapshot, Table::Filter, "input")?);
        let forward = Chain::new(rules.iter().filter(|rule| rule.chain == "forward").cloned().collect(), Verdict::Pass);
        let inward = Chain::new(rules.iter().filter(|rule| rule.chain == "input").cloned().collect(), Verdict::Pass);
        let nat = reader.rules(snapshot, Table::Nat, "srcnat")?;
        Ok(Self { snapshot, network, members, rules, forward, inward, nat })
    }

    /// Every road: from each castle of ours to each other castle, to the internet and to the router.
    pub(super) fn build(&self) -> Result<Roads, BadSnapshot> {
        let mut roads = Vec::new();
        for segment in &self.network.segments {
            // The yard beyond the gate is a place to go to, never a place roads start from: who may call out of it is decided by its own
            // router, not by ours.
            if segment.outside {
                continue;
            }
            for other in &self.network.segments {
                if segment.key != other.key {
                    roads.push(self.road(&self.forward, &segment.key, &other.key, &Self::journey(segment, other)?));
                }
            }
            roads.push(self.road(&self.forward, &segment.key, Roads::INTERNET, &self.outward(segment)?));
            roads.push(self.road(&self.inward, &segment.key, Roads::ROUTER, &Self::inward_journey(segment)?));
        }
        let findings = self.findings(&roads);
        Ok(Roads { taken: self.snapshot.taken().to_string(), roads, findings, notes: self.notes() })
    }

    /// One road, and the srcnat rules that rename whoever walks it.
    fn road(&self, chain: &Chain, source: &str, target: &str, journey: &Journey) -> Road {
        let mut road = chain.road(source, target, journey);
        road.renamed = self
            .nat
            .iter()
            .filter(|rule| Reader::NAT.contains(&rule.action.as_str()) && rule.touches(journey))
            .map(|rule| rule.reference.clone())
            .collect();
        road
    }

    // --- from where to where ----------------------------------------------------------------------------------------------------------

    /// From one castle to another.
    fn journey(segment: &Segment, other: &Segment) -> Result<Journey, BadSnapshot> {
        Ok(Journey {
            source: Self::addresses(segment, &segment.network)?,
            target: Self::addresses(other, &other.network)?,
            comes_in: BTreeSet::from([segment.key.clone()]),
            goes_out: BTreeSet::from([other.key.clone()]),
        })
    }

    /// The road to the pier: everything that is not ours, leaving through the WAN list.
    fn outward(&self, segment: &Segment) -> Result<Journey, BadSnapshot> {
        Ok(Journey {
            source: Self::addresses(segment, &segment.network)?,
            target: &Space::whole(Space::ADDRESS_HIGH) - &self.homeland()?,
            comes_in: BTreeSet::from([segment.key.clone()]),
            // absent-ok: with no WAN list nothing leaves through one, and a rule that names an interface out meets nobody on this road.
            goes_out: self.members.get(Network::WAN_LIST).cloned().unwrap_or_default(),
        })
    }

    /// The road to the router himself: his address here, the input chain.
    fn inward_journey(segment: &Segment) -> Result<Journey, BadSnapshot> {
        Ok(Journey {
            source: Self::addresses(segment, &segment.network)?,
            target: Self::addresses(segment, &segment.gateway)?,
            comes_in: BTreeSet::from([segment.key.clone()]),
            goes_out: BTreeSet::new(),
        })
    }

    /// Every castle's addresses, the yard beyond the gate among them.
    fn homeland(&self) -> Result<Space, BadSnapshot> {
        let mut found = Space::default();
        for segment in &self.network.segments {
            found = &found | &Self::addresses(segment, &segment.network)?;
        }
        Ok(found)
    }

    /// A castle's network or the router's address in it. The snapshot wrote them, so one that cannot be read is a table that cannot be.
    fn addresses(segment: &Segment, text: &str) -> Result<Space, BadSnapshot> {
        Space::addresses(text)
            .map_err(|error| BadSnapshot(format!("ip/address: «{text}» of {} cannot be read: {error}", segment.key)))
    }

    // --- what can be seen from aside --------------------------------------------------------------------------------------------------

    /// Each address list's addresses, by its name. A row switched off counts for nothing; so does an address we cannot count, a name the
    /// router resolves itself (`example.com`) among them — as Python had it.
    fn address_lists(snapshot: &Snapshot) -> Result<HashMap<String, Space>, BadSnapshot> {
        let mut found: HashMap<String, Space> = HashMap::new();
        for row in snapshot.rows(Self::ADDRESS_LISTS)? {
            if row.text("disabled") == "true" {
                continue;
            }
            let Ok(space) = Space::addresses(row.text("address")) else {
                continue;
            };
            let list = found.entry(row.field("list")?.to_string()).or_default();
            *list = &*list | &space;
        }
        Ok(found)
    }

    /// Each interface list's interfaces, by its name.
    fn interface_lists(snapshot: &Snapshot) -> Result<HashMap<String, BTreeSet<String>>, BadSnapshot> {
        let mut found: HashMap<String, BTreeSet<String>> = HashMap::new();
        for row in snapshot.rows(Self::MEMBERS)? {
            let list = row.field("list")?;
            found.entry(list.to_string()).or_default().insert(row.field("interface")?.to_string());
        }
        Ok(found)
    }

    // --- findings ---------------------------------------------------------------------------------------------------------------------

    /// What is worth a human's eye: the roads first, kind by kind, then the rules.
    fn findings(&self, roads: &[Road]) -> Vec<Finding> {
        let mut found = Vec::new();
        for (kind, on_road) in Self::ON_ROADS {
            for road in roads {
                if let Some(rules) = on_road(road) {
                    let said = Said::of(&kind.key()).with("source", &road.source).with("target", &road.target);
                    found.push(Finding { kind, said, rules, road: Some((road.source.clone(), road.target.clone())) });
                }
            }
        }
        for (kind, counts) in Self::ON_RULES {
            let rules: Vec<RuleRef> = self.rules.iter().filter(|rule| counts(rule)).map(|rule| rule.reference.clone()).collect();
            if !rules.is_empty() {
                found.push(Finding { kind, said: Said::of(&kind.key()).with("count", rules.len()), rules, road: None });
            }
        }
        found
    }

    /// What we set aside and why: the tables beside the filter, IPsec, then each rule's own reasons — set aside first, unread after.
    fn notes(&self) -> Vec<Said> {
        let mut said = self.beside();
        if self.snapshot.table(Self::IPSEC).is_some() {
            // The default template does not count as a policy: it protects nothing.
            let alive = self.snapshot.rows_if_any(Self::IPSEC).iter().filter(|row| row.text("template") != "true").count();
            said.push(if alive > 0 { Said::of("note.ipsec").with("count", alive) } else { Said::of("note.ipsec-none") });
        }
        let reasons = self.rules.iter().flat_map(|rule| rule.aside.iter().map(move |why| (rule.index, why)));
        let unread = self.rules.iter().flat_map(|rule| rule.unknown.iter().map(move |why| (rule.index, why)));
        for (index, why) in reasons.chain(unread) {
            let note = Said::of("note.rule").with("index", index).with("why", why.clone());
            if !said.contains(&note) {
                said.push(note);
            }
        }
        said
    }

    /// The tables beside the filter: absent, deciding, or only counting.
    fn beside(&self) -> Vec<Said> {
        let mut said = Vec::new();
        for (path, why) in Self::BESIDE {
            if self.snapshot.table(path).is_none() {
                said.push(Said::of("note.no-table").with("path", path).with("why", Said::of(why)));
                continue;
            }
            let rows = self.snapshot.rows_if_any(path);
            let deciding = rows.iter().filter(|row| !Reader::PASSING.contains(&row.text("action"))).count();
            if deciding > 0 {
                said.push(Said::of("note.beside").with("path", path).with("count", deciding).with("why", Said::of(why)));
            } else if !rows.is_empty() {
                said.push(Said::of("note.beside-counters").with("path", path));
            }
        }
        said
    }
}
