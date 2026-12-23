//! What a route answers.

use crate::failure::Failure;
use rules::JsonForm;
use serde_json::Value;

/// What a route does with a request: its answer, or the failure `Exchange::dispatch` answers for it.
pub type Handled = Result<Answer, Failure>;

/// An answer, whole, before it goes to the wire: a route makes it, and `Exchange::send` says how it travels. A decision, not a side
/// effect: nothing has been written while a route still may fail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// The status.
    pub status: u16,
    /// What the body is: `application/json; charset=utf-8`…
    pub kind: String,
    /// The body.
    pub body: Vec<u8>,
    /// `Cache-Control`.
    pub cache: &'static str,
    /// The other fields, in the order they go.
    pub fields: Vec<(String, String)>,
}

impl Answer {
    /// Kept by nothing: the default of an answer made per request.
    pub const NO_STORE: &'static str = "no-store";
    /// Kept, and asked about again each time: the page's files.
    pub const NO_CACHE: &'static str = "no-cache";
    /// Plain text with its encoding.
    pub const PLAIN: &'static str = "text/plain; charset=utf-8";
    /// Markdown with its encoding.
    pub const MARKDOWN: &'static str = "text/markdown; charset=utf-8";
    /// JSON with its encoding.
    pub const JSON: &'static str = "application/json; charset=utf-8";

    /// An answer of this kind with these bytes.
    pub fn body(status: u16, kind: impl Into<String>, body: impl Into<Vec<u8>>) -> Self {
        Self { status, kind: kind.into(), body: body.into(), cache: Self::NO_STORE, fields: Vec::new() }
    }

    /// JSON as the map always wrote its answers: `, ` and `: ` between, letters as they are.
    pub fn json(status: u16, payload: &Value) -> Self {
        Self::body(status, Self::JSON, JsonForm::TEXT.write(payload).into_bytes())
    }

    /// Markdown, for whoever reads rather than looks.
    pub fn markdown(text: &str) -> Self {
        Self::body(200, Self::MARKDOWN, text.as_bytes())
    }

    /// One field more.
    #[must_use]
    pub fn field(mut self, name: &str, value: impl Into<String>) -> Self {
        self.fields.push((name.to_string(), value.into()));
        self
    }

    /// How it may be kept.
    #[must_use]
    pub fn cached(mut self, cache: &'static str) -> Self {
        self.cache = cache;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn json_is_written_as_the_python_wrote_it() {
        let answer = Answer::json(200, &json!({"я": [1, null], "b": "c"}));
        assert_eq!(answer.body, "{\"я\": [1, null], \"b\": \"c\"}".as_bytes());
        assert_eq!((answer.kind.as_str(), answer.cache), ("application/json; charset=utf-8", "no-store"));
    }
}
