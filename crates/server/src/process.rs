//! The process: the one place that reads the real environment and the command line, and hands them to the objects.
//!
//! `lan-map` serves the map. `lan-map snapshot` takes a fresh snapshot. `lan-map healthcheck` asks the running map, for Docker's
//! HEALTHCHECK. `lan-map containers` is the container watcher, a service of its own (`watcher`). `lan-map scrubbed <file>` prints a stored snapshot as the map reads it, its secrets left out: what
//! `tools/make_fixture.py` turns into the tests' sample. The map ends at once on SIGTERM: in its container an init passes `docker stop`'s signal on (compose's `init: true`), and
//! the snapshot and the settings are written whole or not at all, so leaving at once loses nothing.

use crate::app::{App, Hands, TowardRouter};
use crate::clock::SystemClock;
use crate::rounds::Rounds;
use crate::serve::Server;
use crate::walks::{RouterWay, Unwalked};
use crate::watcher::Watcher;
use files::log::Log;
use files::{Dictionaries, PasswordFile, Snapshots};
use outside::{Knocker, Tables};
use rules::settings::Settings;
use rules::{Clock as _, Iso, JsonForm, Part, Shelf, Tongue};
use std::collections::BTreeMap;
use std::env;
use std::io::{self, Read as _, Write as _};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

/// The process as the command line asks it.
pub struct Process {
    env: BTreeMap<String, String>,
    base: PathBuf,
}

impl Process {
    /// What the command line may ask.
    const COMMANDS: &'static str = "serve, snapshot, healthcheck, containers and scrubbed <file>";

    /// Runs what the command line says.
    pub fn run(args: &[String]) -> ExitCode {
        // absent-ok: a folder the system cannot name is the one the map was started in, `.`; the files under it then say what is missing.
        let base = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let process = Self { env: env::vars().collect(), base };
        match args.get(1).map_or("serve", String::as_str) {
            "serve" => process.serve(),
            "snapshot" => process.take_snapshot(),
            "healthcheck" => process.healthcheck(),
            "containers" => Watcher::main(args.get(2..).unwrap_or(&[]), &SystemClock),
            "scrubbed" => match args.get(2) {
                Some(path) => Self::scrubbed(Path::new(path)),
                None => {
                    Log::error("lan-map: scrubbed takes the snapshot's file");
                    ExitCode::from(2)
                }
            },
            other => {
                Log::error(format!("lan-map: no such command «{other}»; there are {}", Self::COMMANDS));
                ExitCode::from(2)
            }
        }
    }

    /// The settings, or why not, said in English: the words go to the journal.
    fn settings(&self, need_password: bool) -> Result<Settings, ExitCode> {
        Settings::from_env(&self.env, &self.base, need_password, &PasswordFile).map_err(|said| {
            Log::error(format!("lan-map: {}", self.english().tell(&said)));
            ExitCode::from(2)
        })
    }

    /// The map's own words in English, from the page's dictionary.
    fn english(&self) -> Tongue {
        Dictionaries::read(&self.base.join("web").join("lang")).tongue(Shelf::PLAIN)
    }

    fn serve(&self) -> ExitCode {
        let settings = match self.settings(false) {
            Ok(settings) => settings,
            Err(code) => return code,
        };
        // Snapshots taken before secrets were dropped still hold them, and so does any copy put back from a backup. Every start leaves the
        // disk without them.
        match Snapshots::new(settings.data_dir.join("snapshot.json")).scrub() {
            Ok(scrubbed) if !scrubbed.is_empty() => {
                Log::info(format!("secrets removed from {} stored snapshots", scrubbed.len()))
            }
            Ok(_) => {}
            Err(error) => Log::warning(format!("the stored snapshots were not all scrubbed of secrets: {error}")),
        }
        let app = match App::new(&settings, &self.base, self.hands(&settings)) {
            Ok(app) => Arc::new(app),
            Err(words) => {
                Log::error(words);
                return ExitCode::FAILURE;
            }
        };
        match app.memory.remember_stored(&app.stores.snapshots, app.now()) {
            Ok(names) => Log::info(format!("names remembered: {names}, the stored snapshots included")),
            Err(error) => Log::warning(format!("the names of the stored snapshots were not remembered: {error}")),
        }
        Rounds::snapshots(Arc::clone(&app), settings.refresh_minutes).start();
        Rounds::names(Arc::clone(&app), settings.names_minutes).start();
        let server = match Server::bind(Arc::clone(&app), &settings.host, settings.port) {
            Ok(server) => server,
            Err(error) => {
                Log::error(format!("{}:{}: {error}", settings.host, settings.port));
                return ExitCode::FAILURE;
            }
        };
        let port = server.address().map_or(settings.port, |address| address.port());
        let doubled = if cfg!(feature = "test-doubles") { "; test doubles" } else { "" };
        Log::info(format!("the map listens on {}:{port}, data in {}{doubled}", settings.host, settings.data_dir.display()));
        server.run();
        ExitCode::SUCCESS
    }

