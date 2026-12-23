//! Roads: who may start a connection, to where, and on which ports.
//!
//! A road is worked out from the firewall rules in their own order: the first rule that matches decides. The map asks "who may call", not
//! "which packets get through": established and related are the answer inside a conversation already begun, and they do not change a
//! road's width.
//!
//! The space of addresses and ports is cut into pieces along the rules' own boundaries. Every rule sees each piece whole, so the answer for
//! a piece is single and can be named exactly: "the whole network", or "only 192.168.40.107-192.168.40.108".
//!
//! What a rule never explained is called unread and is shown as such. A guess would look like a fact on the map without being one.
//!
//! Here are the values the page and the other rules read; the reading of rules is `reader`, a chain's answer `chain`, and one laying of
//! roads over a snapshot `builder`.

#[path = "roads_builder.rs"]
mod builder;
#[path = "roads_chain.rs"]
mod chain;
#[path = "roads_reader.rs"]
mod reader;
#[path = "roads_rule.rs"]
mod rule;

use crate::model::Network;
use crate::said::{Part, Said};
use crate::snapshot::{BadSnapshot, Snapshot};
use crate::spans::Space;
use builder::Builder;

/// How wide a road is. Codes: the words for them live in the dictionary (`road.width.<code>`), and the page draws each its own way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Width {
    /// Open to everyone, everywhere it leads, on every port.
    All,
    /// Open but for some of the places it leads to, and addresses are the only reason: `Road::shut` names them.
    Most,
    /// Open, but somewhere only in part: on some ports, by some protocols, or for some of those who call.
    Ports,
    /// Nobody may start a connection along it.
    Shut,
    /// A rule on the way was not understood: the road is unread, neither open nor shut.
    Puzzle,
}

impl Width {
    /// Every width.
    pub const EVERY: [Width; 5] = [Self::All, Self::Most, Self::Ports, Self::Shut, Self::Puzzle];

    /// The code, as the page and the dictionary know it.
    pub fn code(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Most => "most",
            Self::Ports => "ports",
            Self::Shut => "shut",
            Self::Puzzle => "puzzle",
        }
    }
}

/// The router's table a rule stands in. Each table numbers its rules apart, so `*7` of one and `*7` of the other are two different rules:
/// an id names a rule only together with its table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Table {
    /// The filter: who may pass.
    Filter,
    /// The address translation: who gets another name on the way.
    Nat,
}

impl Table {
    /// Every table whose rules the map shows.
    pub const EVERY: [Table; 2] = [Self::Filter, Self::Nat];

    /// The table's path, as the snapshot keeps it.
    pub fn path(self) -> &'static str {
        match self {
            Self::Filter => "ip/firewall/filter",
            Self::Nat => "ip/firewall/nat",
        }
    }

    /// The same path as the router's terminal takes it: `/ip firewall nat`.
    pub fn menu(self) -> String {
        format!("/{}", self.path().replace('/', " "))
    }
}

/// A rule as the details show it: what opened the road and how often it fired.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RuleRef {
    /// The table it stands in.
    pub table: Table,
    /// Its row in the router's table, counted from 0 over every chain.
    pub index: usize,
    /// What it does: accept, drop, masquerade…
    pub action: String,
    /// Its caption; "" when it has none.
    pub comment: String,
    /// How many packets it has caught.
    pub packets: i64,
    /// The router's own id for the rule in its table (*1A). It is how a human finds and removes it; "" when the router gave none.
    pub id: String,
}

impl RuleRef {
    /// It never fired once.
    pub fn dead(&self) -> bool {
        self.packets == 0
    }
}

/// What travels the road: from where, to where, by which protocol and on which ports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opening {
    /// Who may call, as the map says addresses (`Space::address_text`).
    pub source: String,
    /// Whom they may call.
    pub target: String,
    /// The protocol the rule names; `ANY_PROTOCOL` when it names none.
    pub protocol: String,
    /// The ports, as the map says them (`Space::ports_text`).
    pub ports: String,
    /// Open not by a rule but by the absence of one.
    pub by_default: bool,
    /// The rule that opened it; none when it is open by default.
    pub rules: Vec<RuleRef>,
    /// The same callers as numbers: this is how the map decides whether one device sees this road at all.
    pub source_spans: Space,
    /// The same callees as numbers.
    pub target_spans: Space,
}

impl Opening {
    /// What the protocol of an opening is called when no rule names one. A code: the words for it are `space.any`.
    pub const ANY_PROTOCOL: &'static str = "any";

    /// Opened by a rule that never fired once: such a road grows over with moss.
    pub fn dead(&self) -> bool {
        !self.rules.is_empty() && self.rules.iter().all(RuleRef::dead)
    }
}

/// One piece of where a road does not reach, and the rules that shut it there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shut {
    /// The piece, as the map says addresses. Python called it `where`, which Rust keeps for itself.
    pub place: String,
    /// The rules that shut it there.
    pub rules: Vec<RuleRef>,
}

/// A road from a castle to another, to the internet or to the router: how wide it is, what travels it, and which rules made it so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Road {
    /// The castle it starts from.
    pub source: String,
    /// Where it leads: a castle, `Roads::INTERNET` or `Roads::ROUTER`.
    pub target: String,
    /// How wide it is.
    pub width: Width,
    /// What travels it, sorted by where to, by which protocol, on which ports.
    pub openings: Vec<Opening>,
    /// Open not by a rule but by the absence of one: RouterOS forward lets through by default.
    pub by_default: bool,
    /// Rules we could not read.
    pub puzzles: Vec<RuleRef>,
    /// srcnat rules: whoever is called will see the router, not the guest.
    pub renamed: Vec<RuleRef>,
    /// Where this road does not reach, when addresses are the only reason: piece by piece.
    pub shut: Vec<Shut>,
    /// The rules that shut this road. Empty means there was nothing to shut: nobody opened it.
    pub shut_by: Vec<RuleRef>,
}

