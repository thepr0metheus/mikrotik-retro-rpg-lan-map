//! Reading the router: REST over https, GET only, trusting exactly its own certificate.
//!
//! The map changes nothing on the router, so the client simply has no way to write: it sends GET and nothing else. The user on the router
//! has no write permission either — two locks, not one.

use crate::answer::Answer;
use crate::pinned::Pinned;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use rules::{Said, Snapshot};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, StreamOwned};
use serde_json::{Map, Value};
use std::fmt;
use std::io::Write as _;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

/// No data from the router: no answer, a refused login, or something that is not JSON. The phrase says which.
#[derive(Debug, Clone, PartialEq)]
pub struct RouterError {
    /// Why, as a phrase waiting for a language.
    pub said: Said,
}

impl fmt::Display for RouterError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.said.key())
    }
}

impl std::error::Error for RouterError {}

/// What answers the map's questions about tables: the router itself, or a test's stand-in.
pub trait Tables: Send + Sync {
    /// A router table as it gives it: rows, or one object.
    fn get(&self, path: &str) -> Result<Value, RouterError>;

    /// Every table a snapshot holds, asked one by one, as taken at `taken`. A table the router may lack is written down as missing, with
    /// why; any other refusal ends the walk, for a snapshot without it would be drawn wrong rather than drawn short.
    fn snapshot(&self, taken: &str) -> Result<Snapshot, RouterError> {
        let mut tables = Map::new();
        let mut missing = Map::new();
        for path in Snapshot::PATHS {
            match self.get(path) {
                Ok(rows) => drop(tables.insert(path.to_string(), rows)),
                Err(error) if Snapshot::OPTIONAL.contains(&path) => drop(missing.insert(path.to_string(), error.said.payload())),
                Err(error) => return Err(error),
            }
        }
        Ok(Snapshot::new(taken, tables, missing))
    }
}

/// The router's REST client. A table path ("ip/firewall/filter") becomes one GET.
pub struct RouterRest {
    host: String,
    auth: String,
    tls: Arc<ClientConfig>,
    timeout: Duration,
}

impl RouterRest {
    /// How the map introduces itself.
    pub const AGENT: &'static str = "lan-map (read-only)";
    /// How long one question may take, as Python waited.
    pub const TIMEOUT: Duration = Duration::from_secs(8);

    /// The client of the router at `host`, logging in as `user`, trusting the certificate in `pem` and no other. A certificate that does
    /// not read is said so at once, not at the first question.
    pub fn new(host: &str, user: &str, password: &str, pem: &[u8]) -> Result<Self, RouterError> {
        let refused = |why: String| RouterError { said: Said::of("router.no-answer").with("path", "").with("why", why) };
        let certificate =
            CertificateDer::from_pem_slice(pem).map_err(|error| refused(format!("the router's certificate: {error}")))?;
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let tls = ClientConfig::builder_with_provider(Arc::clone(&provider))
            .with_safe_default_protocol_versions()
            .map_err(|error| refused(error.to_string()))?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(Pinned::new(certificate, &provider)))
            .with_no_client_auth();
        let auth = format!("Basic {}", STANDARD.encode(format!("{user}:{password}")));
        Ok(Self { host: host.to_string(), auth, tls: Arc::new(tls), timeout: Self::TIMEOUT })
    }

    /// The same client, waiting at most `timeout` for an answer: the tests do not wait eight seconds for a silence.
    #[must_use]
    pub fn waiting(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    fn ask(&self, path: &str) -> std::io::Result<Answer> {
        let address = self.address()?;
        let stream = TcpStream::connect_timeout(&address, self.timeout)?;
        stream.set_read_timeout(Some(self.timeout))?;
        stream.set_write_timeout(Some(self.timeout))?;
        let host = self.host.split_once(':').map_or(self.host.as_str(), |(host, _)| host);
        let name = ServerName::try_from(host.to_string()).map_err(|error| std::io::Error::other(error.to_string()))?;
        let link = ClientConnection::new(Arc::clone(&self.tls), name).map_err(std::io::Error::other)?;
        let mut tls = StreamOwned::new(link, stream);
        let request = format!(
            "GET /rest/{path} HTTP/1.1\r\nHost: {}\r\nAuthorization: {}\r\nAccept: application/json\r\nUser-Agent: {}\r\nConnection: close\r\n\r\n",
            self.host,
            self.auth,
            Self::AGENT
        );
        tls.write_all(request.as_bytes())?;
        tls.flush()?;
        Answer::read(&mut tls)
    }

    /// The router's address: `host`, or `host:port`, port 443 by default.
    fn address(&self) -> std::io::Result<SocketAddr> {
        let with_port =
            if self.host.contains(':') && !self.host.starts_with('[') { self.host.clone() } else { format!("{}:443", self.host) };
        with_port.to_socket_addrs()?.next().ok_or_else(|| std::io::Error::other(format!("no address for {}", self.host)))
    }

    /// The router's refusal in words: 401 and "not allowed" call for different fixes.
    pub fn refusal(path: &str, status: u16, reason: &str, body: &[u8]) -> Said {
        let detail = serde_json::from_slice::<Value>(body)
            .ok()
            .and_then(|value| value.get("detail").and_then(Value::as_str).map(str::to_string))
            // absent-ok: the body is optional; the status code already says enough.
            .unwrap_or_default();
        if status == 401 {
            return Said::of("router.bad-password").with("path", path);
        }
        if detail.contains("not allowed") {
            return Said::of("router.not-allowed").with("path", path).with("code", status).with("detail", detail);
        }
        let detail = if detail.is_empty() { reason.to_string() } else { detail };
        Said::of("router.refused").with("path", path).with("code", status).with("detail", detail)
    }
}

