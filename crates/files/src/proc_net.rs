//! The kernel's TCP tables on the disk: `tcp` and `tcp6` under `/proc/net`, read whole, as `rules::listening` asks for them.

use rules::listening::{Listening, Table, Tables};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The folder the kernel keeps its tables in: `/proc/net` on Linux. The map lives in the host's network, so its container's tables are the
/// host's.
#[derive(Debug, Clone)]
pub struct ProcNet {
    folder: PathBuf,
}

impl ProcNet {
    /// The tables under this folder.
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// What listens on the host now, by the tables under `folder`. `None`: a system that keeps no such folder, where the ports are not known
    /// and the answer says so.
    pub fn listening(folder: Option<&Path>) -> Listening {
        match folder {
            Some(folder) => Listening::read(Some(&Self::new(folder.to_path_buf()))),
            None => Listening::read(None),
        }
    }
}

impl Tables for ProcNet {
    fn table(&self, name: &str) -> Table {
        match fs::read(self.folder.join(name)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Table::Absent,
            Err(_) => Table::Unreadable,
            Ok(bytes) if bytes.is_ascii() => String::from_utf8(bytes).map_or(Table::Unreadable, Table::Text),
            Ok(_) => Table::Unreadable,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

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

    /// A folder of the test's own, standing for /proc/net.
    fn net(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("lan-map-proc-net-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&folder));
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn write(net: &Path, name: &str, rows: &[String]) {
        fs::write(net.join(name), format!("{HEAD}{}", rows.concat())).unwrap();
    }

    #[test]
    fn listening_ports_come_from_both_tables_and_connections_do_not() {
        let net = net("both");
        write(
            &net,
            "tcp",
            &[
                row(0, LOOPBACK, 18091, "0A", NOBODY),
                row(1, ANY, 443, "0A", NOBODY),
                row(2, LOOPBACK, 18150, "01", &format!("{LOOPBACK}:C350")),
            ],
        );
        write(&net, "tcp6", &[row(0, LOOPBACK6, 18140, "0A", NOBODY), row(1, LOOPBACK6, 18160, "06", NOBODY)]);
        assert_eq!(ProcNet::listening(Some(&net)), Listening::Ports(BTreeSet::from([18091, 443, 18140])));
        fs::remove_dir_all(&net).unwrap();
    }

    #[test]
    fn with_ipv6_off_the_ipv4_table_is_enough() {
        let net = net("ipv4");
        write(&net, "tcp", &[row(0, LOOPBACK, 18091, "0A", NOBODY)]);
        assert_eq!(ProcNet::listening(Some(&net)), Listening::Ports(BTreeSet::from([18091])));
        fs::remove_dir_all(&net).unwrap();
    }

    #[test]
    fn with_no_tables_the_ports_are_not_known_rather_than_none() {
        let net = net("none");
        assert_eq!(ProcNet::listening(Some(&net)), Listening::UNASKED);
        assert_eq!(ProcNet::listening(None), Listening::UNASKED);
        fs::remove_dir_all(&net).unwrap();
    }

    #[test]
    fn a_row_that_does_not_read_makes_the_whole_table_unknown() {
        let net = net("row");
        write(&net, "tcp", &[row(0, LOOPBACK, 18091, "0A", NOBODY), "   1: nonsense 00000000:0000 0A\n".to_string()]);
        assert_eq!(ProcNet::listening(Some(&net)), Listening::Unknown(rules::listening::Missing::Unreadable));
        fs::remove_dir_all(&net).unwrap();
    }

    #[test]
    fn a_table_that_is_no_text_of_the_kernel_does_not_read() {
        let net = net("strange");
        write(&net, "tcp", &[row(0, LOOPBACK, 18091, "0A", NOBODY)]);
        fs::write(net.join("tcp6"), "  sl  адрес\n").unwrap();
        assert_eq!(ProcNet::listening(Some(&net)), Listening::Unknown(rules::listening::Missing::Unreadable), "past ASCII");
        fs::remove_file(net.join("tcp6")).unwrap();
        fs::create_dir(net.join("tcp6")).unwrap();
        assert_eq!(ProcNet::listening(Some(&net)), Listening::Unknown(rules::listening::Missing::Unreadable), "a folder");
        fs::remove_dir_all(&net).unwrap();
    }
}
