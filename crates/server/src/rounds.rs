//! Rounds on a schedule: a snapshot by itself, with nobody pressing a button.
//!
//! Both kinds are off by default, and the map asks the router only on POST /api/refresh: the button, the page opened on an old snapshot, an
//! agent before it reads. Every walk to the router is a login it writes into its log, three lines each; on a schedule they were two lines in
//! five of the router's whole log, read by nobody. LAN_MAP_REFRESH_MINUTES and LAN_MAP_NAMES_MINUTES switch them back on.
//!
//! Each kind of round is one quiet thread: if the router does not answer, that goes in the log and we wait for the next round. Bringing the
//! server down over it is not allowed: the map must go on showing at least the previous snapshot.
//!
//! There are two kinds. The snapshot; and a look into the router's DNS cache alone, because the names in it live for minutes and a snapshot
//! sees only those that happened to be alive at its moment. On 5 October 2026 the looks every five minutes caught 982 of the 4648 names
//! learned in 5.8 hours, a fifth, beside twelve snapshots.

use crate::app::App;
use crate::failure::Failure;
use crate::walks::Walks;
use files::log::Log;
use rules::Shelf;
use serde_json::Value;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// What a round does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Job {
    /// A whole snapshot.
    Snapshot,
    /// The names in the router's DNS cache.
    Names,
}

impl Job {
    /// What the log calls it.
    fn what(self) -> &'static str {
        match self {
            Self::Snapshot => "snapshot",
            Self::Names => "names",
        }
    }
}

/// One kind of round, every so many minutes.
pub struct Rounds {
    app: Arc<App>,
    minutes: u64,
    job: Job,
}

impl Rounds {
    /// Snapshots every `minutes`; zero means "do not".
    pub fn snapshots(app: Arc<App>, minutes: u64) -> Self {
        Self { app, minutes, job: Job::Snapshot }
    }

    /// Looks into the router's DNS cache every `minutes`; zero means "do not".
    pub fn names(app: Arc<App>, minutes: u64) -> Self {
        Self { app, minutes, job: Job::Names }
    }

    /// The rounds' thread, or `None` when there is no schedule. A thread that could not be started is said in the log, and the map goes on
    /// without its rounds.
    pub fn start(self) -> Option<JoinHandle<()>> {
        if self.minutes == 0 {
            return None;
        }
        let (what, minutes) = (self.job.what(), self.minutes);
        match thread::Builder::new().name(format!("lan-map-{what}")).spawn(move || self.run()) {
            Ok(thread) => {
                Log::info(format!("{what} on a schedule: once every {minutes} min"));
                Some(thread)
            }
            Err(error) => {
                Log::error(format!("the {what} rounds did not start: {error}"));
                None
            }
        }
    }

    fn run(&self) {
        loop {
            thread::sleep(Duration::from_secs(self.minutes.saturating_mul(60)));
            self.once();
        }
    }

