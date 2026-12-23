//! One chain's rules in their order. The first match decides — as in the router itself.

use super::rule::{Cell, Journey, Rule, Verdict};
use super::{Opening, Road, RuleRef, Shut, Width};
use crate::spans::Space;
use std::collections::{BTreeSet, HashMap};
use std::hash::Hash;

/// A chain: its rules, and what happens to a connection none of them decides.
pub(super) struct Chain {
    rules: Vec<Rule>,
    policy: Verdict,
}

/// One piece of a road and its fate: the verdict, and the rule that gave it; none when the chain's policy did.
struct Answer<'r> {
    cell: Cell,
    verdict: Verdict,
    rule: Option<&'r Rule>,
}

/// Python's `dict` as a chain counts with it: a value for each key, the keys in the order they were first met. The order is what the page
/// draws in, so it is kept, never left to a hash.
struct Ordered<K, V> {
    keys: Vec<K>,
    values: HashMap<K, V>,
}

impl<K: Clone + Eq + Hash, V: Default> Ordered<K, V> {
    fn new() -> Self {
        Self { keys: Vec::new(), values: HashMap::new() }
    }

    /// The value of `key` changed, a new key's value starting from its default.
    fn update(&mut self, key: K, change: impl FnOnce(&mut V)) {
        if !self.values.contains_key(&key) {
            self.keys.push(key.clone());
        }
        change(self.values.entry(key).or_default());
    }

    /// Every key with its value, in the order the keys were first met.
    fn into_pairs(self) -> Vec<(K, V)> {
        let Self { keys, mut values } = self;
        keys.into_iter().filter_map(|key| values.remove(&key).map(|value| (key, value))).collect()
    }
}

impl Chain {
    /// A chain of these rules. What none of them decides goes by `policy`: RouterOS lets it through.
    pub(super) fn new(rules: Vec<Rule>, policy: Verdict) -> Self {
        Self { rules, policy }
    }

    /// The road from `source` to `target` along this journey.
    pub(super) fn road(&self, source: &str, target: &str, journey: &Journey) -> Road {
        let rules: Vec<&Rule> = self.rules.iter().filter(|rule| rule.may_touch(journey)).collect();
        let answers: Vec<Answer<'_>> = Self::cells(journey, &rules)
            .into_iter()
            .map(|cell| {
                let (verdict, rule) = self.decide(&cell, &rules);
                Answer { cell, verdict, rule }
            })
            .collect();
        let puzzles = Self::decided(&answers, Verdict::Puzzle);
        let openings = Self::openings(answers.iter().filter(|answer| answer.verdict == Verdict::Pass));
        let (width, shut) = Self::width(&answers, &puzzles);
        let closed = Self::decided(&answers, Verdict::Stop);
        let by_default = openings.iter().any(|opening| opening.by_default);
        Road {
            openings,
            by_default,
            puzzles,
            shut: Self::pieces(&shut, &answers),
            shut_by: closed,
            ..Road::new(source, target, width)
        }
    }

    /// The rules that gave this verdict somewhere on the road, each once, in the order met.
    fn decided(answers: &[Answer<'_>], verdict: Verdict) -> Vec<RuleRef> {
        Self::unique(answers.iter().filter(|answer| answer.verdict == verdict).filter_map(|answer| answer.rule))
    }

    /// Each rule once, in the order first met: Python's `dict.fromkeys`.
    fn unique<'r>(rules: impl Iterator<Item = &'r Rule>) -> Vec<RuleRef> {
        let mut found: Vec<RuleRef> = Vec::new();
        for rule in rules {
            if !found.contains(&rule.reference) {
                found.push(rule.reference.clone());
            }
        }
        found
    }

