//! What this copy of the map is made of, named as osv.dev names it: `GET /api/packages`.
//!
//! A check of known vulnerabilities must see what is installed, not what the project asks for. The map is one binary: the crates it was
//! built from are compiled in, and `Cargo.lock` pinned them. Under it lies Alpine, and only the running container knows which of its
//! packages `apk upgrade` took. The page's scripts are the map's own code: no library comes with them. Each entry is a query osv.dev answers
//! as it is, `{ecosystem, name, version}`, so whoever checks needs to know nothing of the map.
//!
//! Alpine's packages are named by their origin, the source package: libcrypto3 and libssl3 both come from openssl, and osv.dev knows only
//! that name. Asked by the installed names it finds nothing, and nothing would read as "no vulnerabilities".

use files::Locked;
use regex::Regex;
use rules::Letters;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// A release Alpine's ecosystem can be named by: `3.22`, at the start of `VERSION_ID`.
static RELEASE: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used, reason = "a literal pattern, checked by the tests")]
    Regex::new(r"^[0-9]+\.[0-9]+").unwrap()
});

/// The packages of this copy of the map, read once at the first ask: a running container does not change.
#[derive(Debug)]
pub struct InstalledPackages {
    root: PathBuf,
    listing: Locked<Option<Value>>,
}

impl InstalledPackages {
    /// Alpine's database of installed packages, under the root.
    const APK_DB: &'static str = "lib/apk/db/installed";
    /// The compiled-in list of crates.
    const LOCK: &'static str = include_str!("../../../Cargo.lock");
    /// The compiler, the one the Dockerfile builds with, as the guard holds.
    const TOOLCHAIN: &'static str = include_str!("../../../rust-toolchain.toml");
    /// Named in `Cargo.lock` and never built: serde_json and serde hold each other's versions in step under a `cfg(any())`, a target that
    /// never is, and wasi and windows-* are getrandom's and ring's ways on systems the map never runs on. `tools/check_rust_contract.py`
    /// holds this list to its own.
    const NOT_BUILT: [&'static str; 17] = [
        "serde",
        "serde_derive",
        "proc-macro2",
        "quote",
        "syn",
        "unicode-ident",
        "wasi",
        "windows-sys",
        "windows-targets",
        "windows_aarch64_gnullvm",
        "windows_aarch64_msvc",
        "windows_i686_gnu",
        "windows_i686_gnullvm",
        "windows_i686_msvc",
        "windows_x86_64_gnu",
        "windows_x86_64_gnullvm",
        "windows_x86_64_msvc",
    ];

    /// The packages of the system under `root`: `/` in the image.
    pub fn new(root: &Path) -> Self {
        Self { root: root.to_path_buf(), listing: Locked::new(None) }
    }

    /// `{runtime, os, packages}`. `os` is null when the system cannot be told, and `os.listed` is false when its packages cannot be read: a
    /// check must then say it did not see them, rather than read an empty list as a clean one.
    pub fn listing(&self) -> Value {
        self.listing.with(|listing| listing.get_or_insert_with(|| self.read()).clone())
    }

    fn read(&self) -> Value {
        let system = self.system();
        let mut packages = Self::crates();
        if let Some((_, version, true)) = &system {
            packages.extend(self.alpine(version));
        }
        let os = system.map(|(name, version, listed)| json!({"name": name, "version": version, "listed": listed}));
        json!({"runtime": {"name": "rust", "version": Self::compiler()}, "os": os, "packages": packages})
    }

