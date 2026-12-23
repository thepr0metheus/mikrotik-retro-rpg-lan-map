//! A firewall rule as the map reads it, and the two questions it is asked: does it land on this road, and does it cover this piece of it.

use super::RuleRef;
use crate::said::Said;
use crate::spans::Space;
use std::collections::BTreeSet;

/// What a rule does to a new connection it covers. The chain's own codes: a road says them through its `Width`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Verdict {
    /// Let through.
    Pass,
    /// Stopped.
    Stop,
    /// The rule says something the map does not understand: unread.
    Puzzle,
}

impl Verdict {
    /// The actions that decide the fate of a connection, and how.
    const DECIDING: [(&'static str, Verdict); 3] = [("accept", Self::Pass), ("drop", Self::Stop), ("reject", Self::Stop)];

    /// What this action decides; `None` for one that decides nothing.
    pub(super) fn deciding(action: &str) -> Option<Self> {
        Self::DECIDING.iter().find(|(name, _)| *name == action).map(|(_, verdict)| *verdict)
    }
}

/// The interfaces a rule looks through: "these", or "any but these".
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Faces {
    /// The interfaces named.
    pub(super) names: BTreeSet<String>,
    /// "These" when true, "any but these" when false.
    pub(super) inside: bool,
}

impl Faces {
    /// Whether a road through `given` passes under the rule's eye.
    fn matches(&self, given: &BTreeSet<String>) -> bool {
        let shared = !self.names.is_disjoint(given);
        if self.inside { shared } else { !shared }
    }
}

/// One rule of a chain, read.
#[derive(Debug, Clone)]
pub(super) struct Rule {
    /// Its row in the router's table, counted from 0 over every chain.
    pub(super) index: usize,
    /// forward, input, srcnat…
    pub(super) chain: String,
    /// accept, drop, masquerade…
    pub(super) action: String,
    /// The rule as the details show it. Python called it `ref`, which Rust keeps for itself.
    pub(super) reference: RuleRef,
    /// Switched off: it decides nothing.
    pub(super) disabled: bool,
    /// The addresses it calls from.
    pub(super) source: Space,
    /// The addresses it calls to.
    pub(super) target: Space,
    /// The protocol it names; "" names none.
    pub(super) protocol: String,
    /// The ports it calls to.
    pub(super) ports: Space,
    /// The interfaces the rule looks through as a connection comes in. None means any.
    pub(super) comes_in: Option<Faces>,
    /// The interfaces the rule looks through as a connection goes out. None means any.
    pub(super) goes_out: Option<Faces>,
    /// Whether the rule decides the fate of a new connection.
    pub(super) starts_new: bool,
    /// Why the rule was set aside. Not empty means it takes no part in two castles talking.
    pub(super) aside: Vec<Said>,
    /// What we did not understand in the rule. Not empty makes the answer "unread".
    pub(super) unknown: Vec<Said>,
}

impl Rule {
    /// What the rule does to a connection it covers: unread when it says what we do not understand; `None` when it decides nothing and
    /// hands over to the next.
    pub(super) fn verdict(&self) -> Option<Verdict> {
        if !self.unknown.is_empty() {
            return Some(Verdict::Puzzle);
        }
        Verdict::deciding(&self.action)
    }

    /// Whether the rule decides anything at all.
    fn decides(&self) -> bool {
        self.verdict().is_some()
    }

    /// Whether the rule has a say about this road.
    pub(super) fn may_touch(&self, journey: &Journey) -> bool {
        if !self.aside.is_empty() || !self.starts_new || !self.decides() {
            return false;
        }
        self.touches(journey)
    }

    /// Whether the rule lands on this road by addresses and interfaces.
    pub(super) fn touches(&self, journey: &Journey) -> bool {
        if self.disabled {
            return false;
        }
        if !(self.source.overlaps(&journey.source) && self.target.overlaps(&journey.target)) {
            return false;
        }
        Self::interface(self.comes_in.as_ref(), &journey.comes_in) && Self::interface(self.goes_out.as_ref(), &journey.goes_out)
    }

    /// Whether interfaces the rule wants let a road through `given` pass: wanting none lets every one.
    fn interface(wanted: Option<&Faces>, given: &BTreeSet<String>) -> bool {
        wanted.is_none_or(|faces| faces.matches(given))
    }

    /// Whether the rule fits the piece. Pieces are cut so that "partly" cannot happen.
    pub(super) fn covers(&self, cell: &Cell) -> bool {
        if !self.protocol.is_empty() && self.protocol != cell.protocol {
            return false;
        }
        self.source.overlaps(&cell.source) && self.target.overlaps(&cell.target) && self.ports.overlaps(&cell.ports)
    }
}

/// One question: from which addresses to which, and through which interfaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Journey {
    /// Who would call.
    pub(super) source: Space,
    /// Whom they would call.
    pub(super) target: Space,
    /// The interfaces the call comes in through.
    pub(super) comes_in: BTreeSet<String>,
    /// The interfaces it goes out through; none when it goes to the router itself.
    pub(super) goes_out: BTreeSet<String>,
}

/// A piece of the space: addresses, protocol, ports. Its answer is always single.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Cell {
    /// Who calls.
    pub(super) source: Space,
    /// Whom.
    pub(super) target: Space,
    /// By which protocol; "" stands for every protocol no rule names.
    pub(super) protocol: String,
    /// On which ports.
    pub(super) ports: Space,
}
