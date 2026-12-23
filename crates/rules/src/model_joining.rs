//! Joining the records that are known for certain to be one device: by the name a device gives itself, once per castle, or by the
//! atlas's word.

use super::builder::Builder;
use super::{Device, Seat};
use std::collections::{HashMap, HashSet};

impl Builder<'_> {
    /// Merges the records that are known for certain to be one device.
    pub(super) fn join(&self, devices: Vec<Device>) -> Vec<Device> {
        let mut groups = Self::named_once_per_segment(&devices);
        groups.extend(self.atlas.same().iter().map(|group| {
            let mut sorted = group.clone();
            sorted.sort();
            sorted
        }));
        let mut by_ip: HashMap<&str, usize> = HashMap::new();
        for (at, device) in devices.iter().enumerate() {
            for seat in &device.seats {
                by_ip.insert(seat.ip.as_str(), at);
            }
        }
        let mut joined = Vec::new();
        let mut taken: HashSet<String> = HashSet::new();
        for group in &groups {
            let mut parts: Vec<&Device> = group
                .iter()
                .filter_map(|ip| by_ip.get(ip.as_str()).and_then(|at| devices.get(*at)))
                .filter(|device| !taken.contains(&device.key))
                .collect();
            if parts.len() < 2 {
                continue;
            }
            taken.extend(parts.iter().map(|part| part.key.clone()));
            let seats: Vec<Seat> = parts.iter().flat_map(|part| part.seats.clone()).collect();
            // The name comes from whoever is online: when one self-given name has glued today's thing to a memory of yesterday's,
            // today's is the one to speak of.
            parts.sort_by_key(|part| !part.online());
            if let Some(first) = parts.first() {
                joined.push(Self::merged(first, &parts, seats));
            }
        }
        joined.extend(devices.into_iter().filter(|device| !taken.contains(&device.key)));
        joined
    }

    /// One device of several: the first one's key and the name it gives itself, the first name and kind any of them has.
    fn merged(first: &Device, parts: &[&Device], seats: Vec<Seat>) -> Device {
        let first_with = |pick: fn(&Device) -> &str| {
            parts.iter().map(|part| pick(part)).find(|text| !text.is_empty()).unwrap_or("").to_string()
        };
        Device {
            key: first.key.clone(),
            name: first_with(|part| &part.name),
            kind: first_with(|part| &part.kind),
            seats,
            calls: first.calls.clone(),
        }
    }

    /// A self-given name seen at most once per castle belongs to a single device. It is the self-given name, not the caption: a human
    /// may hand the same caption to two different things, and they must not glue together because of it.
    fn named_once_per_segment(devices: &[Device]) -> Vec<Vec<String>> {
        let mut by_name: Vec<(&str, Vec<&Device>)> = Vec::new();
        for device in devices.iter().filter(|device| !device.calls.is_empty() && device.segments().len() == 1) {
            match by_name.iter_mut().find(|(name, _)| *name == device.calls) {
                Some((_, found)) => found.push(device),
                None => by_name.push((&device.calls, vec![device])),
            }
        }
        let mut groups = Vec::new();
        for (_, found) in by_name {
            let segments: Vec<String> = found.iter().filter_map(|device| device.segments().into_iter().next()).collect();
            let distinct: HashSet<&String> = segments.iter().collect();
            if found.len() > 1 && distinct.len() == segments.len() {
                groups.push(found.iter().filter_map(|device| device.seats.first().map(|seat| seat.ip.clone())).collect());
            }
        }
        groups
    }
}
