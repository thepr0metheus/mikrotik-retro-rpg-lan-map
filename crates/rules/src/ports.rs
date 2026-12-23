//! Which doors stand open on a device.
//!
//! A knock is an ordinary connection closed at once: the map sends nothing and reads nothing. A door that opens means somebody is listening
//! behind it. Who exactly, the map does not know and does not find out: it learns the number of the door and says who usually lives behind
//! one. So the caption is a guess by number, and it is called a guess.
//!
//! There are some seventy doors in the list, not all 65535. A full sweep means minutes of waiting and looks like an attack from outside,
//! while the doors people actually use are few.
//!
//! We knock over TCP only. A closed UDP door stays silent exactly as an open one does, and no honest answer comes from there — the map will
//! not lie about it.
//!
//! The knocking itself is `outside`'s: here is where it may knock (`Round::house`), at which doors (`Door::DOORS`), and what it tells
//! (`Round::payload`).

use crate::said::Said;
use crate::spans::Integer;
use serde_json::{Value, json};
use std::fmt;

#[path = "ports_house.rs"]
mod house;

use house::Spot;

/// A door: its number and who usually lives behind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Door {
    /// Its number.
    pub port: u16,
    /// What the service is called. A proper name (ssh, https) stands as it is; a common noun is a key, and the dictionary says it in the
    /// reader's language.
    pub name: &'static str,
}

impl Door {
    /// The doors we knock at, in order of number. Names only: what lives behind each door is said in web/lang/*.json.
    pub const DOORS: [Door; 67] = [
        Door::of(21, "ftp"),
        Door::of(22, "ssh"),
        Door::of(23, "telnet"),
        Door::of(25, "smtp"),
        Door::of(53, "dns"),
        Door::of(80, "http"),
        Door::of(110, "pop3"),
        Door::of(111, "rpcbind"),
        Door::of(135, "msrpc"),
        Door::of(139, "netbios"),
        Door::of(143, "imap"),
        Door::of(443, "https"),
        Door::of(445, "smb"),
        Door::of(515, "lpd"),
        Door::of(548, "afp"),
        Door::of(554, "rtsp"),
        Door::of(587, "smtp"),
        Door::of(631, "ipp"),
        Door::of(873, "rsync"),
        Door::of(902, "vmware"),
        Door::of(1400, "sonos"),
        Door::of(1883, "mqtt"),
        Door::of(2049, "nfs"),
        Door::of(2222, "ssh"),
        Door::of(2375, "docker"),
        Door::of(2376, "docker"),
        Door::of(3000, "door.web"),
        Door::of(3128, "proxy"),
        Door::of(3306, "mysql"),
        Door::of(3389, "rdp"),
        Door::of(3493, "nut"),
        Door::of(4444, "door.web"),
        Door::of(5000, "DSM"),
        Door::of(5001, "DSM"),
        Door::of(5006, "door.web"),
        Door::of(5432, "postgres"),
        Door::of(5555, "adb"),
        Door::of(5678, "n8n"),
        Door::of(5900, "vnc"),
        Door::of(6379, "redis"),
        Door::of(7000, "airplay"),
        Door::of(8000, "door.web"),
        Door::of(8006, "proxmox"),
        Door::of(8008, "door.web"),
        Door::of(8009, "cast"),
        Door::of(8065, "mattermost"),
        Door::of(8080, "door.web"),
        Door::of(8081, "door.web"),
        Door::of(8096, "jellyfin"),
        Door::of(8123, "home assistant"),
        Door::of(8200, "dlna"),
        Door::of(8443, "door.web"),
        Door::of(8888, "door.web"),
        Door::of(9000, "door.web"),
        Door::of(9090, "door.web"),
        Door::of(9100, "door.print"),
        Door::of(9200, "elastic"),
        Door::of(11434, "ollama"),
        Door::of(19999, "netdata"),
        Door::of(25565, "minecraft"),
        Door::of(25566, "minecraft"),
        Door::of(25567, "minecraft"),
        Door::of(32400, "plex"),
        Door::of(49152, "door.web"),
        Door::of(50000, "DSM"),
        Door::of(50001, "DSM"),
        Door::of(50002, "DSM"),
    ];

