//! The tests' stand-ins for what reaches out of the process: doors that open by a list rather than over the network, and the map's own
//! address from a file. Built in only with the `test-doubles` feature, which the image never has; each is switched on by its variable.

use crate::app::Here;
use outside::Knock;
use serde_json::Value;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::net::IpAddr;
use std::path::PathBuf;

/// Doors that count as open by a list (`LAN_MAP_TEST_DOORS`, a JSON list of port numbers), so a test never enters the network. Every
/// address knocked at is added to the file beside it, `<file>.asked`, one a line: a test reads there whether a knock was begun.
pub struct DoorsFile {
    /// The list of open ports.
    pub path: PathBuf,
}

impl Knock for DoorsFile {
    /// No route is told: the test's doors stand nowhere in the network.
    fn watchpost(&self, _ip: IpAddr) -> String {
        String::new()
    }

    fn knock(&self, ip: IpAddr, ports: &[u16]) -> Vec<bool> {
        let asked = self.path.with_extension("asked");
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(asked) {
            // A test that cannot learn of the knock fails on what it reads, not here.
            drop(writeln!(file, "{ip}"));
        }
        let text = fs::read_to_string(&self.path);
        let open: Vec<u16> = text
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|list| {
                list.as_array()
                    .map(|list| list.iter().filter_map(Value::as_u64).filter_map(|port| u16::try_from(port).ok()).collect())
            })
            // absent-ok: a test's list that cannot be read opens no door, and the test that wrote it fails on that at once.
            .unwrap_or_default();
        ports.iter().map(|port| open.contains(port)).collect()
    }
}

/// The map's own address from a file (`LAN_MAP_TEST_HERE`), read anew each time: a test moves the map from one house to another.
pub struct HereFile {
    /// The file holding the address.
    pub path: PathBuf,
}

impl Here for HereFile {
    fn address(&self) -> String {
        // absent-ok: no file is no address known, as the real route says when it cannot be told.
        fs::read_to_string(&self.path).map(|text| text.trim().to_string()).unwrap_or_default()
    }
}
