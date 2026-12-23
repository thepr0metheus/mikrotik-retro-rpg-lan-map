//! `lan-map containers`: the container watcher. It is a service of its own in the map's compose project, so it runs on whatever host the
//! map runs on; it has no network at all — a socket into Docker and read-only folders are all it talks to — and the map's web side never
//! touches Docker. On the home NAS the socket is docker-window's, the owner's read-only window into Docker that nas-deploy installs: it
//! answers the same GETs without environment, command lines or mounts, and with `--apps-window` it lists the names of the folders
//! beside the map's too, so none of them is mounted here.
//!
//! A snapshot at its start, then one each time the map leaves a note, data/containers.ask: that is how a reader's POST /api/refresh reaches
//! a service with no network. `--every 3600` adds a round on a schedule; `--once` takes one snapshot. `--check` is Docker's healthcheck of
//! the service: whether Docker's socket takes a connection, the one thing a round needs.
//!
//! What a round keeps of Docker's answers, and how the file lies, is `rules::containers`; Docker's socket is `outside::docker`; the folders
//! and the file are `files`. Here is the order of the round, the rest between rounds, and the command line.
//!
//! As PID 1 of its container the watcher would ignore SIGTERM, for PID 1 has no default for it. The Python watcher set a handler of its
//! own; Rust's std has none, so the compose service that runs this needs `init: true`, which passes `docker compose stop`'s signal on.
//! Nothing is lost by leaving at once — every snapshot is written whole or not at all.

use files::log::Log;
use files::{AppsFolder, ContainersFile, GateFiles, Hostname};
use outside::{Docker, DockerApi, DockerError};
use rules::Clock;
use rules::containers::{Round, Unexpected};
use serde_json::Value;
use std::fmt;
use std::io::{self, Write as _};
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

/// Why a round left no snapshot: the last one stays where it is, and the map calls it stale when it grows old.
#[derive(Debug)]
pub enum Missed {
    /// Docker did not answer, or answered with an error.
    Docker(DockerError),
    /// Docker answered what it never answers.
    Unexpected(Unexpected),
    /// The disk: the folders beside the map's would not be listed, the snapshot not written, or the map's note not taken away.
    Disk(io::Error),
}

impl fmt::Display for Missed {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Docker(error) => write!(out, "{error}"),
            Self::Unexpected(error) => write!(out, "{error}"),
            Self::Disk(error) => write!(out, "{error}"),
        }
    }
}

impl From<DockerError> for Missed {
    fn from(error: DockerError) -> Self {
        Self::Docker(error)
    }
}

impl From<Unexpected> for Missed {
    fn from(error: Unexpected) -> Self {
        Self::Unexpected(error)
    }
}

impl From<io::Error> for Missed {
    fn from(error: io::Error) -> Self {
        Self::Disk(error)
    }
}

/// A nap of so many seconds between looks for the map's note: go on, or stop — a test's way to end the endless loop, as the Python test
/// raised from its sleep.
pub type Sleep<'s> = &'s mut dyn FnMut(u64) -> ControlFlow<()>;

/// Where the folders beside the map's are learned: the folder that holds them, mounted here, or docker-window's list of their names.
pub trait Folders {
    /// The folders that hold a compose file, with the file's name, in `Round::folder_key` order.
    fn folders(&self) -> Result<Vec<(String, String)>, Missed>;
}

impl Folders for AppsFolder {
    fn folders(&self) -> Result<Vec<(String, String)>, Missed> {
        Ok(AppsFolder::folders(self)?)
    }
}

/// The folders as docker-window lists them: `GET /apps` on the same socket the watcher asks Docker's questions on.
pub struct WindowFolders<'a> {
    docker: &'a dyn Docker,
}

impl<'a> WindowFolders<'a> {
    /// The list of the window behind `docker`.
    pub fn new(docker: &'a dyn Docker) -> Self {
        Self { docker }
    }
}

impl Folders for WindowFolders<'_> {
    fn folders(&self) -> Result<Vec<(String, String)>, Missed> {
        Ok(Round::folders_of(&self.docker.get(Round::APPS)?)?)
    }
}

/// Takes one snapshot of the host's containers and writes it, whole, where the map reads it.
pub struct Watcher<'a> {
    docker: &'a dyn Docker,
    /// The folders beside the map's: mounted here, or listed by docker-window.
    folders: Box<dyn Folders + 'a>,
    /// Seconds between rounds; 0 is no schedule. The map judges freshness by it.
    every: u64,
    /// This container's hostname — its id, by Docker's default — to find the map's own folder. "" when it is not known.
    myself: String,
    clock: &'a dyn Clock,
    /// DSM's gate on the same host, read in the same round. `None`: this watcher does not read it.
    gate: Option<GateFiles>,
}

