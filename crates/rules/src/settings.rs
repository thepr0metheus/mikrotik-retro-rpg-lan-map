//! Settings, read from the environment once.
//!
//! The environment is handed in rather than read here: tests build settings out of an ordinary table, and nothing else in the program looks at
//! the environment at all.
//!
//! The router's password is never kept in the repository. It arrives as a variable, or it lies in a file next to the owner's home directory —
//! and the path to that file is the setting. What reads that file is handed in as well (`TextReader`): the disk is `files::password_file`'s,
//! and what the file says is read here.

use crate::addresses::Network;
use crate::letters::Letters;
use crate::said::Said;
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

/// What reads the file the password lies in: the disk (`files::password_file::PasswordFile`), or a table of texts in a test.
pub trait TextReader {
    /// The text of the file at `path`, as UTF-8; when it cannot be read, the system's words for why, as `strerror` says them.
    fn read_text(&self, path: &str) -> Result<String, String>;
}

/// What the map runs with: the way to the router, where its data lies, where it listens, how often it looks by itself, and who may see and
/// move things.
#[derive(Clone, PartialEq)]
pub struct Settings {
    /// The router's address.
    pub router_host: String,
    /// The user the map signs in to the router as.
    pub router_user: String,
    /// The router's password; `None` when there is none and none was needed. Whoever goes to the router asks again then
    /// (`files::password_file::PasswordFile::password`): a file dropped in later is found with no restart.
    pub router_password: Option<String>,
    /// The router's own certificate, the one the map trusts on its way there.
    pub router_cert: PathBuf,
    /// Where the snapshots and the map's own files lie.
    pub data_dir: PathBuf,
    /// The address the map listens on.
    pub host: String,
    /// The port it listens on.
    pub port: u16,
    /// How often to take a snapshot unasked, in minutes. Zero means by button only.
    pub refresh_minutes: u64,
    /// How often to look into the router's DNS cache for names, in minutes. Zero means never.
    pub names_minutes: u64,
    /// Who is shown the map, until a tick box chooses otherwise (`audience`).
    pub show: Vec<Network>,
    /// Who may move things on it: `move` in Python, a word Rust keeps for itself.
    pub move_networks: Vec<Network>,
    /// Who may not, though inside `move_networks`: the router's own address, which Lab comes from.
    pub deny: Vec<Network>,
    /// The proxies whose `X-Forwarded-For` is believed.
    pub trusted_proxies: Vec<Network>,
}

impl Settings {
    /// What every name of the map's environment begins with.
    pub const PREFIX: &'static str = "LAN_MAP_";

    /// The settings of this environment. `base`: the folder the defaults lie under. Only whoever goes to the router needs the password
    /// (`need_password`): the page lives on an old snapshot. `disk` reads the password's file, when a variable names one.
    pub fn from_env(
        env: &BTreeMap<String, String>,
        base: &Path,
        need_password: bool,
        disk: &dyn TextReader,
    ) -> Result<Self, Said> {
        let router_password = match Self::password(env, disk) {
            Ok(password) => Some(password),
            Err(said) if need_password => return Err(said),
            Err(_) => None,
        };
        // A refusal comes in the order the fields stand, as it always did: the port before the minutes before the networks.
        Ok(Self {
            router_host: Self::read(env, "ROUTER_HOST", "192.168.88.1").to_string(),
            router_user: Self::read(env, "ROUTER_USER", "lan-map").to_string(),
            router_password,
            router_cert: Self::path(env, "ROUTER_CERT", base.join("config").join("router-cert.pem")),
            data_dir: Self::path(env, "DATA_DIR", base.join("data")),
            host: Self::read(env, "HOST", "127.0.0.1").to_string(),
            port: Self::number(Self::read(env, "PORT", "8080"), "PORT")?,
            refresh_minutes: Self::minutes(Self::read(env, "REFRESH_MINUTES", "0"), "REFRESH_MINUTES")?,
            names_minutes: Self::minutes(Self::read(env, "NAMES_MINUTES", "0"), "NAMES_MINUTES")?,
            show: Self::networks(Self::read(env, "SHOW_NETWORKS", "192.168.88.0/24,192.168.20.0/24"), "SHOW_NETWORKS")?,
            move_networks: Self::networks(Self::read(env, "MOVE_NETWORKS", "192.168.88.0/24"), "MOVE_NETWORKS")?,
            deny: Self::networks(Self::read(env, "MOVE_DENY", "192.168.88.1/32"), "MOVE_DENY")?,
            trusted_proxies: Self::networks(Self::read(env, "TRUSTED_PROXIES", "127.0.0.0/8"), "TRUSTED_PROXIES")?,
        })
    }

