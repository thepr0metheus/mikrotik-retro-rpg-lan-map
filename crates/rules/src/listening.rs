//! What listens on the map's host, from the kernel's own TCP tables, and the port a new app on that host takes next.
//!
//! The map lives in the host's network (`network_mode: host` in compose.yaml), so /proc/net in its container is the host's: every listening
//! socket of the NAS, Docker's and DSM's own included. Only the numbers of listening ports are read. No address and no connection leaves this
//! module, and the ports themselves are shown nowhere: they only decide which port is free. The tables are read from the disk by
//! `files::proc_net`; here they are text.

use crate::letters::Letters;
use serde_json::{Map, Value};
use std::collections::BTreeSet;

/// Why the ports something listens on are not known. Each is a key of the dictionaries: the answer names it, and the page tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// The kernel was not asked, or keeps no IPv4 table where it was.
    NoTables,
    /// A table is there and does not read as one.
    Unreadable,
}

impl Missing {
    /// Its key in the dictionaries.
    pub fn key(self) -> &'static str {
        match self {
            Self::NoTables => "free-port.no-tables",
            Self::Unreadable => "free-port.unreadable",
        }
    }
}

/// A table of the kernel, as reading it went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Table {
    /// There is no such table: the IPv6 one is missing when IPv6 is off.
    Absent,
    /// It is there and cannot be read, or holds more than ASCII, which the kernel never writes.
    Unreadable,
    /// What it says.
    Text(String),
}

/// The folder the kernel keeps its tables in: `/proc/net` on Linux, read by `files::proc_net::ProcNet`; texts, in a test.
pub trait Tables {
    /// The table of this name: `tcp`, `tcp6`.
    fn table(&self, name: &str) -> Table;
}

/// The TCP ports something listens on, or why they are not known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listening {
    /// The ports.
    Ports(BTreeSet<u16>),
    /// They are not known, and why: the answer says so rather than call every port free.
    Unknown(Missing),
}