    /// How wide the road is and, when addresses are the only reason, where it stops.
    fn width(answers: &[Answer<'_>], puzzles: &[RuleRef]) -> (Width, Space) {
        if !puzzles.is_empty() {
            return (Width::Puzzle, Space::default());
        }
        let mut by_target: Ordered<Space, Vec<Verdict>> = Ordered::new();
        for answer in answers {
            by_target.update(answer.cell.target.clone(), |verdicts| {
                if !verdicts.contains(&answer.verdict) {
                    verdicts.push(answer.verdict);
                }
            });
        }
        let targets = by_target.into_pairs();
        let open = targets.iter().filter(|(_, verdicts)| verdicts.as_slice() == [Verdict::Pass]).count();
        let shut: Vec<&Space> =
            targets.iter().filter(|(_, verdicts)| verdicts.as_slice() == [Verdict::Stop]).map(|(target, _)| target).collect();
        let mixed = targets.len() - open - shut.len();
        if open == 0 && mixed == 0 {
            return (Width::Shut, Space::default());
        }
        if shut.is_empty() && mixed == 0 {
            return (Width::All, Space::default());
        }
        if mixed > 0 {
            return (Width::Ports, Space::default());
        }
        (Width::Most, shut.into_iter().fold(Space::default(), |found, target| &found | target))
    }

    /// Where the road stops, piece by piece, each with the rules that stop it there: two rules shut two different networks, and each
    /// network is told its own.
    fn pieces(shut: &Space, answers: &[Answer<'_>]) -> Vec<Shut> {
        // Cut along no mark, a space falls into its runs: one piece each.
        let pieces = shut.split(&BTreeSet::new());
        pieces
            .iter()
            .map(|piece| {
                let stopping =
                    answers.iter().filter(|answer| answer.verdict == Verdict::Stop && answer.cell.target.overlaps(piece));
                Shut { place: piece.address_text(), rules: Self::unique(stopping.filter_map(|answer| answer.rule)) }
            })
            .collect()
    }

    /// Cutting the space along the rules' bounds: finer is pointless, coarser would lie. For each protocol — first those no rule names —
    /// every caller with every callee on every run of ports.
    fn cells(journey: &Journey, rules: &[&Rule]) -> Vec<Cell> {
        let sources = journey.source.split(&Self::bounds(rules, |rule| &rule.source));
        let targets = journey.target.split(&Self::bounds(rules, |rule| &rule.target));
        let named: BTreeSet<&str> =
            rules.iter().map(|rule| rule.protocol.as_str()).filter(|protocol| !protocol.is_empty()).collect();
        let mut found = Vec::new();
        for protocol in std::iter::once("").chain(named) {
            let fitting: Vec<&Rule> =
                rules.iter().copied().filter(|rule| rule.protocol.is_empty() || rule.protocol == protocol).collect();
            let ports = Space::whole(Space::PORT_HIGH).split(&Self::bounds(&fitting, |rule| &rule.ports));
            for source in &sources {
                for target in &targets {
                    for port in &ports {
                        let cell = Cell {
                            source: source.clone(),
                            target: target.clone(),
                            protocol: protocol.to_string(),
                            ports: port.clone(),
                        };
                        found.push(cell);
                    }
                }
            }
        }
        found
    }

    /// Where the rules' conditions on `what` start and end.
    fn bounds(rules: &[&Rule], what: fn(&Rule) -> &Space) -> BTreeSet<u64> {
        rules.iter().flat_map(|rule| what(rule).bounds()).collect()
    }

    /// The fate of one piece: the first rule that covers it decides, and the policy when none does.
    fn decide<'r>(&self, cell: &Cell, rules: &[&'r Rule]) -> (Verdict, Option<&'r Rule>) {
        for rule in rules {
            if !rule.covers(cell) {
                continue;
            }
            // Every rule here decides — `may_touch` let no other through — so the first that covers the piece answers for it.
            if let Some(verdict) = rule.verdict() {
                return (verdict, Some(rule));
            }
        }
        (self.policy, None)
    }

    /// The pieces that pass are folded back into lines a human can read: first the ports of one caller to one callee by one rule, then the
    /// callers of the same ports. Sorted by whom, by which protocol, on which ports; the equal keep the order they were met in.
    fn openings<'a, 'r: 'a>(passed: impl Iterator<Item = &'a Answer<'r>>) -> Vec<Opening> {
        let mut by_ports: Ordered<(Space, Space, String, Option<RuleRef>), Space> = Ordered::new();
        for answer in passed {
            let cell = &answer.cell;
            let key =
                (cell.source.clone(), cell.target.clone(), cell.protocol.clone(), answer.rule.map(|rule| rule.reference.clone()));
            by_ports.update(key, |ports| *ports = &*ports | &cell.ports);
        }
        let mut by_source: Ordered<(Space, String, Space, Option<RuleRef>), Space> = Ordered::new();
        for ((source, target, protocol, reference), ports) in by_ports.into_pairs() {
            by_source.update((target, protocol, ports, reference), |found| *found = &*found | &source);
        }
        let mut found: Vec<Opening> = by_source
            .into_pairs()
            .into_iter()
            .map(|((target, protocol, ports, reference), source)| Opening {
                source: source.address_text(),
                target: target.address_text(),
                protocol: if protocol.is_empty() { Opening::ANY_PROTOCOL.to_string() } else { protocol },
                ports: ports.ports_text(),
                by_default: reference.is_none(),
                rules: reference.into_iter().collect(),
                source_spans: source,
                target_spans: target,
            })
            .collect();
        found.sort_by(|one, other| (&one.target, &one.protocol, &one.ports).cmp(&(&other.target, &other.protocol, &other.ports)));
        found
    }
}