impl Tables for RouterRest {
    /// A router table as a list of rows; values are strings, as RouterOS gives them.
    fn get(&self, path: &str) -> Result<Value, RouterError> {
        let path = path.trim_matches('/');
        let answer = self
            .ask(path)
            .map_err(|why| RouterError { said: Said::of("router.no-answer").with("path", path).with("why", why.to_string()) })?;
        if !(200..300).contains(&answer.status) {
            return Err(RouterError { said: Self::refusal(path, answer.status, &answer.reason, &answer.body) });
        }
        let text =
            String::from_utf8(answer.body).map_err(|_| RouterError { said: Said::of("router.not-json").with("path", path) })?;
        serde_json::from_str(&text).map_err(|_| RouterError { said: Said::of("router.not-json").with("path", path) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read as _;
    use std::net::TcpListener;

    /// A certificate of no router at all, made for these tests and its key thrown away: the client is checked without this home's own
    /// router certificate, which stays out of the public copy.
    const CERTIFICATE: &[u8] = include_bytes!("test-cert.pem");

    #[test]
    fn a_refusal_says_which_fix_it_calls_for() {
        assert_eq!(RouterRest::refusal("ip/address", 401, "Unauthorized", b"").key(), "router.bad-password");
        let not_allowed =
            RouterRest::refusal("ip/address", 500, "x", br#"{"detail": "std failure: not allowed (9)", "error": 500}"#);
        assert_eq!(
            not_allowed,
            Said::of("router.not-allowed")
                .with("path", "ip/address")
                .with("code", 500u16)
                .with("detail", "std failure: not allowed (9)")
        );
        let refused = RouterRest::refusal("ip/arp", 404, "Not Found", b"<html>");
        assert_eq!(refused, Said::of("router.refused").with("path", "ip/arp").with("code", 404u16).with("detail", "Not Found"));
    }

    #[test]
    fn silence_is_no_answer() {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let rest = RouterRest::new(&format!("127.0.0.1:{port}"), "lan-map", "x", CERTIFICATE)
            .unwrap()
            .waiting(Duration::from_millis(500));
        assert_eq!(rest.get("/ip/address/").unwrap_err().said.key(), "router.no-answer");
    }

    #[test]
    fn a_server_that_is_not_the_router_is_no_answer_and_hears_no_password() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let heard = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut first = [0u8; 512];
            let read = stream.read(&mut first).unwrap();
            drop(stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n[]"));
            first[..read].to_vec()
        });
        let rest = RouterRest::new(&format!("127.0.0.1:{port}"), "lan-map", "secret-word", CERTIFICATE)
            .unwrap()
            .waiting(Duration::from_millis(500));
        assert_eq!(rest.get("ip/address").unwrap_err().said.key(), "router.no-answer");
        let heard = heard.join().unwrap();
        assert!(!String::from_utf8_lossy(&heard).contains("Authorization"), "a plain server heard the password");
    }

    /// A router that hands back a table from a list, and says it gave no answer for any other.
    struct Book {
        tables: Map<String, Value>,
        asked: std::sync::Mutex<Vec<String>>,
    }

    impl Tables for Book {
        fn get(&self, path: &str) -> Result<Value, RouterError> {
            self.asked.lock().unwrap().push(path.to_string());
            self.tables
                .get(path)
                .cloned()
                .ok_or_else(|| RouterError { said: Said::of("router.no-answer").with("path", path).with("why", "a test") })
        }
    }

    fn book(without: &[&str]) -> Book {
        let tables =
            Snapshot::PATHS.iter().filter(|path| !without.contains(path)).map(|path| (path.to_string(), Value::Array(vec![])));
        Book { tables: tables.collect(), asked: std::sync::Mutex::default() }
    }

    #[test]
    fn a_snapshot_asks_every_table_it_needs_in_order() {
        let router = book(&[]);
        let snapshot = router.snapshot("2026-09-20T05:32:28+00:00").unwrap();
        assert_eq!(*router.asked.lock().unwrap(), Snapshot::PATHS.map(str::to_string));
        assert_eq!((snapshot.taken(), snapshot.missing().len()), ("2026-09-20T05:32:28+00:00", 0));
    }

    #[test]
    fn a_table_the_router_may_lack_is_missing_not_empty() {
        let snapshot = book(&["interface/wifi/registration-table"]).snapshot("2026-09-20T05:32:28+00:00").unwrap();
        let why = snapshot.why_missing("interface/wifi/registration-table").unwrap();
        assert_eq!(
            why,
            &Said::of("router.no-answer").with("path", "interface/wifi/registration-table").with("why", "a test").payload()
        );
        assert!(snapshot.rows("interface/wifi/registration-table").is_err());
    }

    #[test]
    fn a_table_the_map_cannot_do_without_ends_the_walk() {
        let refused = book(&["ip/address"]).snapshot("2026-09-20T05:32:28+00:00").unwrap_err();
        assert_eq!(refused.said.key(), "router.no-answer");
    }

    #[test]
    fn the_login_goes_as_basic_auth_of_the_user_and_the_password() {
        // As Python wrote it: "Basic " + base64("lan-map:pässword").
        let rest = RouterRest::new("192.168.88.1", "lan-map", "pässword", CERTIFICATE).unwrap();
        assert_eq!(rest.auth, "Basic bGFuLW1hcDpww6Rzc3dvcmQ=");
    }

    #[test]
    fn a_certificate_that_does_not_read_is_said_at_once() {
        assert!(RouterRest::new("192.168.88.1", "lan-map", "x", b"not a certificate").is_err());
    }
}
