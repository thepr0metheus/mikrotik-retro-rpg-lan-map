//! Everything a request may need, in one place: the page's files and dictionaries, the stores of the data folder, who may see and move
//! things, the hands that reach out of the process, and the clock. The work itself is the domains' (`pictures`, `walks`, `desk`, `cards`…):
//! the app only holds what they share.

use crate::packages::InstalledPackages;
use crate::remembering::Remembering;
use crate::walks::Router;
use crate::web_files::WebFiles;
use files::{AtlasFile, AudienceFile, Dictionaries, LayoutFile, Locked, MemoryFile, Snapshots, SpecsFile};
use outside::{Knock, Knocker};
use rules::access::Doorman;
use rules::settings::Settings;
use rules::sprites::Sprites;
use rules::{Clock, Network, Shelf};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Where the map lives on its way to the router: which house on the map is its own.
pub trait Here: Send + Sync {
    /// The map's own address; "" when it cannot be told.
    fn address(&self) -> String;
}

/// The address the route toward the router leaves from, asked anew each time: the host's addresses may change under a running map.
pub struct TowardRouter {
    host: String,
}

impl TowardRouter {
    /// Toward the router at `host`.
    pub fn new(host: &str) -> Self {
        Self { host: host.to_string() }
    }
}

impl Here for TowardRouter {
    fn address(&self) -> String {
        Knocker::address_toward(&self.host)
    }
}

/// What reaches out of the process, and what the tests replace: the clock, the way to the router, the hands that knock on doors, the map's
/// own address, the host's TCP tables, the root the system's packages are read under, and how long the container watcher is waited for.
pub struct Hands {
    /// The clock.
    pub clock: Arc<dyn Clock>,
    /// The way to the router, opened anew for each walk.
    pub router: Arc<dyn Router>,
    /// Who knocks on a device's doors.
    pub knocker: Arc<dyn Knock>,
    /// Where the map lives.
    pub here: Arc<dyn Here>,
    /// Where the kernel keeps the host's TCP tables: /proc/net, since the map lives in the host's network. `None`: nowhere to look, and
    /// the free port says it was not checked.
    pub proc_net: Option<PathBuf>,
    /// The root the system's packages are read under: `/`.
    pub root: PathBuf,
    /// How long the watcher is waited for on a refresh.
    pub watcher_wait: Duration,
}

/// The files of the data folder, one store each.
pub struct Stores {
    /// The folder itself.
    pub data: PathBuf,
    /// The router's snapshots: the latest, the one before it, and the shelf.
    pub snapshots: Snapshots,
    /// The names and colours people gave.
    pub atlas: AtlasFile,
    /// Where things stand on the canvas.
    pub layout: LayoutFile,
    /// The cards of characteristics.
    pub specs: SpecsFile,
    /// Who the map is shown to, as chosen by tick box.
    pub audience: AudienceFile,
}

impl Stores {
    /// The stores of `data`; `show`: who the map is shown to until a tick box chooses.
    fn new(data: &Path, show: Vec<Network>) -> Self {
        Self {
            data: data.to_path_buf(),
            snapshots: Snapshots::new(data.join("snapshot.json")),
            atlas: AtlasFile::new(data.join("atlas.json")),
            layout: LayoutFile::new(data),
            specs: SpecsFile::new(data),
            audience: AudienceFile::new(show, data.join("settings.json")),
        }
    }
}

/// The app: what every route sees.
pub struct App {
    /// The page's files.
    pub web: WebFiles,
    /// The dictionaries.
    pub shelf: Shelf,
    /// The pictures a device may be drawn with.
    pub sprites: Sprites,
    /// The files of the data folder.
    pub stores: Stores,
    /// Who may see the map and who may move things on it.
    pub doorman: Doorman,
    /// The names the router gave before.
    pub memory: Remembering,
    /// What this copy of the map is made of.
    pub packages: InstalledPackages,
    /// One card written at a time: two writers reading the same file would lose a line.
    pub carding: Locked<()>,
    /// One walk to the router at a time: the rounds, the button and every reader share it.
    pub walking: Locked<()>,
    /// What reaches out of the process.
    pub hands: Hands,
    version: Option<String>,
}

impl App {
    /// The app of these settings, its page and dictionaries under `base`, reaching out by `hands`. A picture book that does not read is
    /// said at once: the page cannot draw without it.
    pub fn new(settings: &Settings, base: &Path, hands: Hands) -> Result<Self, String> {
        let web = base.join("web");
        let sprites_file = web.join("sprites.json");
        let sprites = fs::read_to_string(&sprites_file)
            .map_err(|error| error.to_string())
            .and_then(|text| serde_json::from_str(&text).map_err(|error| error.to_string()))
            .and_then(|payload| Sprites::of(&payload).map_err(|error| error.0))
            .map_err(|why| format!("{}: {why}", sprites_file.display()))?;
        let data = &settings.data_dir;
        Ok(Self {
            shelf: Dictionaries::read(&web.join("lang")),
            web: WebFiles::new(web),
            sprites,
            stores: Stores::new(data, settings.show.clone()),
            doorman: Doorman::new(settings.move_networks.clone(), settings.deny.clone(), settings.trusted_proxies.clone()),
            memory: Remembering::recall(MemoryFile::new(data)),
            packages: InstalledPackages::new(&hands.root),
            carding: Locked::new(()),
            walking: Locked::new(()),
            version: Self::commit(base),
            hands,
        })
    }

    /// Now, by the app's clock.
    pub fn now(&self) -> f64 {
        self.hands.clock.now()
    }

    /// The commit this copy was built from; `None` for a working copy.
    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }

    /// The commit `git archive` wrote into VERSION. A working copy still holds the placeholder, and then there is no version to name.
    fn commit(base: &Path) -> Option<String> {
        let text = fs::read_to_string(base.join("VERSION")).ok()?;
        let text = text.trim();
        (!text.is_empty() && !text.starts_with("$Format")).then(|| text.to_string())
    }

    /// The device's own address behind a request, as far as it can be told: for the journal.
    pub fn address_of(&self, peer: &str, forwarded_for: Option<&str>) -> Option<String> {
        self.doorman.address(peer, forwarded_for).map(|address| address.to_string())
    }
}
