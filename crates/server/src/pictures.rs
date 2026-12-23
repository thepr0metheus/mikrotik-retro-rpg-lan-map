//! The snapshots the map is drawn from: the latest, and the ones kept on the shelf; and the picture the page draws from one of them, the
//! same picture told in words, and who the house goes to out there. No snapshot means the map says so, rather than draw emptiness.

use crate::app::App;
use crate::failure::{Failure, Refusal};
use crate::merge::Merge;
use files::log::Log;
use files::{ContainersFile, Snapshots};
use rules::atlas::Atlas;
use rules::containers::Containers;
use rules::destinations::Destinations;
use rules::gate::Gate;
use rules::model::Network;
use rules::overseas::Overseas;
use rules::scribe::Scribe;
use rules::specs::{Card, CardText, Labelled, Specs};
use rules::view::View;
use rules::{Iso, Said, Snapshot, Tongue};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The pictures of one app.
pub struct Pictures<'a> {
    app: &'a App,
}

impl<'a> Pictures<'a> {
    /// How old a snapshot may be when somebody opens the map, in seconds. Nothing on a schedule asks the router, so an older one the page
    /// asks anew by itself, as the Refresh button does.
    pub const ASK_AFTER: f64 = 600.0;

    /// The pictures of `app`.
    pub fn of(app: &'a App) -> Self {
        Self { app }
    }

    /// A snapshot from disk, or the refusal that says why there is none to look at.
    pub fn opened(path: &Path) -> Result<Snapshot, Refusal> {
        if !path.is_file() {
            return Err(Refusal::new(503, Said::of("refuse.no-snapshot-yet")));
        }
        Snapshots::read(path)
            .map_err(|error| Refusal::new(500, Said::of("refuse.snapshot-unreadable").with("why", error.words())))
    }

    /// The latest snapshot, or why there is none.
    pub fn latest(&self) -> Result<Snapshot, Refusal> {
        Self::opened(self.app.stores.snapshots.latest())
    }

    /// The latest snapshot and the network the map draws from it, the atlas's names on it; or why there is none.
    pub fn network(&self) -> Result<Result<(Snapshot, Network), Refusal>, Failure> {
        let atlas: Atlas = self.app.stores.atlas.read()?;
        match self.latest() {
            Ok(snapshot) => {
                let network = Network::of(&snapshot, &atlas)?;
                Ok(Ok((snapshot, network)))
            }
            Err(refusal) => Ok(Err(refusal)),
        }
    }

    /// The container watcher's latest reading of the host, as old as it is now.
    pub fn containers(&self) -> Containers {
        Containers::new(ContainersFile::new(&self.app.stores.data).read(), self.app.now())
    }

    /// The snapshot asked for — the latest, or one kept on the shelf by its file's name — and the one before it, when there is one: what
    /// changed is worked out against it.
    fn chosen(&self, at: &str) -> Result<(Snapshot, Option<Snapshot>), Failure> {
        let snapshots = &self.app.stores.snapshots;
        let (path, before) = if at.is_empty() {
            (snapshots.latest().to_path_buf(), Some(snapshots.before()))
        } else {
            let kept = snapshots.kept();
            let named = |path: &&PathBuf| path.file_name().and_then(|name| name.to_str()) == Some(at);
            let Some((index, path)) = kept.iter().enumerate().find(|(_, path)| named(path)) else {
                return Err(Refusal::new(404, Said::of("refuse.no-such-snapshot")).into());
            };
            let before = index.checked_sub(1).and_then(|older| kept.get(older)).cloned();
            (path.clone(), before)
        };
        let snapshot = Self::opened(&path)?;
        let before = match before.filter(|before| before.is_file()) {
            Some(before) => Some(Snapshots::read(&before)?),
            None => None,
        };
        Ok((snapshot, before))
    }

    /// The picture the page draws, in `tongue`: the view of the snapshot asked for, each device with its card in words, DSM's gate told
    /// against the very roads, and whether the page should ask for a fresh snapshot on opening. The gate's rules are the watcher's latest
    /// reading, whichever snapshot of the router is looked at.
    pub fn lump(&self, at: &str, tongue: &Tongue) -> Result<Value, Failure> {
        let (snapshot, before) = self.chosen(at)?;
        let atlas = self.app.stores.atlas.read()?;
        let memory = self.app.memory.memory();
        let overseas = Overseas::new();
        let view = View::of(&snapshot, &atlas, &self.app.sprites, before.as_ref(), tongue, &overseas, &memory)?;
        let gate = Gate::of(&self.containers(), view.network(), view.roads(), &self.app.hands.here.address());
        let payload = view.payload();
        let devices = self.carded(payload.get("devices"), tongue);
        let refresh_on_open = at.is_empty() && self.old(&snapshot);
        Ok(Merge::of(payload, json!({"devices": devices, "gate": gate.payload(tongue), "refresh_on_open": refresh_on_open})))
    }

