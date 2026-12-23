//! An HTTP/1.1 answer read off a stream: the router's over TLS, Docker's over its socket. The body is read as long as the answer says it
//! is — by its length, or chunk by chunk — and to the end of the stream only when it says neither.

use std::io::{self, Read};

/// A whole answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// Its status: 200, 401…
    pub status: u16,
    /// The words after the status, as the server wrote them.
    pub reason: String,
    /// Its body, the chunks put together.
    pub body: Vec<u8>,
}

/// How the body's end is known.
enum Framing {
    Length(usize),
    Chunked,
    ToTheEnd,
}

impl Answer {
    /// The most bytes an answer may take: the router's biggest table is far below it.
    pub const LIMIT: usize = 64 * 1024 * 1024;

    /// Reads one answer from `stream`.
    pub fn read(stream: &mut impl Read) -> io::Result<Self> {
        let mut bytes: Vec<u8> = Vec::with_capacity(64 * 1024);
        let mut chunk = [0u8; 16 * 1024];
        loop {
            if let Some(answer) = Self::complete(&bytes, false)? {
                return Ok(answer);
            }
            let read = match stream.read(&mut chunk) {
                Ok(read) => read,
                // A TLS peer that closes without a word of goodbye has still said all it had to.
                Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => 0,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            };
            if read == 0 {
                return Self::complete(&bytes, true)?.ok_or_else(|| Self::broken("the answer ended too early"));
            }
            bytes.extend_from_slice(chunk.get(..read).unwrap_or_default());
            if bytes.len() > Self::LIMIT {
                return Err(Self::broken("the answer is too long"));
            }
        }
    }

    /// The answer in `bytes` when they hold all of it; `None` while more is to come.
    fn complete(bytes: &[u8], ended: bool) -> io::Result<Option<Self>> {
        let mut fields = [httparse::EMPTY_HEADER; 64];
        let mut head = httparse::Response::new(&mut fields);
        let start = match head.parse(bytes).map_err(|error| Self::broken(&error.to_string()))? {
            httparse::Status::Partial => return Ok(None),
            httparse::Status::Complete(start) => start,
        };
        let status = head.code.ok_or_else(|| Self::broken("no status"))?;
        let reason = head.reason.unwrap_or("").to_string();
        let framing = Self::framing(head.headers)?;
        let rest = bytes.get(start..).unwrap_or_default();
        let body = match framing {
            Framing::Length(length) => rest.get(..length).map(<[u8]>::to_vec),
            Framing::Chunked => Self::unchunked(rest)?,
            Framing::ToTheEnd => ended.then(|| rest.to_vec()),
        };
        Ok(body.map(|body| Self { status, reason, body }))
    }

    fn framing(fields: &[httparse::Header<'_>]) -> io::Result<Framing> {
        let field = |name: &str| {
            fields
                .iter()
                .find(|field| field.name.eq_ignore_ascii_case(name))
                .map(|field| String::from_utf8_lossy(field.value).trim().to_lowercase())
        };
        if field("Transfer-Encoding").is_some_and(|coding| coding.ends_with("chunked")) {
            return Ok(Framing::Chunked);
        }
        match field("Content-Length") {
            Some(length) => length.parse::<usize>().map(Framing::Length).map_err(|_| Self::broken("a length that is no number")),
            None => Ok(Framing::ToTheEnd),
        }
    }

    /// A chunked body put together; `None` while its last chunk has not come.
    fn unchunked(mut rest: &[u8]) -> io::Result<Option<Vec<u8>>> {
        let mut body = Vec::new();
        loop {
            let Some(line_end) = rest.windows(2).position(|pair| pair == b"\r\n") else {
                return Ok(None);
            };
            let line = String::from_utf8_lossy(rest.get(..line_end).unwrap_or_default()).into_owned();
            let size = line.split(';').next().unwrap_or_default().trim();
            let size = usize::from_str_radix(size, 16).map_err(|_| Self::broken("a chunk's size that is no number"))?;
            let data = line_end + 2;
            if size == 0 {
                return Ok(Some(body));
            }
            let Some(piece) = rest.get(data..data + size) else {
                return Ok(None);
            };
            body.extend_from_slice(piece);
            let Some(next) = rest.get(data + size + 2..) else {
                return Ok(None);
            };
            rest = next;
        }
    }

    fn broken(words: &str) -> io::Error {
        io::Error::new(io::ErrorKind::InvalidData, words.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn read(text: &[u8]) -> io::Result<Answer> {
        Answer::read(&mut Cursor::new(text.to_vec()))
    }

    #[test]
    fn a_body_is_read_by_its_length_and_no_further() {
        let answer = read(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n[]and more").unwrap();
        assert_eq!((answer.status, answer.reason.as_str(), answer.body.as_slice()), (200, "OK", b"[]".as_slice()));
    }

    #[test]
    fn a_chunked_body_is_put_together() {
        let answer = read(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\n[1,\r\n2;x=y\r\n2]\r\n0\r\n\r\n").unwrap();
        assert_eq!(answer.body, b"[1,2]");
    }

    #[test]
    fn a_body_with_no_length_goes_to_the_end() {
        assert_eq!(read(b"HTTP/1.0 401 Unauthorized\r\n\r\n{\"detail\": \"x\"}").unwrap().body, b"{\"detail\": \"x\"}");
    }

    #[test]
    fn a_cut_answer_is_an_error_not_a_short_body() {
        assert!(read(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n[]").is_err());
        assert!(read(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\n[1,").is_err());
        assert!(read(b"not http\r\n\r\n").is_err());
    }
}
