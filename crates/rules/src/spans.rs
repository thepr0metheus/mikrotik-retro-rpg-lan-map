//! Runs of numbers: an address and a port are both numbers, and a condition is a set of runs.
//!
//! They have to be counted exactly. "open to 192.168.40.107-192.168.40.108" and "open to the whole network" look different on the map, and
//! the difference comes from intersecting runs rather than from a guess.

use crate::addresses::Network;
use crate::letters::Letters;
use crate::said::Said;
use std::collections::BTreeSet;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr};
use std::ops::{BitAnd, BitOr, Sub};
use std::str::FromStr;

#[path = "spans_integer.rs"]
mod integer;

pub(crate) use integer::Integer;

/// A condition we did not understand. Better said out loud than counted by guesswork.
#[derive(Debug, Clone, PartialEq)]
pub struct Unclear {
    /// What was not understood, as a phrase: it is told in the reader's language, at the edge.
    pub said: Said,
}

impl Unclear {
    fn of(key: &str, text: &str) -> Self {
        Self { said: Said::of(key).with("text", text) }
    }
}

impl fmt::Display for Unclear {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.said.key())
    }
}

impl std::error::Error for Unclear {}

/// A set of runs, closed at both ends. An empty set means "nothing matches". A number is an IPv4 address or a port: both fit in 32 bits.
#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub struct Space {
    /// Sorted, each running forwards, none touching the next.
    spans: Vec<(u32, u32)>,
}

impl Space {
    /// The last port.
    pub const PORT_HIGH: u32 = 65535;
    /// The last IPv4 address.
    pub const ADDRESS_HIGH: u32 = u32::MAX;
    /// What a set of addresses is called when there is nobody to name. A code, not a word: the language it is said in is chosen much
    /// later, at the edge.
    pub const NOBODY: &'static str = "nobody";
    /// What a set of ports is called when it holds none: a code.
    pub const NO_PORTS: &'static str = "no-ports";
    /// What the set of every port is called: a code.
    pub const ANY_PORT: &'static str = "any-port";

    // --- how to get one -------------------------------------------------------------------------------------------------------------

    /// The set of these runs, joined where they touch. A run that runs backwards is not understood: the first such, in sorted order, is
    /// named.
    pub fn of(spans: impl IntoIterator<Item = (u32, u32)>) -> Result<Self, Unclear> {
        let spans: Vec<(u32, u32)> = spans.into_iter().collect();
        if let Some((low, high)) = spans.iter().filter(|(low, high)| high < low).min() {
            let said = Said::of("span.backwards").with("low", i64::from(*low)).with("high", i64::from(*high));
            return Err(Unclear { said });
        }
        Ok(Self::merged(spans))
    }

    /// Runs that each run forwards, sorted and joined where they touch or overlap.
    fn merged(mut spans: Vec<(u32, u32)>) -> Self {
        spans.sort_unstable();
        let mut merged: Vec<(u32, u32)> = Vec::with_capacity(spans.len());
        for (low, high) in spans {
            match merged.last_mut() {
                Some(last) if u64::from(low) <= u64::from(last.1) + 1 => last.1 = last.1.max(high),
                _ => merged.push((low, high)),
            }
        }
        Self { spans: merged }
    }

    /// Every number from 0 to `high`: every address up to `ADDRESS_HIGH`, every port up to `PORT_HIGH`.
    pub fn whole(high: u32) -> Self {
        Self { spans: vec![(0, high)] }
    }

    /// `192.168.88.200`, `192.168.20.0/24`, `192.168.40.107-192.168.40.108`, comma separated.
    ///
    /// `!192.168.88.0/24` means "everything but": the router reads it the same way.
    pub fn addresses(text: &str) -> Result<Self, Unclear> {
        if let Some(rest) = Letters::strip(text).strip_prefix('!') {
            return Ok(&Self::whole(Self::ADDRESS_HIGH) - &Self::addresses(rest)?);
        }
        let mut spans = Vec::new();
        for part in Self::parts(text)? {
            spans.push(if let Some((low, high)) = part.split_once('-') {
                (Self::ip(low)?, Self::ip(high)?)
            } else if part.contains('/') {
                Self::network(part)?
            } else {
                (Self::ip(part)?, Self::ip(part)?)
            });
        }
        Self::of(spans)
    }