    /// What reaches out of the process: the real hands, or a test's stand-ins where its variables name them.
    fn hands(&self, settings: &Settings) -> Hands {
        let hands = Hands {
            clock: Arc::new(SystemClock),
            router: Arc::new(RouterWay::new(settings, self.env.clone())),
            knocker: Arc::new(Knocker::new()),
            here: Arc::new(TowardRouter::new(&settings.router_host)),
            proc_net: Some(PathBuf::from("/proc/net")),
            root: PathBuf::from("/"),
            watcher_wait: Duration::from_secs(30),
        };
        self.doubled(hands)
    }

    #[cfg(feature = "test-doubles")]
    fn doubled(&self, mut hands: Hands) -> Hands {
        use crate::doubles::{DoorsFile, HereFile};
        let named = |name: &str| self.env.get(&format!("LAN_MAP_TEST_{name}")).map(PathBuf::from);
        if let Some(path) = named("CLOCK") {
            hands.clock = Arc::new(crate::clock::FileClock { path });
        }
        if let Some(path) = named("DOORS") {
            hands.knocker = Arc::new(DoorsFile { path });
        }
        if let Some(path) = named("HERE") {
            hands.here = Arc::new(HereFile { path });
        }
        if let Some(path) = named("PROC_NET") {
            hands.proc_net = (!path.as_os_str().is_empty()).then_some(path);
        }
        if let Some(path) = named("ROOT") {
            hands.root = path;
        }
        if let Some(seconds) = self.env.get("LAN_MAP_TEST_WATCHER_WAIT").and_then(|text| text.parse::<f64>().ok()) {
            hands.watcher_wait = Duration::from_secs_f64(seconds);
        }
        hands
    }

    #[cfg(not(feature = "test-doubles"))]
    fn doubled(&self, hands: Hands) -> Hands {
        hands
    }

    /// One snapshot now, written beside the previous one, and a word on each table: how many rows, or why it is missing.
    fn take_snapshot(&self) -> ExitCode {
        let settings = match self.settings(true) {
            Ok(settings) => settings,
            Err(code) => return code,
        };
        let english = self.english();
        let taken = RouterWay::new(&settings, self.env.clone()).rest().and_then(|client| {
            client.snapshot(&Iso::utc(SystemClock.now())).map_err(|error| Unwalked::Router(Part::Phrase(error.said)))
        });
        let snapshot = match taken {
            Ok(snapshot) => snapshot,
            Err(unwalked) => {
                let why = match unwalked {
                    Unwalked::NoPassword(said) | Unwalked::Router(Part::Phrase(said)) => english.tell(&said),
                    Unwalked::Router(Part::Text(words)) => words,
                };
                Log::error(format!("lan-map: {why}"));
                return ExitCode::FAILURE;
            }
        };
        let shelf = Snapshots::new(settings.data_dir.join("snapshot.json"));
        if let Err(error) = shelf.write(&snapshot) {
            Log::error(format!("lan-map: {}: {error}", shelf.latest().display()));
            return ExitCode::FAILURE;
        }
        let mut report = format!("snapshot {} -> {}\n", snapshot.taken(), shelf.latest().display());
        for (path, count) in snapshot.counts() {
            report.push_str(&format!("  {path:<34} {count}\n"));
        }
        for (path, why) in snapshot.missing() {
            report.push_str(&format!("  {path:<34} missing: {}\n", english.tell_value(why)));
        }
        match io::stdout().write_all(report.as_bytes()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        }
    }

    /// A stored snapshot as the map reads it: whatever secrets it still holds are left out on reading, as every snapshot is.
    fn scrubbed(path: &Path) -> ExitCode {
        match Snapshots::read(path) {
            Ok(snapshot) => {
                let text = JsonForm::TEXT.indented(1).write(&snapshot.payload()) + "\n";
                match io::stdout().write_all(text.as_bytes()) {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(_) => ExitCode::FAILURE,
                }
            }
            Err(error) => {
                Log::error(format!("lan-map: {}: {error}", path.display()));
                ExitCode::FAILURE
            }
        }
    }

    /// Docker's question: is the map answering on its port.
    fn healthcheck(&self) -> ExitCode {
        let settings = match self.settings(false) {
            Ok(settings) => settings,
            Err(code) => return code,
        };
        match Self::asked_health(settings.port) {
            Ok(head) if head.starts_with("HTTP/1.1 200") => ExitCode::SUCCESS,
            Ok(head) => {
                Log::error(format!("/healthz: {}", head.lines().next().unwrap_or("the map answered nothing")));
                ExitCode::FAILURE
            }
            Err(error) => {
                Log::error(format!("/healthz: {error}"));
                ExitCode::FAILURE
            }
        }
    }

    fn asked_health(port: u16) -> io::Result<String> {
        let mut stream = TcpStream::connect(("127.0.0.1", port))?;
        stream.set_read_timeout(Some(Duration::from_secs(3)))?;
        stream.write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer)?;
        Ok(answer)
    }
}