impl<'a> Watcher<'a> {
    /// How often the watcher looks for the map's note while it rests, in seconds.
    pub const STEP: u64 = 2;
    /// How long Docker's healthcheck waits for the socket.
    pub const CHECK: Duration = Duration::from_secs(3);

    /// The watcher of these hands.
    pub fn new(
        docker: &'a dyn Docker,
        folders: Box<dyn Folders + 'a>,
        every: u64,
        myself: String,
        clock: &'a dyn Clock,
        gate: Option<GateFiles>,
    ) -> Self {
        Self { docker, folders, every, myself, clock, gate }
    }

    /// One snapshot: Docker first, then the moment, the folders and DSM's gate.
    pub fn snapshot(&self) -> Result<Value, Missed> {
        let info = self.docker.get(Round::INFO)?;
        let listed = self.docker.get(Round::LISTED)?;
        let inspected = Round::inspections(&listed)?.iter().map(|path| self.docker.get(path)).collect::<Result<Vec<_>, _>>()?;
        let taken = self.clock.now();
        let folders = self.folders.folders()?;
        let gate = self.gate.as_ref().map(GateFiles::read);
        let round = Round {
            info: &info,
            listed: &listed,
            inspected: &inspected,
            taken,
            every: self.every,
            myself: &self.myself,
            folders: &folders,
            gate,
        };
        Ok(round.snapshot()?)
    }

    /// A round at once, then one each time the map asks, and on a schedule no longer apart than `every`, for as long as the service runs. A
    /// failed round leaves the last snapshot where it is. With `once`, one round, and its failure is the answer.
    ///
    /// The map's note is taken away before the round, not after: a note left while the round is under way asks for the next one, and the
    /// map waits for a snapshot taken after it.
    pub fn run(&self, file: &ContainersFile, once: bool, sleep: Sleep<'_>) -> Result<(), Missed> {
        loop {
            file.take_note()?;
            match self.snapshot().and_then(|snapshot| Ok(file.write(&snapshot)?)) {
                Ok(()) => Log::info(format!("snapshot written: {}", file.path().display())),
                Err(missed) if once => {
                    Log::warning(format!("no snapshot this round: {missed}"));
                    return Err(missed);
                }
                Err(missed) => Log::warning(format!("no snapshot this round: {missed}")),
            }
            if once || self.rest(file, sleep).is_break() {
                return Ok(());
            }
        }
    }

    /// Until the next round: until the map leaves a note asking for one, and on a schedule no longer than `every` seconds. Zero is no
    /// schedule: only the note wakes the watcher.
    pub fn rest(&self, file: &ContainersFile, sleep: Sleep<'_>) -> ControlFlow<()> {
        let mut waited = 0;
        while !file.asked() {
            if self.every > 0 && waited >= self.every {
                return ControlFlow::Continue(());
            }
            sleep(Self::STEP)?;
            waited += Self::STEP;
        }
        ControlFlow::Continue(())
    }

    /// `lan-map containers …`: the real socket, the real clock, the folders beside the map. `args` are those after `containers`.
    /// `Process::run` is to call it; until that line lands, nothing in the binary reaches it, hence the allow.
    pub fn main(args: &[String], clock: &dyn Clock) -> ExitCode {
        let orders = match Orders::read(args) {
            Ok(orders) => orders,
            Err(words) => {
                Log::error(Orders::USAGE);
                Log::error(format!("lan-map containers: {words}"));
                return ExitCode::from(2);
            }
        };
        if orders.help {
            return match io::stdout().write_all(format!("{}\n", Orders::USAGE).as_bytes()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::FAILURE,
            };
        }
        let docker = DockerApi::new(orders.socket.clone());
        if orders.check {
            return Self::check(&docker);
        }
        // absent-ok: a host whose name does not read is a watcher that cannot find its own row: the folder beside the map's is "", as without compose.
        let myself = Hostname::own().unwrap_or_default();
        let gate = GateFiles::new(orders.nginx.clone(), orders.firewall.clone());
        let folders: Box<dyn Folders + '_> = if orders.apps_window {
            Box::new(WindowFolders::new(&docker))
        } else {
            Box::new(AppsFolder::new(orders.apps.clone()))
        };
        let watcher = Watcher::new(&docker, folders, orders.every(), myself, clock, Some(gate));
        let mut sleep = |seconds: u64| {
            thread::sleep(Duration::from_secs(seconds));
            ControlFlow::Continue(())
        };
        match watcher.run(&ContainersFile::at(orders.out.clone()), orders.once, &mut sleep) {
            Ok(()) => ExitCode::SUCCESS,
            Err(missed) => {
                Log::error(format!("no snapshot: {missed}"));
                ExitCode::FAILURE
            }
        }
    }

    /// Docker's healthcheck of the watcher: whether the socket takes a connection within `CHECK`. Nothing is asked of Docker and nothing is
    /// written; the one line on stderr says why not.
    pub fn check(docker: &DockerApi) -> ExitCode {
        match docker.reach(Self::CHECK) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                Log::error(format!("docker socket {error}"));
                ExitCode::FAILURE
            }
        }
    }
}