    /// Doors we never knock at, but can still name. The map knocks at our own houses only, while a walk goes out into the world far more
    /// often than it goes next door — and "17.242.218.132:5223" says nothing at all. Many of these are udp, where a knock proves nothing
    /// either way.
    pub const AFIELD: [Door; 43] = [
        Door::of(67, "dhcp"),
        Door::of(68, "dhcp"),
        Door::of(69, "tftp"),
        Door::of(88, "kerberos"),
        Door::of(123, "ntp"),
        Door::of(137, "netbios"),
        Door::of(138, "netbios"),
        Door::of(161, "snmp"),
        Door::of(162, "snmp"),
        Door::of(179, "bgp"),
        Door::of(389, "ldap"),
        Door::of(465, "smtp"),
        Door::of(500, "ipsec"),
        Door::of(514, "syslog"),
        Door::of(636, "ldap"),
        Door::of(853, "dns"),
        Door::of(993, "imap"),
        Door::of(995, "pop3"),
        Door::of(1194, "openvpn"),
        Door::of(1701, "l2tp"),
        Door::of(1723, "pptp"),
        Door::of(1812, "radius"),
        Door::of(1813, "radius"),
        Door::of(1900, "ssdp"),
        Door::of(3478, "stun"),
        Door::of(3479, "stun"),
        Door::of(4500, "ipsec"),
        Door::of(5060, "sip"),
        Door::of(5061, "sip"),
        Door::of(5222, "xmpp"),
        Door::of(5223, "door.apple-push"),
        Door::of(5228, "door.google-push"),
        Door::of(5229, "door.google-push"),
        Door::of(5230, "door.google-push"),
        Door::of(5353, "mdns"),
        Door::of(5355, "llmnr"),
        Door::of(5938, "teamviewer"),
        Door::of(8291, "winbox"),
        Door::of(8728, "door.router-api"),
        Door::of(8729, "door.router-api"),
        Door::of(8883, "mqtt"),
        Door::of(27017, "mongodb"),
        Door::of(51820, "wireguard"),
    ];

    /// The few doors that mean something else over udp. The number is the same, the neighbour behind it is not: 5678 is n8n when a program
    /// waits there for a browser, and MikroTik's own neighbour discovery when it is shouted at the whole network at once.
    pub const BY_UDP: [Door; 1] = [Door::of(5678, "door.mndp")];

    /// The door of this number, and who usually lives behind it.
    pub const fn of(port: u16, name: &'static str) -> Self {
        Self { port, name }
    }

    /// The key of the caption. One door, one line in the dictionary.
    pub fn about(&self) -> String {
        format!("door.{}", self.port)
    }

    /// The door as the page reads it: `{"port", "name", "about"}`.
    pub fn payload(&self) -> Value {
        json!({"port": self.port, "name": self.name, "about": self.about()})
    }

    /// Who usually lives behind this door: a guess by number, and it is called a guess. Every door we can name counts, knocked at or not;
    /// over `udp` the few of `BY_UDP` come first.
    ///
    /// `None` when the number says nothing — better a bare port than a confident wrong name. `port` is read as Python's `int()` reads it;
    /// `protocol` is the router's word for it.
    pub fn behind(port: &str, protocol: &str) -> Option<&'static str> {
        let number = Integer::read(port).and_then(|number| u16::try_from(number).ok())?;
        let over_udp: &[Door] = if protocol == "udp" { &Self::BY_UDP } else { &[] };
        over_udp.iter().chain(&Self::DOORS).chain(&Self::AFIELD).find(|door| door.port == number).map(|door| door.name)
    }
}

/// An address we will not knock at. The reason is a phrase, said in the reader's language.
#[derive(Debug, Clone, PartialEq)]
pub struct Locked {
    /// Why: `knock.not-an-address` or `knock.only-at-home`.
    pub said: Said,
}

impl fmt::Display for Locked {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.said.key())
    }
}

impl std::error::Error for Locked {}

/// A round of every door at one device: what the page is told, unchanged. `outside`'s knocker fills it in.
#[derive(Debug, Clone, PartialEq)]
pub struct Round {
    /// The device, as `Round::house` wrote it.
    pub ip: String,
    /// The map's own address the knocks left from; empty when it could not be learned. Worth saying out loud: the knock comes from the
    /// map, at the map's own address, not from whoever is looking at it. If a closed border lies between the two, every door stays silent,
    /// and without this line an empty answer would read as "all shut".
    pub from: String,
    /// How many doors were knocked at.
    pub knocked: usize,
    /// The doors that opened, in the order they were knocked at.
    pub open: Vec<Door>,
    /// How long the round took, in seconds.
    pub took: f64,
}