    /// The version `rust-toolchain.toml` names.
    fn compiler() -> &'static str {
        Self::TOOLCHAIN
            .lines()
            .find_map(|line| line.trim().strip_prefix("channel"))
            .map_or("unknown", |value| value.trim().trim_start_matches('=').trim().trim_matches('"'))
    }

    /// The third-party crates of the build, each once, by name and version.
    fn crates() -> Vec<Value> {
        let mut found = Vec::new();
        for record in Self::LOCK.split("[[package]]").skip(1) {
            let field =
                |key: &str| record.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix(" = \"")?.strip_suffix('"'));
            if let (Some(name), Some(version), Some(_)) = (field("name"), field("version"), field("source"))
                && !Self::NOT_BUILT.contains(&name)
            {
                found.push((name, version));
            }
        }
        found.sort_unstable();
        found.dedup();
        found.into_iter().map(|(name, version)| json!({"ecosystem": "crates.io", "name": name, "version": version})).collect()
    }

    /// The system's `ID` and `VERSION_ID` from os-release, and whether its packages can be read; `None` when it names no system — on a Mac,
    /// say. A field written twice is the later one.
    fn system(&self) -> Option<(String, String, bool)> {
        let text = fs::read_to_string(self.root.join("etc").join("os-release")).ok()?;
        let mut fields = BTreeMap::new();
        for line in Letters::splitlines(&text) {
            if let Some((key, value)) = line.split_once('=') {
                fields.insert(Letters::strip(key).to_string(), Letters::strip(value).trim_matches(['"', '\'']).to_string());
            }
        }
        let name = fields.get("ID").filter(|name| !name.is_empty())?.clone();
        // absent-ok: a system that names no version is still named; with no release to go by, its packages are not listed.
        let version = fields.get("VERSION_ID").cloned().unwrap_or_default();
        let listed = name == "alpine" && RELEASE.is_match(&version) && self.root.join(Self::APK_DB).is_file();
        Some((name, version, listed))
    }

    /// Alpine's packages by their origin (`o:`), the version (`V:`) as apk wrote it, and the ecosystem as osv.dev names the release:
    /// Alpine:v3.22. A database that vanished between the two looks lists nothing more.
    fn alpine(&self, os_version: &str) -> Vec<Value> {
        let release: Vec<&str> = os_version.split('.').take(2).collect();
        let ecosystem = format!("Alpine:v{}", release.join("."));
        let Ok(bytes) = fs::read(self.root.join(Self::APK_DB)) else {
            return Vec::new();
        };
        let text = String::from_utf8_lossy(&bytes);
        let mut found: Vec<(String, String)> = Vec::new();
        for record in text.split("\n\n") {
            let mut fields: BTreeMap<char, &str> = BTreeMap::new();
            for line in Letters::splitlines(record) {
                let mut letters = line.chars();
                if let (Some(key), Some(':'), Some(_)) = (letters.next(), letters.next(), letters.clone().next()) {
                    fields.entry(key).or_insert(letters.as_str());
                }
            }
            let name = fields.get(&'o').or_else(|| fields.get(&'P')).filter(|name| !name.is_empty());
            let version = fields.get(&'V').filter(|version| !version.is_empty());
            if let (Some(name), Some(version)) = (name, version) {
                found.push((name.to_string(), version.to_string()));
            }
        }
        found.sort();
        found.dedup();
        found.into_iter().map(|(name, version)| json!({"ecosystem": ecosystem, "name": name, "version": version})).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three records of Alpine's database of installed packages, as apk writes it: libcrypto3 and libssl3 come from one source package,
    /// openssl; musl names its own.
    const APK: &str = "C:Q1abc=\nP:libcrypto3\nV:3.5.4-r0\nA:x86_64\no:openssl\nF:usr/lib\nR:libcrypto.so.3\na:0:0:755\n\nC:Q1def=\nP:libssl3\nV:3.5.4-r0\no:openssl\n\nP:musl\nV:1.2.5-r10\no:musl\n";

    struct System {
        root: PathBuf,
    }

    impl System {
        fn new(name: &str, os_release: Option<&str>, apk: Option<&str>) -> Self {
            let root = std::env::temp_dir().join(format!("lan-map-packages-{name}-{}", std::process::id()));
            drop(fs::remove_dir_all(&root));
            fs::create_dir_all(root.join("etc")).unwrap();
            if let Some(text) = os_release {
                fs::write(root.join("etc").join("os-release"), text).unwrap();
            }
            if let Some(text) = apk {
                let database = root.join(InstalledPackages::APK_DB);
                fs::create_dir_all(database.parent().unwrap()).unwrap();
                fs::write(database, text).unwrap();
            }
            Self { root }
        }

        fn listing(&self) -> Value {
            InstalledPackages::new(&self.root).listing()
        }
    }

    impl Drop for System {
        fn drop(&mut self) {
            drop(fs::remove_dir_all(&self.root));
        }
    }

    fn of(listing: &Value, start: &str) -> Vec<Value> {
        let packages = listing.get("packages").and_then(Value::as_array).unwrap();
        packages.iter().filter(|package| package["ecosystem"].as_str().unwrap().starts_with(start)).cloned().collect()
    }

    #[test]
    fn alpine_packages_go_by_their_source_beside_the_crates() {
        let system = System::new("alpine", Some("NAME=\"Alpine Linux\"\nID=alpine\nVERSION_ID=3.22.2\n"), Some(APK));
        let listing = system.listing();
        assert_eq!(listing["os"], json!({"name": "alpine", "version": "3.22.2", "listed": true}));
        assert_eq!(
            of(&listing, "Alpine"),
            [
                json!({"ecosystem": "Alpine:v3.22", "name": "musl", "version": "1.2.5-r10"}),
                json!({"ecosystem": "Alpine:v3.22", "name": "openssl", "version": "3.5.4-r0"})
            ]
        );
        // The compiler is the one rust-toolchain.toml names, the very file the Dockerfile builds by.
        assert_eq!(listing["runtime"], json!({"name": "rust", "version": InstalledPackages::compiler()}));
        assert!(InstalledPackages::compiler().starts_with("1."), "{listing}");
    }

    #[test]
    fn a_system_it_cannot_list_says_so_rather_than_look_clean() {
        let listing = System::new("debian", Some("ID=debian\nVERSION_ID=\"12\"\n"), Some(APK)).listing();
        assert_eq!(listing["os"], json!({"name": "debian", "version": "12", "listed": false}));
        assert!(of(&listing, "Alpine").is_empty());
    }

    #[test]
    fn no_system_to_tell_is_null() {
        assert_eq!(System::new("none", None, None).listing()["os"], Value::Null);
        assert_eq!(System::new("nameless", Some("VERSION_ID=3.22\n"), None).listing()["os"], Value::Null);
    }

    #[test]
    fn alpine_without_its_database_is_not_listed() {
        let listing = System::new("bare", Some("ID=alpine\nVERSION_ID=3.22.2\n"), None).listing();
        assert_eq!(listing["os"]["listed"], false);
    }

    #[test]
    fn the_crates_built_are_named_and_the_rest_are_not() {
        let listing = System::new("crates", None, None).listing();
        let crates = of(&listing, "crates.io");
        let names: Vec<&str> = crates.iter().map(|package| package["name"].as_str().unwrap()).collect();
        assert!(names.contains(&"serde_json") && names.contains(&"rustls"), "{names:?}");
        assert!(!names.contains(&"syn"), "named in the lock and never built");
        assert!(!names.contains(&"rules") && !names.contains(&"lan-map"), "our own are not packages");
    }
}
