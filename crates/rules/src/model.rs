//! The picture of the network from one snapshot: castles, devices, and who lives in two.
//!
//! Facts come from the snapshot, names and looks from the atlas. No name means we say so — a name invented out of an address would look
//! like a fact without being one.
//!
//! Two addresses are counted as one device only when that is plain to see: either the atlas says so, or the name occurs exactly once in
//! each of two different networks. Five phones all called "iPhone" inside one castle never merge into one device.

#[path = "model_builder.rs"]
mod builder;
#[path = "model_joining.rs"]
mod joining;
#[path = "model_reading.rs"]
mod reading;
#[path = "model_sightings.rs"]
mod sightings;

use crate::addresses::{Address, Network as Range};
use crate::atlas::Atlas;
use crate::said::Said;
use crate::snapshot::{BadSnapshot, Snapshot};
use builder::Builder;

pub use reading::{Age, Netmap, Peer};

/// How a device made itself known. Codes: the words for them live in the dictionary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Seen {
    /// A DHCP lease.
    Lease,
    /// A record of the ARP table.
    Arp,
    /// A WireGuard peer.
    Peer,
    /// The address a netmap rule shows it as.
    Netmap,
}

impl Seen {
    /// The code, as the page and the dictionary know it.
    pub fn code(self) -> &'static str {
        match self {
            Self::Lease => "lease",
            Self::Arp => "arp",
            Self::Peer => "peer",
            Self::Netmap => "netmap",
        }
    }
}

/// A castle: one network of the house.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    /// The interface name: bridge_main, vlan20_lab.
    pub key: String,
    /// The atlas name, or the interface name when the atlas is silent.
    pub title: String,
    /// 192.168.88.0/24.
    pub network: String,
    /// The router's address in this network.
    pub gateway: String,
    /// The VLAN, when the interface is one.
    pub vlan: Option<i64>,
    /// One of ours: a road open out of it is a decision, not a discovery.
    pub trusted: bool,
    /// The address is handed out dynamically: the network appears with the VPN and leaves with it.
    pub temporary: bool,
    /// The interface lists this network belongs to: the firewall rules look at those.
    pub lists: Vec<String>,
    /// The network beyond the gate, when it is private: a yard on the map like the others, but not ours.
    pub outside: bool,
}

impl Segment {
    /// Whether the address lies in this network. A network written with its host's bits on holds nothing, as it never did.
    pub fn holds(&self, ip: &str) -> bool {
        let (Ok(range), Ok(one)) = (Range::parse(&self.network), ip.parse::<std::net::IpAddr>()) else {
            return false;
        };
        self.network.split('/').next() == Some(range.first().to_string().as_str()) && range.contains(&Address::from(one))
    }
}

/// A device's seat: its address inside one of the castles.
#[derive(Debug, Clone, PartialEq)]
pub struct Seat {
    /// Its address.
    pub ip: String,
    /// The castle's key.
    pub segment: String,
    /// Whether it is there now.
    pub online: bool,
    /// Where we learnt of it: a DHCP lease, the ARP table, the list of Wi-Fi clients.
    pub seen: Vec<Seen>,
    /// How long since we last met, in the router's own words: "1m36s", "never", "" — unknown.
    pub last: String,
}

/// A device: a house on the map, with a seat in each castle it is known in.
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    /// The MAC when it is known, otherwise the address.
    pub key: String,
    /// "" means it has no name.
    pub name: String,
    /// The atlas kind: nas, ups, printer…; "" is an ordinary house.
    pub kind: String,
    /// Its seats.
    pub seats: Vec<Seat>,
    /// What the device calls itself. Only this name can make two addresses one device: a human is free to repeat a caption, so a caption
    /// proves nothing.
    pub calls: String,
}

impl Device {
    /// Whether any of its seats is online.
    pub fn online(&self) -> bool {
        self.seats.iter().any(|seat| seat.online)
    }

    /// Every castle where the device has a known address — old leases included — in the order of its seats.
    pub fn segments(&self) -> Vec<String> {
        Self::unique(self.seats.iter())
    }

    /// The castles where the device is online now. An old lease is not a home.
    pub fn homes(&self) -> Vec<String> {
        Self::unique(self.seats.iter().filter(|seat| seat.online))
    }

    /// Lives in two networks right now, and so stands in the yard of each. Old leases cannot say this: a phone that moved from Home to the
    /// guests left a record in both networks while living in one.
    pub fn in_two_castles(&self) -> bool {
        self.homes().len() > 1
    }

    fn unique<'a>(seats: impl Iterator<Item = &'a Seat>) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for seat in seats {
            if !found.contains(&seat.segment) {
                found.push(seat.segment.clone());
            }
        }
        found
    }
}

/// The network beyond the gate: the one the house goes out through. It is never a castle. The rules there are not ours, we do not know
/// who lives there and we cannot govern it. It only appears when there is another private network out there.
#[derive(Debug, Clone, PartialEq)]
pub struct Outpost {
    /// The interface facing it.
    pub interface: String,
    /// Its network.
    pub network: String,
    /// Our own address in that network.
    pub ours: String,
    /// Who is in charge out there. Empty means the snapshot held no route table.
    pub gate: String,
    /// Who else the router has seen there: (address, MAC), sorted.
    pub neighbours: Vec<(String, String)>,
}

/// The network of one snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct Network {
    /// When the snapshot was taken.
    pub taken: String,
    /// The castles.
    pub segments: Vec<Segment>,
    /// The devices, sorted by their castles and keys.
    pub devices: Vec<Device>,
    /// What stayed unclear: an address outside every network, and whatever else is said aloud.
    pub puzzles: Vec<Said>,
    /// The network beyond the gate, when it is private. None means the internet starts there.
    pub outpost: Option<Outpost>,
}

impl Network {
    /// The interface list that faces out: whatever is behind it is no longer our network.
    pub const WAN_LIST: &'static str = "WAN";

    /// The picture of one snapshot named by an atlas. A table the map needs that the snapshot cannot give in the shape it knows is a
    /// refusal, never a picture with a hole in it.
    pub fn of(snapshot: &Snapshot, atlas: &Atlas) -> Result<Self, BadSnapshot> {
        let mut builder = Builder::new(snapshot, atlas)?;
        // Order matters: devices add to the puzzles, and the outpost looks at the same interfaces — so it is worked out last, once
        // everything else is read.
        let devices = builder.devices()?;
        let outpost = builder.outpost()?;
        Ok(Self {
            taken: snapshot.taken().to_string(),
            segments: builder.segments().to_vec(),
            devices,
            puzzles: builder.puzzles(),
            outpost,
        })
    }

    /// The device holding an address, by any of its seats.
    pub fn holder(&self, ip: &str) -> Option<&Device> {
        self.devices.iter().find(|device| device.seats.iter().any(|seat| seat.ip == ip))
    }
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