/// What the command line asks of the watcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Orders {
    /// Docker's socket.
    pub socket: PathBuf,
    /// The folder beside the map's, as mounted.
    pub apps: PathBuf,
    /// The folders' names from docker-window's `GET /apps` instead: no folder beside the map's is mounted.
    pub apps_window: bool,
    /// Where the snapshot is written; the note lies beside it.
    pub out: PathBuf,
    /// Seconds between snapshots, as written; 0, the default: only at the start and when the map asks.
    pub every: i64,
    /// One snapshot, then exit.
    pub once: bool,
    /// DSM's nginx folder, as mounted.
    pub nginx: PathBuf,
    /// DSM's firewall folder, as mounted.
    pub firewall: PathBuf,
    /// Only whether Docker's socket takes a connection.
    pub check: bool,
    /// Only the usage.
    pub help: bool,
}

impl Orders {
    /// How the command is written.
    pub const USAGE: &'static str = "usage: lan-map containers [--socket PATH] [--apps PATH | --apps-window] [--out PATH] [--every SECONDS] [--once] [--nginx PATH] [--firewall PATH] [--check]";
    /// Where the snapshot goes, in the map's image.
    pub const OUT: &'static str = "/app/data/containers.json";
    /// The shortest schedule there is: a round a minute.
    pub const SHORTEST: u64 = 60;

    /// The orders of `args`, or why they do not read: `--name value` or `--name=value`.
    pub fn read(args: &[String]) -> Result<Self, String> {
        let mut orders = Self::default();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let (name, inline) = match arg.split_once('=') {
                Some((name, value)) if name.starts_with("--") => (name, Some(value.to_string())),
                _ => (arg.as_str(), None),
            };
            let flag = match name {
                "--once" => &mut orders.once,
                "--check" => &mut orders.check,
                "--apps-window" => &mut orders.apps_window,
                "-h" | "--help" => &mut orders.help,
                _ => {
                    let value = match inline {
                        Some(value) => value,
                        None => args.next().ok_or_else(|| format!("argument {name}: expected one argument"))?.clone(),
                    };
                    orders.take(name, value)?;
                    continue;
                }
            };
            if inline.is_some() {
                return Err(format!("argument {name}: ignored explicit argument"));
            }
            *flag = true;
        }
        Ok(orders)
    }

    fn take(&mut self, name: &str, value: String) -> Result<(), String> {
        match name {
            "--socket" => self.socket = PathBuf::from(value),
            "--apps" => self.apps = PathBuf::from(value),
            "--out" => self.out = PathBuf::from(value),
            "--nginx" => self.nginx = PathBuf::from(value),
            "--firewall" => self.firewall = PathBuf::from(value),
            "--every" => {
                self.every = value.trim().parse().map_err(|_| format!("argument --every: invalid int value: '{value}'"))?
            }
            _ => return Err(format!("unrecognized arguments: {name}")),
        }
        Ok(())
    }

    /// Seconds between rounds: none for 0 or less, and a minute at the shortest.
    pub fn every(&self) -> u64 {
        match u64::try_from(self.every) {
            Ok(0) | Err(_) => 0,
            Ok(every) => every.max(Self::SHORTEST),
        }
    }
}

impl Default for Orders {
    fn default() -> Self {
        Self {
            socket: PathBuf::from(DockerApi::SOCKET),
            apps: PathBuf::from(AppsFolder::MOUNTED),
            apps_window: false,
            out: PathBuf::from(Self::OUT),
            every: 0,
            once: false,
            nginx: PathBuf::from(GateFiles::NGINX),
            firewall: PathBuf::from(GateFiles::FIREWALL),
            check: false,
            help: false,
        }
    }
}

#[cfg(test)]
#[path = "watcher_tests.rs"]
mod tests;
