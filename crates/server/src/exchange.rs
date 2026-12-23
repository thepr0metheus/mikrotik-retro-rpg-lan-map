//! One request, from its head to its answer.

use crate::answer::Answer;
use crate::app::App;
use crate::failure::{Failure, Refusal};
use crate::route::Routes;
use files::log::Log;
use rules::access::Verdict;
use rules::{Said, Tongue};
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use std::panic::{self, AssertUnwindSafe};
use wire::{ContentLength, HttpDate, Query, Reply, RequestHead};

/// One request and what it told so far: whether its body was read decides whether the connection can go on.
pub struct Exchange<'a> {
    /// What a request may need.
    pub app: &'a App,
    /// The request's line and fields.
    pub head: RequestHead,
    /// The address of the peer: the proxy's, on the NAS.
    pub peer: String,
    source: &'a mut dyn BufRead,
    body_read: bool,
    closing: bool,
}

impl<'a> Exchange<'a> {
    /// The page asks for these every few seconds; the log would be nothing else.
    const QUIET: [&'static str; 1] = ["/healthz"];
    /// The most a body may weigh: a layout, a card, a list of networks are far below it.
    pub const BODY_MOST: usize = 128 * 1024;

    /// A request whose head was read, and whose body is still in `source`.
    pub fn new(app: &'a App, head: RequestHead, peer: String, source: &'a mut dyn BufRead) -> Self {
        let closing = !head.keeps_alive();
        Self { app, head, peer, source, body_read: false, closing }
    }

    /// The path, as `urlsplit(target).path` reads it.
    pub fn path(&self) -> String {
        self.head.path().to_string()
    }

    /// A question of the query, its first value; "" when it was not asked.
    pub fn asked(&self, name: &str) -> String {
        Query::parse(self.head.query()).first(name).unwrap_or("").to_string()
    }

    /// A field of the request as text; `None` when it was not sent.
    pub fn header(&self, name: &str) -> Option<String> {
        self.head.headers.get(name)
    }

    /// The language of this answer: `?lang=`, then the browser's list, then English.
    pub fn tongue(&self) -> Tongue {
        // absent-ok: a browser that names no language leaves the choice to `?lang=` and then to English.
        self.app.shelf.asked(&self.asked("lang"), &self.header("Accept-Language").unwrap_or_default())
    }

    /// Whether the device behind this request may look at the map: the verdict, or 403 with why not.
    pub fn watch(&self) -> Result<Verdict, Refusal> {
        let show = self.app.stores.audience.networks();
        let verdict = self.app.doorman.may_see(&self.peer, self.header("X-Forwarded-For").as_deref(), &show);
        match verdict.reason() {
            Some(reason) => Err(Refusal::new(403, reason.clone())),
            None => Ok(verdict),
        }
    }

    /// Whether the device behind this request may move things on the map.
    pub fn moving(&self) -> Verdict {
        self.app.doorman.may_move(&self.peer, self.header("X-Forwarded-For").as_deref())
    }

    /// A change is let through when it comes from the map's own page, as JSON, from an address the verdict lets make it; refused in that
    /// order, the last with the verdict itself for the page to draw.
    pub fn allow_write(&self, verdict: &Verdict) -> Result<(), Refusal> {
        if !self.head.headers.same_origin() {
            return Err(Refusal::new(403, Said::of("refuse.not-from-the-map")));
        }
        if self.head.headers.content_type() != "application/json" {
            return Err(Refusal::new(415, Said::of("refuse.want-json")));
        }
        match verdict.reason() {
            Some(reason) => Err(Refusal::new(403, reason.clone()).with("move", verdict.payload(&self.tongue()))),
            None => Ok(()),
        }
    }

    /// The body as JSON. A body with no length, a body too heavy and a body that is not JSON are each refused in their own words.
    pub fn read_json(&mut self) -> Result<Value, Refusal> {
        let length = match self.head.headers.content_length() {
            ContentLength::Bytes(length) => length,
            _ => return Err(Refusal::new(411, Said::of("refuse.want-length"))),
        };
        if length > Self::BODY_MOST {
            self.closing = true;
            return Err(Refusal::new(413, Said::of("refuse.too-big")));
        }
        let mut raw = vec![0u8; length];
        self.source.read_exact(&mut raw).map_err(|_| {
            self.closing = true;
            Refusal::new(400, Said::of("refuse.body-not-json"))
        })?;
        self.body_read = true;
        let text = String::from_utf8(raw).map_err(|_| Refusal::new(400, Said::of("refuse.body-not-json")))?;
        serde_json::from_str(&text).map_err(|_| Refusal::new(400, Said::of("refuse.body-not-json")))
    }

    /// Answers the request, whichever way it goes, and says whether the connection stays.
    pub fn answer(&mut self, out: &mut impl Write) -> io::Result<bool> {
        let method = self.head.method.clone();
        let answer = match method.as_str() {
            "GET" | "PUT" | "POST" => self.dispatch(&method),
            other => self.unsupported(other),
        };
        // A route that had no use for a body left it on the connection, where it would read as the next request (DSM's proxy reuses them).
        self.close_if_body_is_left();
        self.send(&answer, out)?;
        self.note(answer.status);
        Ok(!self.closing)
    }

    /// A method no address has: a page in these words, and the connection goes, for a body may follow.
    fn unsupported(&mut self, method: &str) -> Answer {
        self.closing = true;
        Answer::body(
            501,
            "text/html;charset=utf-8",
            format!(
                "<!DOCTYPE HTML>\n<html lang=\"en\">\n    <head>\n        <meta charset=\"utf-8\">\n        <title>Error response</title>\n    </head>\n    <body>\n        <h1>Error response</h1>\n        <p>Error code: 501</p>\n        <p>Message: Unsupported method ('{method}').</p>\n    </body>\n</html>\n"
            ),
        )
    }

    /// The route's answer, or the answer to its failure. A panic in a route is one more failure: a thread of one connection, not the
    /// service. Every answer of status 500 leaves its words in the log, here and nowhere else: no route need remember to.
    fn dispatch(&mut self, method: &str) -> Answer {
        let path = self.path();
        let ran = panic::catch_unwind(AssertUnwindSafe(|| Routes::run(self, method, &path)));
        match ran {
            Ok(Ok(answer)) => answer,
            Ok(Err(Failure::Refusal(refusal))) => {
                // A body left unread would be parsed as the next request on this keep-alive connection: refuse, then close.
                self.close_if_body_is_left();
                Answer::json(refusal.status, &refusal.body(&self.tongue()))
            }
            Ok(Err(Failure::Internal(words))) => self.internal(method, &path, &words),
            Err(_) => self.internal(method, &path, "a route panicked"),
        }
    }

    /// The log gets the words, the asker gets a sentence in its language.
    fn internal(&mut self, method: &str, path: &str, words: &str) -> Answer {
        Log::error(format!("the request failed: {method} {path}: {words}"));
        self.closing = true;
        Answer::json(500, &json!({"error": self.tongue().say("refuse.inside", &[])}))
    }

    fn close_if_body_is_left(&mut self) {
        let sent = !matches!(self.head.headers.content_length(), ContentLength::Unsaid | ContentLength::Bytes(0));
        if !self.body_read && (sent || self.header("Transfer-Encoding").is_some()) {
            self.closing = true;
        }
    }

    /// Puts the answer on the wire: the one place that says how an answer travels.
    fn send(&self, answer: &Answer, out: &mut impl Write) -> io::Result<()> {
        let date = HttpDate::format(self.app.now() as u64);
        let mut reply = Reply::new(answer.status)
            .field("Server", "lan-map")
            .field("Date", date)
            .field("Content-Type", answer.kind.as_str())
            .field("Content-Length", answer.body.len().to_string())
            .field("Cache-Control", answer.cache)
            .field("X-Content-Type-Options", "nosniff")
            .field("Referrer-Policy", "same-origin");
        if self.closing {
            reply = reply.field("Connection", "close");
        }
        for (name, value) in &answer.fields {
            reply = reply.field(name, value.as_str());
        }
        out.write_all(&reply.head())?;
        out.write_all(&answer.body)?;
        out.flush()
    }

    /// The journal: the device's own address as far as it can be told, the request line, the status.
    fn note(&self, status: u16) {
        if Self::QUIET.contains(&self.path().as_str()) {
            return;
        }
        let who = self.app.address_of(&self.peer, self.header("X-Forwarded-For").as_deref()).unwrap_or_else(|| self.peer.clone());
        Log::info(format!("{who} \"{} {} HTTP/1.{}\" {status}", self.head.method, self.head.target, self.head.minor));
    }
}