impl Listening {
    /// (table, may be absent): the IPv6 table is missing when IPv6 is off.
    pub const TABLES: [(&'static str, bool); 2] = [("tcp", false), ("tcp6", true)];
    /// The state column of a listening socket.
    pub const LISTEN: &'static str = "0A";
    /// Nobody asked the kernel: the answer says so rather than call every port free.
    pub const UNASKED: Self = Self::Unknown(Missing::NoTables);

    /// From the folder the kernel keeps its tables in; `None` elsewhere than on Linux, where there is none. One row that listens and does not
    /// read makes every port unknown: a port left out would be called free.
    pub fn read(folder: Option<&dyn Tables>) -> Self {
        let Some(folder) = folder else {
            return Self::UNASKED;
        };
        let mut found = BTreeSet::new();
        for (name, optional) in Self::TABLES {
            let text = match folder.table(name) {
                Table::Absent if optional => continue,
                Table::Absent => return Self::Unknown(Missing::NoTables),
                Table::Unreadable => return Self::Unknown(Missing::Unreadable),
                Table::Text(text) => text,
            };
            for row in Letters::splitlines(&text).into_iter().skip(1) {
                match Self::port(row) {
                    Ok(port) => found.extend(port),
                    Err(why) => return Self::Unknown(why),
                }
            }
        }
        Self::Ports(found)
    }

    /// The port one row of a table listens on: `None` for a row that does not listen, a refusal for one that does and does not read. The
    /// second column is the local address and its port in hex (`0100007F:46BB`), the fourth the state.
    fn port(row: &str) -> Result<Option<u16>, Missing> {
        let fields = Letters::words(row);
        if fields.get(3) != Some(&Self::LISTEN) {
            return Ok(None);
        }
        let local = fields.get(1).and_then(|local| local.rsplit_once(':'));
        local.and_then(|(_, port)| u16::from_str_radix(port, 16).ok()).map(Some).ok_or(Missing::Unreadable)
    }

    /// The ports, when they are known.
    pub fn ports(&self) -> Option<&BTreeSet<u16>> {
        match self {
            Self::Ports(ports) => Some(ports),
            Self::Unknown(_) => None,
        }
    }

    /// Why they are not known; `None` when they are.
    pub fn missing(&self) -> Option<Missing> {
        match self {
            Self::Ports(_) => None,
            Self::Unknown(why) => Some(*why),
        }
    }
}

/// The ports a new app on the NAS may take, in the order it takes them: 18150, 18160, …
pub struct FreePort;

impl FreePort {
    /// The first of them.
    pub const FIRST: u16 = 18150;
    /// The step from one to the next.
    pub const STEP: u16 = 10;
    /// The last of them.
    pub const LAST: u16 = 18990;

    /// The span, as an answer names it: `{"first", "last", "step"}`.
    pub fn span() -> Map<String, Value> {
        let mut span = Map::new();
        span.insert("first".into(), Self::FIRST.into());
        span.insert("last".into(), Self::LAST.into());
        span.insert("step".into(), Self::STEP.into());
        span
    }

    /// The first port not taken; `None` when every one is.
    pub fn first(taken: &BTreeSet<u16>) -> Option<u16> {
        (Self::FIRST..=Self::LAST).step_by(usize::from(Self::STEP)).find(|port| !taken.contains(port))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The kernel's folder as a table of texts: a name it does not hold is absent.
    struct Folder(Vec<(&'static str, Table)>);

    impl Tables for Folder {
        fn table(&self, name: &str) -> Table {
            self.0.iter().find(|(have, _)| *have == name).map_or(Table::Absent, |(_, table)| table.clone())
        }
    }

    const HEAD: &str = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n";

    const LOOPBACK: &str = "0100007F";
    const ANY: &str = "00000000";
    const LOOPBACK6: &str = "00000000000000000000000001000000";
    const NOBODY: &str = "00000000:0000";

    /// One socket as /proc/net/tcp writes it: the port in hex, the state in hex, 0A listening.
    fn row(number: u32, local: &str, port: u16, state: &str, remote: &str) -> String {
        format!(
            "{number:4}: {local}:{port:04X} {remote} {state} 00000000:00000000 00:00000000 00000000  1026        0 {} 1 0000000000000000 100 0 0 10 0\n",
            40000 + number
        )
    }

    fn text(rows: &[String]) -> Table {
        Table::Text(format!("{HEAD}{}", rows.concat()))
    }

    fn read(tables: Vec<(&'static str, Table)>) -> Listening {
        Listening::read(Some(&Folder(tables)))
    }

    #[test]
    fn listening_ports_come_from_both_tables_and_connections_do_not() {
        let tcp = text(&[
            row(0, LOOPBACK, 18091, "0A", NOBODY),
            row(1, ANY, 443, "0A", NOBODY),
            row(2, LOOPBACK, 18150, "01", &format!("{LOOPBACK}:C350")),
        ]);
        let tcp6 = text(&[row(0, LOOPBACK6, 18140, "0A", NOBODY), row(1, LOOPBACK6, 18160, "06", NOBODY)]);
        assert_eq!(read(vec![("tcp", tcp), ("tcp6", tcp6)]), Listening::Ports(BTreeSet::from([18091, 443, 18140])));
    }

    #[test]
    fn without_the_ipv4_table_or_any_folder_the_ports_are_not_known() {
        let tcp6 = text(&[row(0, LOOPBACK6, 18140, "0A", NOBODY)]);
        assert_eq!(read(vec![("tcp6", tcp6)]), Listening::Unknown(Missing::NoTables));
        assert_eq!(Listening::read(None), Listening::UNASKED);
        assert_eq!((Listening::UNASKED.ports(), Listening::UNASKED.missing()), (None, Some(Missing::NoTables)));
        assert_eq!(Missing::NoTables.key(), "free-port.no-tables");
    }

    #[test]
    fn a_listening_row_that_does_not_read_makes_every_port_unknown() {
        // The kernel writes a port as four hex digits. Python's `int(…, 16)` took a longer one as a number past any port; here such a table
        // is no table of the kernel's.
        for bad in
            ["   1: nonsense 00000000:0000 0A\n", "   1: 0100007F: 00000000:0000 0A\n", "   1: 0100007F:1FFFF 00000000:0000 0A\n"]
        {
            let tcp = Table::Text(format!("{HEAD}{}{bad}", row(0, LOOPBACK, 18091, "0A", NOBODY)));
            assert_eq!(read(vec![("tcp", tcp)]), Listening::Unknown(Missing::Unreadable), "{bad}");
        }
        assert_eq!(read(vec![("tcp", text(&[])), ("tcp6", Table::Unreadable)]), Listening::Unknown(Missing::Unreadable));
        assert_eq!(Missing::Unreadable.key(), "free-port.unreadable");
    }

    #[test]
    fn short_rows_and_the_head_are_no_sockets() {
        let tcp = Table::Text(format!("  sl  local_address 0A\n\n   7: 0100007F:46BB\n{}", row(0, LOOPBACK, 22, "0a", NOBODY)));
        assert_eq!(read(vec![("tcp", tcp)]), Listening::Ports(BTreeSet::new()));
        assert_eq!(Listening::Ports(BTreeSet::from([22])).ports(), Some(&BTreeSet::from([22])));
    }

    #[test]
    fn the_first_port_nothing_holds_in_steps_of_ten() {
        assert_eq!(FreePort::first(&BTreeSet::new()), Some(18150));
        assert_eq!(FreePort::first(&BTreeSet::from([18150, 18160, 18175])), Some(18170));
        assert_eq!(Value::Object(FreePort::span()), json!({"first": 18150, "last": 18990, "step": 10}));
    }

    #[test]
    fn with_every_port_taken_there_is_none() {
        let every: BTreeSet<u16> = (18150..18991).step_by(10).collect();
        assert_eq!(FreePort::first(&every), None);
        assert_eq!(every.len(), 85);
    }
}
