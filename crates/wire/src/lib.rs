//! HTTP/1.1 messages on a stream: a request's head off the wire, a reply's head, a URL's parts.
//!
//! It knows nothing of the map: no route, no snapshot, no file. From `rules` it takes two helpers there is one of in the workspace: `Percent`, and what digits are. Reading is
//! generic over `BufRead`, which is how the tests drive it without a socket; the socket itself is the server's.

pub mod cookies;
pub mod headers;
pub mod query;
pub mod reply;
pub mod request;

pub use cookies::Cookies;
pub use headers::{ContentLength, Headers};
pub use query::Query;
pub use reply::{HttpDate, Reply};
pub use request::{HeadError, RequestHead};