    /// Each device with its card in words: the rows of what a line is and what it holds, none for no card; null when the cards do not
    /// read — that is not the same as nobody having written one.
    fn carded(&self, devices: Option<&Value>, tongue: &Tongue) -> Value {
        let specs: Option<Specs> = match self.app.stores.specs.read() {
            Ok(specs) => Some(specs),
            Err(error) => {
                Log::warning(format!("specs.json does not read: {error}"));
                None
            }
        };
        let nothing = Card::new();
        let devices = devices.and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        let carded: Vec<Value> = devices
            .iter()
            .map(|device| {
                let rows = specs.as_ref().map_or(Value::Null, |specs| {
                    let card = specs.found(&Self::keys_of(device)).map_or(&nothing, |(_, card)| card);
                    Value::from(CardText::new(card, tongue).rows().iter().map(Labelled::payload).collect::<Vec<Value>>())
                });
                Merge::of(device.clone(), json!({"specs": rows}))
            })
            .collect();
        Value::from(carded)
    }

    /// A device's keys as the lump writes them: its own, then the address of every seat.
    fn keys_of(device: &Value) -> Vec<&str> {
        let key = device.get("key").and_then(Value::as_str).into_iter();
        let seats = device.get("seats").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        key.chain(seats.iter().filter_map(|seat| seat.get("ip").and_then(Value::as_str))).collect()
    }

    /// The same picture in words. A drawing cannot be retold, so it comes from the same lump.
    pub fn story(&self, at: &str, tongue: &Tongue) -> Result<String, Failure> {
        Ok(Scribe::of(&self.lump(at, tongue)?, tongue).markdown())
    }

    /// Who the house is talking to out there: known, and how; and whoever is not known. From the snapshot the map itself is drawn from.
    /// Two empty lists may mean nobody is out there, or that there is nothing to look at — no snapshot, or no connection table in it — and
    /// those are told apart: `missing` says why, and is empty only when the lists are the truth.
    pub fn houses(&self, tongue: &Tongue) -> Result<Value, Failure> {
        let (snapshot, before) = match self.chosen("") {
            Ok(chosen) => chosen,
            Err(Failure::Refusal(refusal)) => return Ok(Destinations::default().houses("", &tongue.tell(&refusal.said))),
            Err(failure) => return Err(failure),
        };
        let atlas = self.app.stores.atlas.read()?;
        let memory = self.app.memory.memory();
        let overseas = Overseas::new();
        Ok(View::of(&snapshot, &atlas, &self.app.sprites, before.as_ref(), tongue, &overseas, &memory)?.houses())
    }

    /// Older than `ASK_AFTER`, or of no readable time: the page asks for a fresh one on opening.
    pub fn old(&self, snapshot: &Snapshot) -> bool {
        Iso::read(snapshot.taken()).is_none_or(|taken| self.app.now() - taken > Self::ASK_AFTER)
    }

    /// What lies on the shelf: the file name and when it was taken, freshest first. Any of them opens with `?at=<name>`.
    pub fn history(&self) -> Value {
        let kept: Vec<Value> = self
            .app
            .stores
            .snapshots
            .kept()
            .iter()
            .rev()
            .filter_map(|path| {
                let name = path.file_name()?.to_str()?;
                let stem = path.file_stem()?.to_str()?;
                Some(json!({"name": name, "taken": Self::when(stem)}))
            })
            .collect();
        json!({"kept": kept})
    }

    /// From a file name back into a time: 2026-09-20T08-25-23 → 2026-09-20T08:25:23.
    fn when(name: &str) -> String {
        match name.split_once('T') {
            Some((day, clock)) if !clock.is_empty() => format!("{day}T{}", clock.replace('-', ":")),
            _ => name.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_is_read_back_into_a_time() {
        assert_eq!(Pictures::when("2026-09-20T08-25-23+00-00"), "2026-09-20T08:25:23+00:00");
        assert_eq!(Pictures::when("2026-09-20T08-25-23"), "2026-09-20T08:25:23");
        assert_eq!(Pictures::when("odd"), "odd");
        assert_eq!(Pictures::when("odd-name-T"), "odd-name-T");
    }
}
