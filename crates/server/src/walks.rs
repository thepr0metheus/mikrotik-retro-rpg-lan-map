//! Walks to the router: a whole snapshot for the map, or one table for the names. The router is the one thing the map asks over the
//! network, and every walk is a login it writes into its log: so one walk at a time, and none when the latest snapshot is fresh enough.

use crate::app::App;
use crate::failure::{Failure, Refusal};
use crate::remembering::Remembering;
use files::log::Log;
use files::{PasswordFile, Snapshots};
use outside::{RouterRest, Tables};
use rules::memory::Memory;
use rules::settings::Settings;
use rules::{Iso, Part, Said};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

/// Why a walk brought nothing: no password to go with — a missing setting, not a broken router — or the router's refusal or silence.
#[derive(Debug, Clone, PartialEq)]
pub enum Unwalked {
    /// No password: why, in the settings' words.
    NoPassword(Said),
    /// The router refused, or did not answer, or could not even be asked: why.
    Router(Part),
}

impl Unwalked {
    /// The refusal a reader hears: 503 for a missing setting, 502 for the router.
    pub fn refusal(&self) -> Refusal {
        match self {
            Self::NoPassword(said) => Refusal::new(503, said.clone()),
            Self::Router(why) => Refusal::new(502, Said::of("refuse.router-gave-nothing").with("why", why.clone())),
        }
    }
}

/// What opens the way to the router for one walk: the real way over https, or a test's book of tables.
pub trait Router: Send + Sync {
    /// The router's tables, as far as they can be asked now; why not, when they cannot.
    fn client(&self) -> Result<Box<dyn Tables>, Unwalked>;
}

/// The way to the router, opened anew for each walk.
pub struct RouterWay {
    host: String,
    user: String,
    cert: PathBuf,
    password: Option<String>,
    env: BTreeMap<String, String>,
}

impl RouterWay {
    /// The way the settings name; `env`: the environment, where the password's file is named.
    pub fn new(settings: &Settings, env: BTreeMap<String, String>) -> Self {
        Self {
            host: settings.router_host.clone(),
            user: settings.router_user.clone(),
            cert: settings.router_cert.clone(),
            password: settings.router_password.clone(),
            env,
        }
    }

    /// The router's client. The password is read afresh every time rather than remembered at start: drop the file next to the snapshot and
    /// Refresh works, with no restart.
    pub fn rest(&self) -> Result<RouterRest, Unwalked> {
        let password = match &self.password {
            Some(password) => password.clone(),
            None => PasswordFile::password(&self.env).map_err(Unwalked::NoPassword)?,
        };
        let pem =
            fs::read(&self.cert).map_err(|error| Unwalked::Router(Part::Text(format!("{}: {error}", self.cert.display()))))?;
        RouterRest::new(&self.host, &self.user, &password, &pem).map_err(|error| Unwalked::Router(Part::Phrase(error.said)))
    }
}

impl Router for RouterWay {
    fn client(&self) -> Result<Box<dyn Tables>, Unwalked> {
        Ok(Box::new(self.rest()?))
    }
}

/// What a walk for a snapshot brought.
#[derive(Debug, Clone, PartialEq)]
pub struct Walked {
    /// When the snapshot was taken.
    pub taken: String,
    /// The tables the router did not give, with why.
    pub missing: Map<String, Value>,
}

/// The router's snapshot as fresh as asked: when it was taken, whether a walk was made for it, and why that walk failed.
#[derive(Debug, Clone, PartialEq)]
pub struct Refreshed {
    /// When the snapshot that stands was taken; "" when there is none.
    pub taken: String,
    /// Whether the router was walked to.
    pub walked: bool,
    /// Why the walk brought nothing; `None` when it brought a snapshot, or none was needed.
    pub why: Option<Said>,
}

/// The walks of one app.
pub struct Walks<'a> {
    app: &'a App,
}

impl<'a> Walks<'a> {
    /// The walks of `app`.
    pub fn of(app: &'a App) -> Self {
        Self { app }
    }

    /// A walk for a fresh snapshot, for the rounds: one at a time.
    pub fn refresh(&self) -> Result<Walked, Failure> {
        self.app.walking.with(|()| self.walk())
    }

    /// The router's snapshot taken at `since` or later: a walk only when the latest is older. Whoever asks while a walk is under way waits
    /// for it, and then finds it fresh enough. A walk that failed comes back with its reason, `why`.
    pub fn refreshed(&self, since: f64) -> Result<Refreshed, Failure> {
        self.app.walking.with(|()| {
            let path = self.app.stores.snapshots.latest();
            // A latest snapshot that does not read is as good as none: the walk replaces it.
            let latest = path.is_file().then(|| Snapshots::read(path).ok()).flatten();
            let taken = latest.as_ref().map(|latest| latest.taken().to_string());
            if let Some(fresh) = taken.as_deref().filter(|taken| Iso::read(taken).is_some_and(|at| at >= since)) {
                return Ok(Refreshed { taken: fresh.to_string(), walked: false, why: None });
            }
            match self.walk() {
                Ok(walked) => Ok(Refreshed { taken: walked.taken, walked: true, why: None }),
                Err(Failure::Refusal(refusal)) => {
                    // absent-ok: with no snapshot before the failed walk, there is no time to name.
                    Ok(Refreshed { taken: taken.unwrap_or_default(), walked: true, why: Some(refusal.said) })
                }
                Err(failure) => Err(failure),
            }
        })
    }

    /// The walk itself: the router's tables, written whole beside the previous snapshot, and the names in them remembered.
    fn walk(&self) -> Result<Walked, Failure> {
        let client = self.app.hands.router.client().map_err(|unwalked| unwalked.refusal())?;
        let snapshot = client.snapshot(&Iso::utc(self.app.now())).map_err(|error| {
            Log::warning(format!("the snapshot failed: {}", self.app.shelf.tongue(rules::Shelf::PLAIN).tell(&error.said)));
            Unwalked::Router(Part::Phrase(error.said)).refusal()
        })?;
        self.app.stores.snapshots.write(&snapshot)?;
        if let Err(error) = self.app.memory.remember(&[(Remembering::cache(&snapshot), snapshot.taken())], self.app.now()) {
            // The snapshot is taken; a name lost is no reason to say otherwise.
            Log::warning(format!("the names from the snapshot were not remembered: {error}"));
        }
        Ok(Walked { taken: snapshot.taken().to_string(), missing: snapshot.missing().clone() })
    }

    /// One look into the router's DNS cache, and whatever is in it written down: `{"names", "new"}`.
    ///
    /// Far lighter than a snapshot: one table, nothing drawn, nothing put on the shelf. Its rounds catch names that expire between
    /// snapshots; they are off unless LAN_MAP_NAMES_MINUTES switches them on, since each look is a login the router logs.
    pub fn remember_names(&self) -> Result<Value, Failure> {
        let client = self.app.hands.router.client().map_err(|unwalked| unwalked.refusal())?;
        let rows = client.get(Memory::CACHE).map_err(|error| Unwalked::Router(Part::Phrase(error.said)).refusal())?;
        // A cache that is not a list of rows names nobody.
        let rows = rows.as_array().map_or(&[][..], Vec::as_slice);
        let now = self.app.now();
        let new = self.app.memory.remember(&[(rows, &Iso::utc(now))], now)?;
        Ok(json!({"names": self.app.memory.memory().names().len(), "new": new}))
    }
}
