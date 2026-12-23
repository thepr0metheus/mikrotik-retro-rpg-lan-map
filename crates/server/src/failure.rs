//! Why a request gets no answer of its route: a refusal, said once in the asker's language, or a failure nobody expected.

use rules::{Said, Tongue};
use serde_json::{Map, Value};

/// A refusal: raised anywhere, sent exactly once. The reason travels as a phrase, not as words: which language it is said in is decided
/// by the request, and the request is only read at the very edge.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    /// The status.
    pub status: u16,
    /// Why.
    pub said: Said,
    /// Fields of the body beside `error`, in their order: the verdict that turned a mover away, as the page draws it.
    pub extra: Vec<(String, Value)>,
}

impl Refusal {
    /// A refusal of this status for this reason.
    pub fn new(status: u16, said: Said) -> Self {
        Self { status, said, extra: Vec::new() }
    }

    /// The same refusal with one field more in its body.
    #[must_use]
    pub fn with(mut self, name: &str, value: Value) -> Self {
        self.extra.push((name.to_string(), value));
        self
    }

    /// The body: `{"error": words, ...extra}`.
    pub fn body(&self, tongue: &Tongue) -> Value {
        let mut body = Map::new();
        body.insert("error".into(), Value::String(tongue.tell(&self.said)));
        body.extend(self.extra.clone());
        Value::Object(body)
    }
}

/// A route's failure.
#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    /// A refusal for the asker.
    Refusal(Refusal),
    /// What nothing expected: the words go to the log, the asker hears that it went wrong inside.
    Internal(String),
}

impl From<Refusal> for Failure {
    fn from(refusal: Refusal) -> Self {
        Self::Refusal(refusal)
    }
}

impl From<files::StoreError> for Failure {
    fn from(error: files::StoreError) -> Self {
        Self::Internal(error.to_string())
    }
}

impl From<rules::BadSnapshot> for Failure {
    fn from(error: rules::BadSnapshot) -> Self {
        Self::Internal(error.to_string())
    }
}

impl From<std::io::Error> for Failure {
    fn from(error: std::io::Error) -> Self {
        Self::Internal(error.to_string())
    }
}
