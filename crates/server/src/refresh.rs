//! A fresh look at everything the map tells, answered only once it is written: `POST /api/refresh`.
//!
//! The map reads two snapshots, and neither is taken on a schedule: the router's, by the map itself; and the host's containers with DSM's
//! gate, by the container watcher — a service of its own, with no network and so no way to be called. Both are taken when somebody asks,
//! and this is the asking: the Refresh button, the page opened on a snapshot older than ten minutes, an agent before it reads. Nothing else
//! walks to the router, so its log is not filled with the map's logins.
//!
//! The router's snapshot the map takes itself, walking to the router. The watcher it asks with a note in the data folder they share,
//! data/containers.ask, and it waits for a snapshot taken after the note was left. Two guards keep many readers from becoming a crowd at
//! the router's door: one walk at a time, so whoever asks while a walk is under way waits for that very walk; and a snapshot younger than
//! half a minute counts as fresh and is not taken again.
//!
//! DSM's reverse proxy gives up on an answer after sixty seconds, so the watcher is waited for no longer than thirty: a watcher that stays
//! silent is said to be silent, not waited for forever.

use crate::app::App;
use crate::clock::Stopwatch;
use crate::failure::Failure;
use crate::pictures::Pictures;
use crate::walks::Walks;
use files::{ContainersFile, StoreError};
use rules::containers::Containers;
use rules::{Iso, Said, Tongue};
use serde_json::{Map, Value, json};
use std::thread;
use std::time::Duration;

/// Whether the watcher was asked for a round: left a note, needed none, or could not leave one, and why.
enum Noted {
    /// The note is left.
    Left,
    /// The watcher's snapshot is fresh already.
    NotNeeded,
    /// The note could not be left: why.
    Failed(Said),
}

/// One call of POST /api/refresh: both snapshots fresh, or the reason one is not.
pub struct Refresh<'a> {
    app: &'a App,
}

impl<'a> Refresh<'a> {
    /// A snapshot this young is fresh enough, in seconds: taken again, it would only cost the router a walk.
    const FRESH: f64 = 30.0;
    /// How often the map looks whether the watcher has written.
    const STEP: Duration = Duration::from_millis(500);

    /// The refresh of `app`.
    pub fn of(app: &'a App) -> Self {
        Self { app }
    }

    /// Both snapshots, as fresh as they could be made: `{"fresh", "snapshot", "containers"}`, and `error` when one is not fresh.
    pub fn run(&self, tongue: &Tongue) -> Result<Value, Failure> {
        let asked = self.app.now();
        let since = asked - Self::FRESH;
        // The note goes first, the walk second: the watcher's round and the router's walk overlap.
        let noted = self.note(since, asked);
        let snapshot = self.snapshot(since, tongue)?;
        let containers = self.containers(asked, &noted, tongue);
        let fresh = Self::is_fresh(&snapshot) && Self::is_fresh(&containers);
        let whys: Vec<String> = [&snapshot, &containers]
            .iter()
            .filter_map(|part| part.get("why").and_then(Value::as_str))
            .filter(|why| !why.is_empty())
            .map(str::to_string)
            .collect();
        let mut done = Map::new();
        done.insert("fresh".into(), Value::Bool(fresh));
        done.insert("snapshot".into(), snapshot);
        done.insert("containers".into(), containers);
        if !fresh {
            done.insert("error".into(), Value::from(whys.join("; ")));
        }
        Ok(Value::Object(done))
    }

    fn is_fresh(part: &Value) -> bool {
        part.get("fresh").and_then(Value::as_bool).is_some_and(|fresh| fresh)
    }

    /// A note asking the watcher for a round, unless its latest snapshot is fresh already.
    fn note(&self, since: f64, asked: f64) -> Noted {
        if Self::taken(&self.watched()).is_some_and(|taken| taken >= since) {
            return Noted::NotNeeded;
        }
        match ContainersFile::new(&self.app.stores.data).ask(&Iso::utc(asked)) {
            Ok(()) => Noted::Left,
            Err(error) => Noted::Failed(Said::of("refresh.no-note").with("why", StoreError::strerror(&error))),
        }
    }

    /// The router's snapshot, as the map's own walk left it: one walk at a time, none needed when the latest is fresh. A walk that failed
    /// is told by its reason.
    fn snapshot(&self, since: f64, tongue: &Tongue) -> Result<Value, Failure> {
        let done = Walks::of(self.app).refreshed(since)?;
        let why = done.why.as_ref().map_or_else(String::new, |why| tongue.tell(why));
        Ok(json!({"taken": done.taken, "fresh": done.why.is_none(), "walked": done.walked, "why": why}))
    }

    /// The watcher's snapshot: fresh already, or the one written after the note — waited for, as long as the hands allow.
    fn containers(&self, asked: f64, noted: &Noted, tongue: &Tongue) -> Value {
        let mut known = self.watched();
        match noted {
            Noted::NotNeeded => return json!({"taken": Self::taken_text(&known), "fresh": true, "asked": false, "why": ""}),
            Noted::Failed(why) => return Self::stale(&known, false, &tongue.tell(why)),
            Noted::Left => {}
        }
        // The watcher writes whole seconds: a snapshot within the very second the note was left counts.
        let wanted = asked.floor();
        let wait = self.app.hands.watcher_wait;
        let watch = Stopwatch::start();
        loop {
            if Self::taken(&known).is_some_and(|taken| taken >= wanted) {
                return json!({"taken": Self::taken_text(&known), "fresh": true, "asked": true, "why": ""});
            }
            if watch.elapsed() >= wait {
                let silent = Said::of("refresh.watcher-silent").with("seconds", wait.as_secs().to_string());
                return Self::stale(&known, true, &tongue.tell(&silent));
            }
            thread::sleep(Self::STEP);
            known = self.watched();
        }
    }

    /// The watcher's latest snapshot, read now.
    fn watched(&self) -> Containers {
        Pictures::of(self.app).containers()
    }

    /// A snapshot not fresh: when the last one was taken, and why.
    fn stale(known: &Containers, asked: bool, why: &str) -> Value {
        json!({"taken": Self::taken_text(known), "fresh": false, "asked": asked, "why": why})
    }

    /// When the watcher's snapshot was taken, as it wrote it; "" when there is none.
    fn taken_text(known: &Containers) -> Value {
        known.payload().and_then(|payload| payload.get("taken")).cloned().unwrap_or_else(|| Value::from(""))
    }

    /// When the watcher's snapshot was taken, in seconds; `None` when there is none, or no readable time.
    fn taken(known: &Containers) -> Option<f64> {
        known.payload().and_then(|payload| payload.get("taken")).and_then(Value::as_str).and_then(Iso::read)
    }
}
