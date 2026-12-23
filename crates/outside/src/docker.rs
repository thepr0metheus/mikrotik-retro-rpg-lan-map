//! Docker's API over its unix socket: GET and JSON, nothing else is ever asked. The container watcher asks it, in a service of its own with
//! no network; the map's web side never touches Docker.

use crate::answer::Answer;
use serde_json::Value;
use std::fmt;
use std::io::{self, Write as _};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// Docker did not answer, or answered with an error. The words say which, as the Python watcher said them: what was asked, then why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockerError {
    /// `/info: [Errno 2] No such file or directory`, `/containers/json?all=1: 500 {"message": …}`.
    pub words: String,
}

impl DockerError {
    /// A failure of the socket, said as Python's `OSError` said itself: `[Errno 13] Permission denied`, `timed out`.
    fn of(asked: &str, error: &io::Error) -> Self {
        let said = match (error.kind(), error.raw_os_error()) {
            (io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock, _) => "timed out".to_string(),
            (_, Some(code)) => {
                let text = error.to_string();
                format!("[Errno {code}] {}", text.strip_suffix(&format!(" (os error {code})")).unwrap_or(&text))
            }
            _ => error.to_string(),
        };
        Self { words: format!("{asked}: {said}") }
    }
}

impl fmt::Display for DockerError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.words)
    }
}

impl std::error::Error for DockerError {}

/// What answers the watcher's questions: Docker over its socket, or a test's stand-in.
pub trait Docker {
    /// The JSON at `path`: `/info`, `/containers/json?all=1`.
    fn get(&self, path: &str) -> Result<Value, DockerError>;
}

/// Docker's API over its unix socket.
#[derive(Debug, Clone)]
pub struct DockerApi {
    socket: PathBuf,
    timeout: Duration,
}

impl DockerApi {
    /// Where Docker listens, and where the watcher's compose file mounts it.
    pub const SOCKET: &'static str = "/var/run/docker.sock";
    /// How long a question may take, its connection and each read alike, as Python waited.
    pub const TIMEOUT: Duration = Duration::from_secs(20);

    /// Docker at `socket`.
    pub fn new(socket: PathBuf) -> Self {
        Self { socket, timeout: Self::TIMEOUT }
    }

    /// The same, waiting at most `timeout`: the tests do not wait twenty seconds for a silence.
    #[must_use]
    pub fn waiting(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Whether the socket takes a connection within `timeout`: nothing is asked and nothing is sent. The watcher's health, for Docker's own
    /// check: Docker's socket answering is the one thing a round needs.
    pub fn reach(&self, timeout: Duration) -> Result<(), DockerError> {
        Self::connect(&self.socket, timeout)
            .map(drop)
            .map_err(|error| DockerError::of(&self.socket.display().to_string(), &error))
    }

    /// A connection within `timeout`. A unix socket's connect waits as long as it likes, so a hand of its own connects, and is left behind
    /// when it does not come back in time: when Docker wakes, it takes the connection and drops it.
    fn connect(socket: &Path, timeout: Duration) -> io::Result<UnixStream> {
        let (tell, heard) = mpsc::channel();
        let socket = socket.to_path_buf();
        thread::spawn(move || {
            // Nobody listening any more is a connection nobody wants: it closes as the hand ends.
            tell.send(UnixStream::connect(socket)).ok();
        });
        heard.recv_timeout(timeout).unwrap_or_else(|_| Err(io::Error::new(io::ErrorKind::TimedOut, "timed out")))
    }

    fn ask(&self, path: &str) -> io::Result<Answer> {
        let mut stream = Self::connect(&self.socket, self.timeout)?;
        stream.set_read_timeout(Some(self.timeout))?;
        stream.set_write_timeout(Some(self.timeout))?;
        let request = format!("GET {path} HTTP/1.1\r\nHost: docker\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes())?;
        stream.flush()?;
        Answer::read(&mut stream)
    }
}

impl Docker for DockerApi {
    fn get(&self, path: &str) -> Result<Value, DockerError> {
        let answer = self.ask(path).map_err(|error| DockerError::of(path, &error))?;
        if answer.status != 200 {
            let head = answer.body.get(..200).unwrap_or(&answer.body);
            return Err(DockerError { words: format!("{path}: {} {}", answer.status, String::from_utf8_lossy(head)) });
        }
        serde_json::from_slice(&answer.body).map_err(|error| DockerError { words: format!("{path}: no JSON: {error}") })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Read as _;
    use std::os::unix::net::UnixListener;

    /// A folder of the test's own, for a socket.
    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("lan-map-docker-{name}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&folder));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// Docker for one question: it hears the request and answers `answer`, or nothing at all.
    fn docker(socket: &Path, answer: Option<&'static str>) -> thread::JoinHandle<String> {
        let listener = UnixListener::bind(socket).unwrap();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut heard = Vec::new();
            let mut chunk = [0u8; 1024];
            while !heard.ends_with(b"\r\n\r\n") {
                let read = stream.read(&mut chunk).unwrap();
                heard.extend_from_slice(&chunk[..read]);
            }
            match answer {
                Some(answer) => stream.write_all(answer.as_bytes()).unwrap(),
                None => thread::sleep(Duration::from_millis(600)),
            }
            String::from_utf8(heard).unwrap()
        })
    }

    #[test]
    fn a_question_is_one_get_and_the_answer_is_json() {
        let folder = folder("get");
        let socket = folder.join("docker.sock");
        let heard = docker(
            &socket,
            Some("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 17\r\n\r\n{\"Name\": \"NAS01\"}"),
        );
        assert_eq!(DockerApi::new(socket).get("/info").unwrap(), json!({"Name": "NAS01"}));
        assert!(heard.join().unwrap().starts_with("GET /info HTTP/1.1\r\nHost: docker\r\n"));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn an_error_of_docker_is_said_with_its_status_and_body() {
        let folder = folder("status");
        let socket = folder.join("docker.sock");
        let heard =
            docker(&socket, Some("HTTP/1.1 404 Not Found\r\nContent-Length: 29\r\n\r\n{\"message\": \"no such thing\"}\n"));
        let refused = DockerApi::new(socket).get("/containers/abc/json").unwrap_err();
        assert_eq!(refused.to_string(), "/containers/abc/json: 404 {\"message\": \"no such thing\"}\n");
        heard.join().unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn no_socket_is_said_as_python_said_it_and_a_silence_is_waited_for_no_longer_than_asked() {
        let folder = folder("none");
        let socket = folder.join("docker.sock");
        assert_eq!(
            DockerApi::new(socket.clone()).get("/info").unwrap_err().to_string(),
            "/info: [Errno 2] No such file or directory"
        );
        assert!(
            DockerApi::new(socket.clone())
                .reach(Duration::from_secs(3))
                .unwrap_err()
                .to_string()
                .ends_with(": [Errno 2] No such file or directory")
        );
        let heard = docker(&socket, None);
        let silent = DockerApi::new(socket.clone()).waiting(Duration::from_millis(200)).get("/info").unwrap_err();
        assert_eq!(silent.to_string(), "/info: timed out");
        heard.join().unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_socket_that_takes_the_connection_is_reached_and_nothing_is_asked() {
        let folder = folder("reach");
        let socket = folder.join("docker.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        assert_eq!(DockerApi::new(socket.clone()).reach(Duration::from_secs(3)), Ok(()));
        let (mut stream, _) = listener.accept().unwrap();
        let mut heard = Vec::new();
        stream.read_to_end(&mut heard).unwrap();
        assert!(heard.is_empty(), "nothing is sent");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