impl Round {
    /// An address we may knock at: our own house only, the map never goes outside. It comes back as Python's `ipaddress` writes it.
    pub fn house(ip: &str) -> Result<String, Locked> {
        let spot = Spot::read(ip).ok_or_else(|| Locked { said: Said::of("knock.not-an-address") })?;
        if !spot.is_private() || spot.is_loopback() || spot.is_unspecified() {
            return Err(Locked { said: Said::of("knock.only-at-home") });
        }
        Ok(spot.to_string())
    }

    /// The answer: `{"ip", "from", "knocked", "open": [{"port", "name", "about"}], "took"}`, `took` in tenths of a second.
    pub fn payload(&self) -> Value {
        json!({
            "ip": self.ip,
            "from": self.from,
            "knocked": self.knocked,
            "open": self.open.iter().map(Door::payload).collect::<Vec<Value>>(),
            "took": Self::tenths(self.took),
        })
    }

    /// Seconds as Python's `round(seconds, 1)` gives them: the tenth nearest the exact value, a tie to the even one — which is what Rust
    /// writes for `{:.1}`, read back.
    fn tenths(seconds: f64) -> f64 {
        // A float's own writing always reads back: the fallback is never taken.
        format!("{seconds:.1}").parse().unwrap_or(seconds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tongue::Shelf;
    use std::collections::BTreeSet;

    fn shelf() -> Shelf {
        Shelf::of([
            ("en".to_string(), serde_json::from_str(include_str!("../../../web/lang/en.json")).unwrap()),
            ("ru".to_string(), serde_json::from_str(include_str!("../../../web/lang/ru.json")).unwrap()),
        ])
    }

    // --- DoorsTest --------------------------------------------------------------------------------------------------------------------

    #[test]
    fn the_list_is_sorted_and_says_something_about_every_door() {
        let ports: Vec<u16> = Door::DOORS.iter().map(|door| door.port).collect();
        assert!(ports.is_sorted(), "the doors are out of order");
        assert_eq!(ports.iter().collect::<BTreeSet<_>>().len(), ports.len(), "a door is described twice");
        let plain = shelf().tongue("en");
        for door in Door::DOORS {
            assert!(!door.name.is_empty(), "{}", door.port);
            assert_ne!(plain.say(&door.about(), &[]), door.about(), "the dictionary has no line for this door: {}", door.port);
        }
    }

    /// Two lists, one set of numbers: a door named twice would answer twice, differently.
    #[test]
    fn the_doors_we_only_name_are_in_order_and_hold_no_twins() {
        let afield: Vec<u16> = Door::AFIELD.iter().map(|door| door.port).collect();
        assert!(afield.is_sorted(), "the doors afield are out of order");
        let both: Vec<u16> = Door::DOORS.iter().chain(&Door::AFIELD).map(|door| door.port).collect();
        assert_eq!(both.iter().collect::<BTreeSet<_>>().len(), both.len(), "a door is in both lists");
        for door in Door::AFIELD {
            assert!(!door.name.is_empty(), "{}", door.port);
        }
    }

    // --- HouseTest --------------------------------------------------------------------------------------------------------------------

    #[test]
    fn the_map_knocks_only_into_its_own_network() {
        assert_eq!(Round::house("192.168.88.5").as_deref(), Ok("192.168.88.5"));
        for stranger in ["8.8.8.8", "127.0.0.1", "0.0.0.0", "not an address", ""] {
            assert!(Round::house(stranger).is_err(), "{stranger:?}");
        }
    }

    // --- KnockTest: its knocks are real connections, outside::Knocker's. What stays here is what the answer tells. ------------------

    #[test]
    fn the_answer_tells_which_doors_opened_and_from_where_we_knocked() {
        let port = 40123;
        let doors = [Door::of(port, "test"), Door::of(port + 1, "test")];
        let round =
            Round { ip: "127.0.0.1".into(), from: "127.0.0.1".into(), knocked: doors.len(), open: vec![doors[0]], took: 0.01 };
        let answer = round.payload();
        let open: Vec<u64> = answer["open"].as_array().unwrap().iter().map(|row| row["port"].as_u64().unwrap()).collect();
        assert_eq!(open, [u64::from(port)]);
        assert_eq!(answer["open"][0]["about"], format!("door.{port}"));
        assert_eq!(answer["knocked"], 2);
        assert!(!answer["from"].as_str().unwrap().is_empty(), "the map must say which address it knocked from");
    }

    // --- BehindTest -------------------------------------------------------------------------------------------------------------------

    #[test]
    fn a_knocked_door_is_named() {
        assert_eq!(Door::behind("22", ""), Some("ssh"));
    }

    /// A walk goes out to 123 and 5223 far more often than to anything we knock at.
    #[test]
    fn a_door_we_never_knock_at_is_named_all_the_same() {
        assert_eq!(Door::behind("123", ""), Some("ntp"));
        assert_eq!(Door::behind("5223", ""), Some("door.apple-push"));
    }

    /// 5678 is n8n when a program waits there, and MikroTik's neighbours when it is shouted.
    #[test]
    fn over_udp_a_door_may_hold_somebody_else() {
        assert_eq!(Door::behind("5678", "tcp"), Some("n8n"));
        assert_eq!(Door::behind("5678", "udp"), Some("door.mndp"));
    }

    /// Better a bare port than a confident wrong name.
    #[test]
    fn a_number_that_says_nothing_says_nothing() {
        assert_eq!(Door::behind("64321", ""), None);
        assert_eq!(Door::behind("", ""), None);
    }

    // --- the edges, as python3.14 answers them ----------------------------------------------------------------------------------------

    #[test]
    fn a_door_is_read_by_its_number_as_python_reads_one() {
        for (port, protocol, named) in [
            (" 22 ", "", Some("ssh")),
            ("+22", "", Some("ssh")),
            ("2_2", "", Some("ssh")),
            ("22", "udp", Some("ssh")),
            ("\u{1c}22", "", None),
            ("70000", "", None),
            ("-22", "", None),
            ("443/tcp", "", None),
        ] {
            assert_eq!(Door::behind(port, protocol), named, "{port:?} {protocol}");
        }
    }

    #[test]
    fn a_refusal_says_why_and_a_house_is_written_as_python_writes_it() {
        let refused = |ip: &str| Round::house(ip).unwrap_err().said.key().to_string();
        for ip in ["not an address", "", " 192.168.88.5", "fe80::1%"] {
            assert_eq!(refused(ip), "knock.not-an-address", "{ip:?}");
        }
        for ip in [
            "8.8.8.8",
            "127.0.0.1",
            "0.0.0.0",
            "::1",
            "::",
            "100.64.0.1",
            "192.0.0.9",
            "::ffff:8.8.8.8",
            "::1.2.3.4",
            "172.32.0.1",
            "2001:3::1",
        ] {
            assert_eq!(refused(ip), "knock.only-at-home", "{ip}");
        }
        for ip in [
            "192.168.88.5",
            "::ffff:192.168.88.5",
            "fe80::1%eth0",
            "fd00::1",
            "192.0.0.8",
            "2001:db8::1",
            "169.254.1.1",
            "10.0.0.1",
            "172.31.255.255",
        ] {
            assert_eq!(Round::house(ip).as_deref(), Ok(ip));
        }
        assert_eq!(Round::house("::ffff:c0a8:5805").as_deref(), Ok("::ffff:192.168.88.5"));
        assert_eq!(
            Round::house("8.8.8.8").unwrap_err().to_string(),
            "knock.only-at-home",
            "the error says its key, as Python's did"
        );
        let ru = shelf().tongue("ru");
        assert_eq!(ru.tell(&Round::house("8.8.8.8").unwrap_err().said), "карта стучится только в свою сеть");
    }

    #[test]
    fn the_answer_is_what_the_page_reads_and_took_is_in_tenths_as_python_rounds() {
        let round =
            Round { ip: "192.168.88.5".into(), from: "192.168.88.2".into(), knocked: 67, open: vec![Door::DOORS[1]], took: 0.25 };
        let answer = round.payload();
        assert_eq!(
            answer,
            json!({"ip": "192.168.88.5", "from": "192.168.88.2", "knocked": 67,
                   "open": [{"port": 22, "name": "ssh", "about": "door.22"}], "took": 0.2})
        );
        assert_eq!(answer.as_object().unwrap().keys().collect::<Vec<_>>(), ["ip", "from", "knocked", "open", "took"]);
        // Each as python3.14 gives `round(seconds, 1)`.
        for (seconds, tenths) in
            [(0.25, 0.2), (0.35, 0.3), (0.05, 0.1), (2.675, 2.7), (1.25, 1.2), (0.15, 0.1), (0.75, 0.8), (12.96, 13.0)]
        {
            assert_eq!(Round::tenths(seconds), tenths, "{seconds}");
        }
    }
}