impl Road {
    /// A road of this width with nothing on it yet: no openings and no rules.
    pub fn new(source: &str, target: &str, width: Width) -> Self {
        Self {
            source: source.to_string(),
            target: target.to_string(),
            width,
            openings: Vec::new(),
            by_default: false,
            puzzles: Vec::new(),
            renamed: Vec::new(),
            shut: Vec::new(),
            shut_by: Vec::new(),
        }
    }

    /// Where this road does not reach, in one line.
    pub fn shut_to(&self) -> String {
        self.shut.iter().map(|piece| piece.place.as_str()).collect::<Vec<_>>().join(", ")
    }

    /// Everything that opens the road never fired: on the map it grows over with moss.
    pub fn dead(&self) -> bool {
        !self.openings.is_empty() && self.openings.iter().all(Opening::dead)
    }

    /// The short signs by the road: protocols and ports, without repeats, in the order of its openings.
    ///
    /// When everything is open the sign is pointless: the width of the road already says so.
    pub fn signs(&self) -> Vec<Said> {
        if matches!(self.width, Width::All | Width::Shut | Width::Puzzle) {
            return Vec::new();
        }
        let mut seen: Vec<Said> = Vec::new();
        for opening in &self.openings {
            let protocol: Part = if opening.protocol == Opening::ANY_PROTOCOL {
                Said::of(&format!("space.{}", opening.protocol)).into()
            } else {
                opening.protocol.clone().into()
            };
            let sign = if opening.ports == Space::ANY_PORT {
                Said::of("sign.protocol").with("protocol", protocol)
            } else {
                Said::of("sign.protocol-ports").with("protocol", protocol).with("ports", &opening.ports)
            };
            if !seen.contains(&sign) {
                seen.push(sign);
            }
        }
        seen
    }
}

/// What a finding is about. Codes: the finding says itself from the dictionary's `find.<code>`, the text for agents labels it with
/// `find.kind.<code>`, and the page's journal counts it under `find.short.<code>` and explains it with `find.why.<code>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FindingKind {
    /// A road open because no rule speaks of it: RouterOS lets through by default.
    NoRule,
    /// A road opened only by rules that never fired.
    Mossy,
    /// A road whose callers change their name on the way: whoever is called sees the router, not the guest.
    Renamed,
    /// Rules that never fired once.
    DeadRule,
    /// Rules switched off.
    SwitchedOff,
    /// Rules whose addresses hold nobody: an empty address list, or two conditions that share no address.
    NobodyRule,
    /// Rules with a condition or an action the map does not know.
    Puzzle,
}

impl FindingKind {
    /// Every kind, in the order the journal tells them.
    pub const EVERY: [FindingKind; 7] =
        [Self::NoRule, Self::Mossy, Self::Renamed, Self::DeadRule, Self::SwitchedOff, Self::NobodyRule, Self::Puzzle];

    /// The code, as the page and the dictionary know it.
    pub fn code(self) -> &'static str {
        match self {
            Self::NoRule => "no-rule",
            Self::Mossy => "mossy",
            Self::Renamed => "renamed",
            Self::DeadRule => "dead-rule",
            Self::SwitchedOff => "switched-off",
            Self::NobodyRule => "nobody-rule",
            Self::Puzzle => "puzzle",
        }
    }

    /// The key of the finding's phrase: the code under `find.`, one fact for both.
    fn key(self) -> String {
        format!("find.{}", self.code())
    }
}

/// Something for the journal: worth a human's eye, even if the router is happy with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    /// What it is about.
    pub kind: FindingKind,
    /// What the journal says, before it knows the language.
    pub said: Said,
    /// The rules it speaks of.
    pub rules: Vec<RuleRef>,
    /// The ends of the road it speaks of, where it starts and where it leads; `None` when it speaks of rules alone.
    pub road: Option<(String, String)>,
}

/// Every road of one snapshot, and what the journal should say about them.
#[derive(Debug, Clone, PartialEq)]
pub struct Roads {
    /// When the snapshot was taken.
    pub taken: String,
    /// From every castle of ours to every other, to the internet and to the router, in the order of the castles.
    pub roads: Vec<Road>,
    /// What is worth a human's eye.
    pub findings: Vec<Finding>,
    /// What we set aside, and why. Passing over it in silence is not allowed.
    pub notes: Vec<Said>,
}

impl Roads {
    /// The end every castle has a road to beyond the house. A key, not a name: the words are in the dictionary.
    pub const INTERNET: &'static str = "internet";
    /// The end every castle has a road to inside the house: the router itself.
    pub const ROUTER: &'static str = "router";
    /// A third end that is no end at all: a shout addressed to everybody and to nobody. No castle stands there, no road leads there, and
    /// no cart ever sets out for it.
    pub const SHOUT: &'static str = "shout";

    /// The roads of one snapshot over its castles. A table the rules need that the snapshot cannot give as the map knows it is a refusal,
    /// never a road drawn over a hole.
    pub fn of(snapshot: &Snapshot, network: &Network) -> Result<Self, BadSnapshot> {
        Builder::new(snapshot, network)?.build()
    }

    /// The road from `source` to `target`; `None` when there is none.
    pub fn between(&self, source: &str, target: &str) -> Option<&Road> {
        self.roads.iter().find(|road| road.source == source && road.target == target)
    }
}

#[cfg(test)]
#[path = "roads_tests.rs"]
mod tests;
