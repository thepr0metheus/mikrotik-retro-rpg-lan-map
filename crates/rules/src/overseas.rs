//! Who is out there beyond the sea.
//!
//! A walk out of the island ends at a number, and a number says nothing: 142.251.151.6 and 213.157.200.141 look alike, and one of them is
//! somebody watching YouTube. There are two ways to tell who is at the far end, and they are not equally sure.
//!
//! The router resolved a name for most of them, and a name is a fact: whatever answers to rr2.sn-h5bupjvh-ucnr.googlevideo.com is YouTube,
//! wherever it happens to stand — in Google's own network or in a cache at the provider next door, which is exactly where that one stood.
//! So names are asked first, and they are asked from the end: a house owns a domain and everything under it.
//!
//! What the router never resolved leaves nothing but the address, and an address is read by the water it floats in. Blocks are bought,
//! sold and re-let, so this is a guess by range and the map says so out loud: not "Google" but "somewhere in Google". A house here is
//! never a person and never a page — only who keeps the machine that answers.

use crate::addresses::{Address, Network};
use crate::letters::Letters;
use serde_json::{Value, json};
use std::cmp::Reverse;
use std::collections::BTreeMap;

#[path = "overseas_houses.rs"]
mod houses;

pub use houses::House;

/// How the far end came to be known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// By the name the router gave just now: a fact.
    Name,
    /// By a name he gave this address before: a guess.
    Memory,
    /// By the range the address lies in: a guess as well.
    Block,
}

impl By {
    /// Its code, as the page reads it.
    pub fn code(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Memory => "memory",
            Self::Block => "block",
        }
    }
}

/// Who is at the far end, and how that came to be known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Whose {
    /// The house; `None` when neither the name nor the address tells.
    pub house: Option<&'static str>,
    /// Whether it is a guess: a remembered name, a block, or nobody found at all.
    pub guessed: bool,
    /// How the house came to be known; `None` when it did not.
    pub by: Option<By>,
}

impl Whose {
    /// As the page reads it beside a walk: `{"house", "guessed", "by"}`.
    pub fn payload(&self) -> Value {
        // absent-ok: nobody at the far end is an empty house known in no way, as the page has always read it.
        json!({"house": self.house.unwrap_or(""), "guessed": self.guessed, "by": self.by.map_or("", By::code)})
    }
}

/// The table of who is out there, and the reading of a name or an address against it.
///
/// Nobody types into it. It used to take a reader's own entries on top of the map's, and the one reader it had kept nothing but copies of
/// the map's own there: what a person wants from this is the answer, not a form. What the table does not know, the router's own answers —
/// now or remembered — are left to say.
#[derive(Debug, Clone)]
pub struct Overseas {
    /// A domain ending → whose it is.
    under: BTreeMap<String, &'static str>,
    /// The waters, narrowest first, so that a street inside a district answers before the district does.
    waters: Vec<(Network, &'static str)>,
}

impl Default for Overseas {
    fn default() -> Self {
        Self::new()
    }
}

impl Overseas {
    /// Second-level labels a country lets the public register under: bbc.co.uk, not co.uk.
    pub const SHARED: [&'static str; 10] = ["co", "com", "net", "org", "gov", "edu", "ac", "or", "ne", "go"];

    /// The table, built once from `House::ALL`.
    pub fn new() -> Self {
        let mut under = BTreeMap::new();
        let mut waters = Vec::new();
        for house in &House::ALL {
            for ending in house.names {
                under.insert(ending.trim_matches('.').to_lowercase(), house.name);
            }
            // Every block is a network written as one: a test reads each of them, so none is passed over here unseen.
            waters.extend(house.blocks.iter().filter_map(|block| Network::parse(block).ok()).map(|block| (block, house.name)));
        }
        // Narrowest first; blocks of one width keep the order the table gives them.
        waters.sort_by_key(|(block, _)| Reverse(block.prefix()));
        Self { under, waters }
    }

    /// The waters and whose each is, narrowest first.
    pub fn waters(&self) -> &[(Network, &'static str)] {
        &self.waters
    }

    /// The part of a name somebody registered: `http-intake.logs.us5.datadoghq.com` is datadoghq.com's.
    ///
    /// Read by rule rather than from the public suffix list, and the rule is plain: the last two labels, or three under a country's shared
    /// second level. It errs on the odd registry, and errs visibly — a name is still shown, only grouped a label too wide.
    pub fn domain(name: &str) -> String {
        let bare = Self::bare(name);
        let labels: Vec<&str> = bare.split('.').collect();
        let country = labels.last().is_some_and(|last| Letters::len(last) == 2);
        let shared = labels.iter().rev().nth(1).is_some_and(|second| Self::SHARED.contains(second));
        Self::last(&labels, if labels.len() >= 3 && country && shared { 3 } else { 2 })
    }

    /// A name as the table reads it: no spaces or dots at its ends, small letters.
    fn bare(name: &str) -> String {
        Letters::strip(name).trim_matches('.').to_lowercase()
    }

    /// The last `count` labels, as one name.
    fn last(labels: &[&str], count: usize) -> String {
        labels.iter().skip(labels.len().saturating_sub(count)).copied().collect::<Vec<_>>().join(".")
    }

    // --- who is at the far end ----------------------------------------------------------------

    /// Whose this name is, read from its end; `None` when nobody claims it.
    ///
    /// The router writes a resolved name with the root dot on it, and a house owns everything under its domain, so both are trimmed away
    /// one label at a time.
    pub fn by_name(&self, name: &str) -> Option<&'static str> {
        let bare = Self::bare(name);
        let labels: Vec<&str> = bare.split('.').collect();
        (0..labels.len().saturating_sub(1))
            .find_map(|cut| labels.get(cut..).and_then(|ending| self.under.get(&ending.join(".")).copied()))
    }

    /// Whose water this address floats in; `None` when nobody's, or when it is no address. A guess by range: blocks change hands.
    pub fn by_block(&self, address: &str) -> Option<&'static str> {
        let one = Address::parse(Letters::strip(address))?;
        self.waters.iter().find(|(block, _)| block.contains(&one)).map(|(_, name)| *name)
    }

    /// Who is at the far end, and how that came to be known.
    ///
    /// `by` says how: by the name the router gave just now, which is a fact; by a name he gave this address before (`remembered`), a
    /// guess; by the range the address lies in, a guess as well. A remembered name still outranks a block: it was given to this very
    /// address, the block only to the street it stands in.
    pub fn whose(&self, name: &str, address: &str, remembered: bool) -> Whose {
        if let Some(house) = self.by_name(name) {
            return Whose { house: Some(house), guessed: remembered, by: Some(if remembered { By::Memory } else { By::Name }) };
        }
        let house = self.by_block(address);
        Whose { house, guessed: true, by: house.map(|_| By::Block) }
    }
}

#[cfg(test)]
#[path = "overseas_tests.rs"]
mod tests;