    /// One round. False when it failed — which is no reason to fall over.
    pub fn once(&self) -> bool {
        let walks = Walks::of(&self.app);
        let done = match self.job {
            Job::Snapshot => walks.refresh().map(|walked| walked.taken),
            Job::Names => walks.remember_names().map(|told| {
                let count =
                    |field: &str| told.get(field).and_then(Value::as_u64).map_or_else(|| "?".to_string(), |n| n.to_string());
                format!("{} remembered, {} new", count("names"), count("new"))
            }),
        };
        match done {
            Ok(done) => {
                Log::info(format!("scheduled {}: {done}", self.job.what()));
                true
            }
            Err(failure) => {
                let why = match failure {
                    Failure::Refusal(refusal) => self.app.shelf.tongue(Shelf::PLAIN).tell(&refusal.said),
                    Failure::Internal(words) => words,
                };
                Log::warning(format!("the scheduled {} failed: {why}", self.job.what()));
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{Hands, TowardRouter};
    use crate::clock::SystemClock;
    use crate::walks::{Router, Unwalked};
    use files::MemoryFile;
    use outside::{Knocker, RouterError, Tables};
    use rules::Said;
    use rules::memory::Memory;
    use rules::settings::Settings;
    use serde_json::{Map, json};
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    const FAR: &str = "203.0.113.9";

    /// A router that answers from a book of tables, or gives nothing; whatever it was asked, it writes down.
    struct Book {
        tables: Option<Map<String, Value>>,
        asked: Arc<Mutex<Vec<String>>>,
    }

    impl Tables for Book {
        fn get(&self, path: &str) -> Result<Value, RouterError> {
            self.asked.lock().unwrap().push(path.to_string());
            let silent = || RouterError { said: Said::of("router.no-answer").with("path", path).with("why", "a test") };
            self.tables.as_ref().and_then(|tables| tables.get(path)).cloned().ok_or_else(silent)
        }
    }

    /// The way to that router; with no password, there is no way at all.
    struct Way {
        tables: Option<Map<String, Value>>,
        password: bool,
        asked: Arc<Mutex<Vec<String>>>,
    }

    impl Router for Way {
        fn client(&self) -> Result<Box<dyn Tables>, Unwalked> {
            if !self.password {
                return Err(Unwalked::NoPassword(Said::of("settings.no-password")));
            }
            Ok(Box::new(Book { tables: self.tables.clone(), asked: Arc::clone(&self.asked) }))
        }
    }

    /// The fixture's tables, with one name in the router's DNS cache.
    fn world() -> Map<String, Value> {
        let fixture: Value = serde_json::from_str(include_str!("../../../fixtures/snapshot.json")).unwrap();
        let mut tables = fixture.get("tables").and_then(Value::as_object).unwrap().clone();
        tables.insert(Memory::CACHE.to_string(), json!([{"name": "far.example.com", "data": FAR, "type": "A"}]));
        tables
    }

    /// A map over an empty data folder whose router answers from `tables` (`None`: it gives nothing), with or without a password.
    fn app(name: &str, tables: Option<Map<String, Value>>, password: bool) -> (Arc<App>, PathBuf, Arc<Mutex<Vec<String>>>) {
        let data = std::env::temp_dir().join(format!("lan-map-rounds-{name}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&data));
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let env = BTreeMap::from([("LAN_MAP_DATA_DIR".to_string(), data.display().to_string())]);
        let settings = Settings::from_env(&env, &base, false, &files::PasswordFile).unwrap();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let hands = Hands {
            clock: Arc::new(SystemClock),
            router: Arc::new(Way { tables, password, asked: Arc::clone(&asked) }),
            knocker: Arc::new(Knocker::new()),
            here: Arc::new(TowardRouter::new(&settings.router_host)),
            proc_net: None,
            root: PathBuf::from("/nowhere"),
            watcher_wait: Duration::from_millis(100),
        };
        (Arc::new(App::new(&settings, &base, hands).unwrap()), data, asked)
    }

    #[test]
    fn without_a_schedule_nobody_walks() {
        let (app, _, asked) = app("none", Some(world()), true);
        assert!(Rounds::snapshots(Arc::clone(&app), 0).start().is_none());
        assert!(Rounds::names(app, 0).start().is_none());
        assert!(asked.lock().unwrap().is_empty());
    }

    #[test]
    fn one_round_takes_a_snapshot_and_leaves_its_names_in_memory() {
        let (app, data, _) = app("snapshot", Some(world()), true);
        assert!(Rounds::snapshots(Arc::clone(&app), 60).once());
        assert!(data.join("snapshot.json").is_file());
        assert_eq!(app.memory.memory().name(FAR), Some("far.example.com"));
        assert_eq!(MemoryFile::new(&data).read().unwrap().name(FAR), Some("far.example.com"));
    }

    #[test]
    fn a_round_of_names_reads_only_the_cache_and_writes_the_names_down() {
        let (app, data, asked) = app("names", Some(world()), true);
        assert!(Rounds::names(Arc::clone(&app), 5).once());
        assert_eq!(*asked.lock().unwrap(), [Memory::CACHE]);
        assert_eq!(app.memory.memory().name(FAR), Some("far.example.com"));
        assert!(!data.join("snapshot.json").exists(), "no snapshot is taken");
    }

    #[test]
    fn a_router_that_kept_silent_does_not_bring_the_map_down() {
        let (app, data, _) = app("silent", None, true);
        assert!(!Rounds::snapshots(Arc::clone(&app), 60).once());
        assert!(!Rounds::names(Arc::clone(&app), 60).once());
        assert!(!data.join("snapshot.json").exists());
        assert!(app.memory.memory().names().is_empty());
    }

    #[test]
    fn without_a_password_the_round_is_just_skipped() {
        let (app, data, asked) = app("unsigned", Some(world()), false);
        assert!(!Rounds::snapshots(Arc::clone(&app), 60).once());
        assert!(!Rounds::names(app, 60).once());
        assert!(!data.join("snapshot.json").exists());
        assert!(asked.lock().unwrap().is_empty(), "nothing is asked without a password");
    }
}