    /// `445`, `8100-8199`, `25565,25566`. Empty means any port, `!445` means any but that.
    pub fn ports(text: &str) -> Result<Self, Unclear> {
        let stripped = Letters::strip(text);
        if stripped.is_empty() {
            return Ok(Self::whole(Self::PORT_HIGH));
        }
        if let Some(rest) = stripped.strip_prefix('!') {
            return Ok(&Self::whole(Self::PORT_HIGH) - &Self::ports(rest)?);
        }
        let mut spans = Vec::new();
        for part in Self::parts(text)? {
            // `8100-` is the one port 8100, as Python's `partition` and `high or low` read it.
            let (low, high) = part.split_once('-').unwrap_or((part, ""));
            let high = if high.is_empty() { low } else { high };
            spans.push((u32::from(Self::port(low)?), u32::from(Self::port(high)?)));
        }
        Self::of(spans)
    }

    /// The parts of a condition, each without the spaces around it. A negation inside, or an empty part, is not understood.
    fn parts(text: &str) -> Result<Vec<&str>, Unclear> {
        if text.contains('!') {
            return Err(Unclear::of("span.negated", text));
        }
        let parts: Vec<&str> = text.split(',').map(Letters::strip).collect();
        if parts.iter().any(|part| part.is_empty()) {
            return Err(Unclear::of("span.empty-part", text));
        }
        Ok(parts)
    }

    /// One IPv4 address, as Python's `IPv4Address` reads it once the spaces around it are gone.
    fn ip(text: &str) -> Result<u32, Unclear> {
        Ipv4Addr::from_str(Letters::strip(text)).map(u32::from).map_err(|_| Unclear::of("span.not-address", text))
    }

    /// An IPv4 network, the host's bits forgiven, as its first and last address.
    fn network(text: &str) -> Result<(u32, u32), Unclear> {
        let refused = || Unclear::of("span.not-network", text);
        let network = Network::parse(Letters::strip(text)).map_err(|_| refused())?;
        let IpAddr::V4(first) = network.first() else {
            return Err(refused());
        };
        // absent-ok: a shift by the whole width is the prefix 32, whose host part is nothing.
        let hosts = u32::MAX.checked_shr(u32::from(network.prefix())).unwrap_or(0);
        Ok((u32::from(first), u32::from(first) | hosts))
    }

    /// One port: a whole number as Python's `int()` reads it once the spaces around it are gone, from 0 to 65535.
    fn port(text: &str) -> Result<u16, Unclear> {
        let number = Integer::read(Letters::strip(text)).ok_or_else(|| Unclear::of("span.not-port", text))?;
        u16::try_from(number).map_err(|_| Unclear::of("span.port-out-of-range", text))
    }

    // --- how to count with one ------------------------------------------------------------------------------------------------------

    /// Its runs: sorted, each closed at both ends, none touching the next.
    pub fn spans(&self) -> &[(u32, u32)] {
        &self.spans
    }

    /// Whether nothing matches.
    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    /// Whether it holds `number`.
    pub fn contains(&self, number: u32) -> bool {
        self.spans.iter().any(|&(low, high)| (low..=high).contains(&number))
    }

    /// Whether the two share a number: what `&` leaves of them is not empty.
    pub fn overlaps(&self, other: &Space) -> bool {
        self.spans
            .iter()
            .any(|&(low, high)| other.spans.iter().any(|&(other_low, other_high)| low.max(other_low) <= high.min(other_high)))
    }

    /// How many numbers it holds: the whole of IPv4 is 2³².
    pub fn size(&self) -> u64 {
        self.spans.iter().map(|&(low, high)| u64::from(high - low) + 1).sum()
    }

    // --- how to cut one -------------------------------------------------------------------------------------------------------------