    /// A port: digits, from 1 to 65535. `name`: the variable's name without the prefix, for the words of a refusal.
    pub fn number(text: &str, name: &str) -> Result<u16, Said> {
        let port = if Letters::is_digits(text) { text.parse::<u16>().ok().filter(|port| *port >= 1) } else { None };
        port.ok_or_else(|| Said::of("settings.want-port").with("name", Self::named(name)).with("text", text))
    }

    /// Minutes: digits, spaces around them let pass.
    pub fn minutes(text: &str, name: &str) -> Result<u64, Said> {
        let bare = Letters::strip(text);
        let minutes = if Letters::is_digits(bare) { bare.parse::<u64>().ok() } else { None };
        minutes.ok_or_else(|| Said::of("settings.want-minutes").with("name", Self::named(name)).with("text", text))
    }

    /// Networks split by commas, a host's bits dropped; an empty piece is no network and no refusal either.
    pub fn networks(text: &str, name: &str) -> Result<Vec<Network>, Said> {
        text.split(',')
            .map(Letters::strip)
            .filter(|part| !part.is_empty())
            .map(|part| {
                Network::parse(part)
                    .map_err(|_| Said::of("settings.not-a-network").with("name", Self::named(name)).with("text", part))
            })
            .collect()
    }

    /// The password, from `LAN_MAP_ROUTER_PASSWORD` or from the file `LAN_MAP_ROUTER_PASSWORD_FILE` names: there, the value of a line
    /// `LAN_MAP_ROUTER_PASSWORD=…`, or the first line that is no comment. An empty password is no password, not one.
    pub fn password(env: &BTreeMap<String, String>, disk: &dyn TextReader) -> Result<String, Said> {
        let direct = Self::read(env, "ROUTER_PASSWORD", "");
        if !direct.is_empty() {
            return Ok(direct.to_string());
        }
        let place = Self::read(env, "ROUTER_PASSWORD_FILE", "");
        if place.is_empty() {
            return Err(Said::of("settings.no-password"));
        }
        let text = disk
            .read_text(place)
            .map_err(|why| Said::of("settings.password-unreadable").with("where", place).with("why", why))?;
        Self::password_in(&text).map(str::to_string).ok_or_else(|| Said::of("settings.password-file-empty").with("where", place))
    }

    /// The password a file's text holds: a line's value after the variable's name, or a line that is neither empty nor a comment.
    fn password_in(text: &str) -> Option<&str> {
        let named = format!("{}=", Self::named("ROUTER_PASSWORD"));
        for line in Letters::splitlines(text) {
            let line = Letters::strip(line);
            let value = match line.strip_prefix(named.as_str()) {
                Some(value) => value,
                None if line.is_empty() || line.starts_with('#') => continue,
                None => line,
            };
            if !value.is_empty() {
                return Some(value);
            }
        }
        None
    }

    /// The variable `LAN_MAP_<name>`; `default` when it is not set. One set to nothing is nothing, not the default.
    fn read<'a>(env: &'a BTreeMap<String, String>, name: &str, default: &'a str) -> &'a str {
        env.get(&Self::named(name)).map_or(default, String::as_str)
    }

    /// A path from the variable `LAN_MAP_<name>`; `default`, under the base, when it is not set.
    fn path(env: &BTreeMap<String, String>, name: &str, default: PathBuf) -> PathBuf {
        env.get(&Self::named(name)).map_or(default, PathBuf::from)
    }

    /// The variable's whole name.
    fn named(name: &str) -> String {
        format!("{}{name}", Self::PREFIX)
    }
}

impl fmt::Debug for Settings {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The password is a key to the router: whatever prints the settings, a line of the journal among them, must not show it.
        let password = self.router_password.as_ref().map(|_| "(hidden)");
        out.debug_struct("Settings")
            .field("router_host", &self.router_host)
            .field("router_user", &self.router_user)
            .field("router_password", &password)
            .field("router_cert", &self.router_cert)
            .field("data_dir", &self.data_dir)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("refresh_minutes", &self.refresh_minutes)
            .field("names_minutes", &self.names_minutes)
            .field("show", &self.show)
            .field("move_networks", &self.move_networks)
            .field("deny", &self.deny)
            .field("trusted_proxies", &self.trusted_proxies)
            .finish()
    }
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
