//! The sockets: one thread to a connection, requests on it one after another.

use crate::app::App;
use crate::exchange::Exchange;
use files::log::Log;
use std::io::{self, BufReader, BufWriter, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use wire::{HeadError, RequestHead};

/// A listening socket and what its requests may need.
pub struct Server {
    listener: TcpListener,
    app: Arc<App>,
}

impl Server {
    /// An idle keep-alive connection closes after this, and so does one that stops halfway. DSM's proxy opens another as it needs.
    const TIMEOUT: Duration = Duration::from_secs(30);

    /// Binds the socket. Port 0 takes any free one: the tests start a server per test.
    pub fn bind(app: Arc<App>, host: &str, port: u16) -> io::Result<Self> {
        Ok(Self { listener: TcpListener::bind((host, port))?, app })
    }

    /// Where it listens.
    pub fn address(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    /// Serves until the process stops. A connection that fails takes only itself away.
    pub fn run(&self) {
        for connection in self.listener.incoming() {
            match connection {
                Err(err) => Log::warning(format!("a connection was not taken: {err}")),
                Ok(stream) => {
                    let app = Arc::clone(&self.app);
                    let started = thread::Builder::new().name("connection".to_string()).spawn(move || Self::serve(&app, stream));
                    if let Err(err) = started {
                        Log::error(format!("no thread for a connection: {err}"));
                    }
                }
            }
        }
    }

    fn serve(app: &App, stream: TcpStream) {
        if let Err(err) = Self::requests(app, stream) {
            // An idle connection closing after its time, or a client gone, is routine.
            if !matches!(
                err.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
            ) {
                Log::warning(format!("a connection failed: {err}"));
            }
        }
    }

    fn requests(app: &App, stream: TcpStream) -> io::Result<()> {
        stream.set_read_timeout(Some(Self::TIMEOUT))?;
        stream.set_write_timeout(Some(Self::TIMEOUT))?;
        // absent-ok: a peer whose address the system no longer knows has gone; its request, if any, reads as from nobody known.
        let peer = stream.peer_addr().map(|address| address.ip().to_string()).unwrap_or_default();
        let mut source = BufReader::new(stream.try_clone()?);
        let mut out = BufWriter::new(stream);
        loop {
            let head = match RequestHead::read(&mut source) {
                Ok(head) => head,
                Err(HeadError::Closed) => return Ok(()),
                Err(HeadError::Io(err)) => return Err(err),
                Err(HeadError::Malformed(words)) => return Self::bad_request(&mut out, &words),
            };
            if head.expects_continue() {
                out.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
                out.flush()?;
            }
            if !Exchange::new(app, head, peer.clone(), &mut source).answer(&mut out)? {
                return Ok(());
            }
        }
    }

    /// Bytes that are no request: said in few words, and the connection goes.
    fn bad_request(out: &mut impl Write, words: &str) -> io::Result<()> {
        let body = format!("Bad request: {words}\n");
        write!(
            out,
            "HTTP/1.1 400 Bad Request\r\nServer: lan-map\r\nConnection: close\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )?;
        out.flush()
    }
}