    /// Where a condition starts or ends: the space is cut along exactly these marks. The mark after the last address is 2³².
    pub fn bounds(&self) -> BTreeSet<u64> {
        self.spans.iter().flat_map(|&(low, high)| [u64::from(low), u64::from(high) + 1]).collect()
    }

    /// Pieces each of which every rule either sees whole or does not see at all.
    pub fn split(&self, marks: &BTreeSet<u64>) -> Vec<Space> {
        let mut pieces = Vec::new();
        for &(low, high) in &self.spans {
            let mut start = low;
            // A mark past every address cuts nothing: no run reaches it.
            for mark in marks.iter().filter_map(|mark| u32::try_from(*mark).ok()) {
                if start < mark && mark <= high {
                    pieces.push(Space { spans: vec![(start, mark - 1)] });
                    start = mark;
                }
            }
            pieces.push(Space { spans: vec![(start, high)] });
        }
        pieces
    }

    // --- how to say one out loud ----------------------------------------------------------------------------------------------------

    /// The addresses, run by run, `, ` between them; `NOBODY` when there are none.
    pub fn address_text(&self) -> String {
        if self.spans.is_empty() {
            return Self::NOBODY.to_string();
        }
        self.spans.iter().map(|&(low, high)| Self::block(low, high)).collect::<Vec<_>>().join(", ")
    }

    /// A whole network is called a network, one address an address, a handful from-to.
    ///
    /// `192.168.20.10/31` is formally right, but it hides that these are two neighbours: a run is a network from a /24 up.
    fn block(low: u32, high: u32) -> String {
        if low == high {
            return Ipv4Addr::from(low).to_string();
        }
        let size = u64::from(high - low) + 1;
        if size.is_power_of_two() && u64::from(low).is_multiple_of(size) && size >= 256 {
            return format!("{}/{}", Ipv4Addr::from(low), 32 - size.trailing_zeros());
        }
        format!("{}-{}", Ipv4Addr::from(low), Ipv4Addr::from(high))
    }

    /// The ports, run by run, `, ` between them; `NO_PORTS` when there are none, `ANY_PORT` when it is every one.
    pub fn ports_text(&self) -> String {
        match self.spans.as_slice() {
            [] => Self::NO_PORTS.to_string(),
            [(0, Self::PORT_HIGH)] => Self::ANY_PORT.to_string(),
            spans => spans
                .iter()
                .map(|&(low, high)| if low == high { low.to_string() } else { format!("{low}-{high}") })
                .collect::<Vec<_>>()
                .join(", "),
        }
    }
}

/// What both hold.
impl BitAnd for &Space {
    type Output = Space;

    fn bitand(self, other: &Space) -> Space {
        let mut found = Vec::new();
        for &(low, high) in &self.spans {
            for &(other_low, other_high) in &other.spans {
                let (start, stop) = (low.max(other_low), high.min(other_high));
                if start <= stop {
                    found.push((start, stop));
                }
            }
        }
        Space::merged(found)
    }
}

/// What either holds.
impl BitOr for &Space {
    type Output = Space;

    fn bitor(self, other: &Space) -> Space {
        Space::merged(self.spans.iter().chain(&other.spans).copied().collect())
    }
}

/// What the first holds and the second does not.
impl Sub for &Space {
    type Output = Space;

    fn sub(self, other: &Space) -> Space {
        let mut found = Vec::new();
        for &(low, high) in &self.spans {
            let mut pieces = vec![(low, high)];
            for &(other_low, other_high) in &other.spans {
                let mut next = Vec::new();
                for (start, stop) in pieces {
                    if other_high < start || other_low > stop {
                        next.push((start, stop));
                        continue;
                    }
                    if start < other_low {
                        next.push((start, other_low - 1));
                    }
                    if other_high < stop {
                        next.push((other_high + 1, stop));
                    }
                }
                pieces = next;
            }
            found.extend(pieces);
        }
        Space::merged(found)
    }
}

/// As Python's `repr` wrote it: `Space([(0, 255)])`.
impl fmt::Debug for Space {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "Space({:?})", self.spans)
    }
}

#[cfg(test)]
#[path = "spans_tests.rs"]
mod tests;
