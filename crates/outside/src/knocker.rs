//! Knocking on a device's doors: a TCP connection opened to each port and closed at once. Which ports, and whether the map may knock at
//! that address at all, are the rules' (`rules::ports`); here are the hands.

use std::net::{IpAddr, SocketAddr, TcpStream, UdpSocket};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// What knocks: the network itself, or a test's stand-in that says which doors count as open.
pub trait Knock: Send + Sync {
    /// Whether each port opened, in the order asked.
    fn knock(&self, ip: IpAddr, ports: &[u16]) -> Vec<bool>;

    /// Where the knocks at `ip` leave from: the map's own address on its way there; "" when the route cannot be told.
    fn watchpost(&self, ip: IpAddr) -> String;
}

/// Knocks at real doors, many at once.
#[derive(Debug, Clone, Copy)]
pub struct Knocker {
    wait: Duration,
    hands: usize,
}

impl Knocker {
    /// How long a door is waited for. Longer is truer on slow devices, and slower for everyone.
    pub const WAIT: Duration = Duration::from_millis(700);
    /// How many doors are tried at once.
    pub const HANDS: usize = 48;

    /// Knocks as the map always did.
    pub fn new() -> Self {
        Self { wait: Self::WAIT, hands: Self::HANDS }
    }

    /// Where the map knocks from. This is worth saying out loud: the knock comes from the map, at the map's own address, not from whoever
    /// is looking at it. If a closed border lies between the two, every door stays silent, and without this line an empty answer would
    /// read as "all shut". Nothing is sent: connecting a UDP socket only picks the route. "" when no route can be told.
    pub fn watchpost(ip: IpAddr) -> String {
        let probe = match ip {
            IpAddr::V4(_) => UdpSocket::bind("0.0.0.0:0"),
            IpAddr::V6(_) => UdpSocket::bind("[::]:0"),
        };
        probe
            .and_then(|probe| probe.connect(SocketAddr::new(ip, 9)).and_then(|()| probe.local_addr()))
            .map(|address| address.ip().to_string())
            // absent-ok: a route that cannot be told is said as nothing, and the page says it does not know where the knock came from.
            .unwrap_or_default()
    }

    /// This machine's own address on its way to `host`: which house on the map the map lives in. Loopback is no house: it only means
    /// the route could not be told, and so is "".
    pub fn address_toward(host: &str) -> String {
        let Ok(ip) = host.parse::<IpAddr>() else {
            return String::new();
        };
        let address = Self::watchpost(ip);
        if address.starts_with("127.") || address == "0.0.0.0" { String::new() } else { address }
    }
}

impl Default for Knocker {
    fn default() -> Self {
        Self::new()
    }
}

impl Knock for Knocker {
    fn watchpost(&self, ip: IpAddr) -> String {
        Knocker::watchpost(ip)
    }

    fn knock(&self, ip: IpAddr, ports: &[u16]) -> Vec<bool> {
        let mut opened = vec![false; ports.len()];
        for (start, hand) in ports.chunks(self.hands.max(1)).enumerate().map(|(round, hand)| (round * self.hands.max(1), hand)) {
            let (tell, heard) = mpsc::channel();
            let wait = self.wait;
            let knocks: Vec<_> = hand
                .iter()
                .enumerate()
                .map(|(at, port)| {
                    let tell = tell.clone();
                    let door = SocketAddr::new(ip, *port);
                    thread::spawn(move || {
                        // A hand that cannot tell is a door nobody opened: the answer is said as shut.
                        tell.send((start + at, TcpStream::connect_timeout(&door, wait).is_ok())).ok();
                    })
                })
                .collect();
            drop(tell);
            for (at, open) in heard {
                if let Some(slot) = opened.get_mut(at) {
                    *slot = open;
                }
            }
            for knock in knocks {
                // A hand that broke has said nothing; its door stays shut, as a door nobody opened.
                drop(knock.join());
            }
        }
        opened
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn an_open_door_and_a_shut_one_are_told_apart_in_their_order() {
        let open = TcpListener::bind("127.0.0.1:0").unwrap();
        let shut = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let ports = [shut, open.local_addr().unwrap().port(), shut];
        let knocked = Knocker { wait: Duration::from_millis(300), hands: 2 }.knock("127.0.0.1".parse().unwrap(), &ports);
        assert_eq!(knocked, [false, true, false]);
    }

    #[test]
    fn loopback_is_no_house_and_no_address_is_no_route() {
        assert_eq!(Knocker::address_toward("127.0.0.1"), "");
        assert_eq!(Knocker::address_toward("not an address"), "");
        assert_eq!(Knocker::watchpost("127.0.0.1".parse().unwrap()), "127.0.0.1");
    }
}
