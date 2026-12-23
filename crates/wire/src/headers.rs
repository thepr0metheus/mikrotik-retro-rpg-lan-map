//! A message's header fields, as they came: in their order, under their own spelling.

use rules::Letters;

/// One header field. The value stays bytes, because a value is relayed as it came.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// The name, spelled as the sender spelled it.
    pub name: String,
    /// The value, without the spaces around it.
    pub value: Vec<u8>,
}

/// What a request's `Content-Length` says, read one way for whoever asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentLength {
    /// Not sent, or sent empty.
    Unsaid,
    /// This many bytes follow, in digits alone. More than a number here can hold is `usize::MAX`, which is past any limit.
    Bytes(usize),
    /// Anything else, as it was sent.
    Other(String),
}

/// The fields of a message. A name given twice stays twice: `get` reads the first, and `all` reads every one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Headers {
    fields: Vec<Field>,
}

impl Headers {
    /// No fields yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a field after the others.
    pub fn push(&mut self, name: impl Into<String>, value: impl Into<Vec<u8>>) {
        self.fields.push(Field { name: name.into(), value: value.into() });
    }

    /// The first value of `name` as text, or `None` when the message does not carry it. An empty
    /// value is `Some("")`: said empty and not said are two answers.
    pub fn get(&self, name: &str) -> Option<String> {
        self.fields.iter().find(|field| field.name.eq_ignore_ascii_case(name)).map(|field| Self::text(&field.value))
    }

    /// The first value of `name` as text, "" when the message does not carry it: for where said empty and not said
    /// mean the same. `get` is for where they do not.
    pub fn text_of(&self, name: &str) -> String {
        // absent-ok: this method is the place that says a field not sent reads as an empty one.
        self.get(name).unwrap_or_default()
    }

    /// Every value of `name` as text, in their order.
    pub fn all(&self, name: &str) -> Vec<String> {
        self.fields.iter().filter(|field| field.name.eq_ignore_ascii_case(name)).map(|field| Self::text(&field.value)).collect()
    }

    /// Whether the message carries `name`.
    pub fn has(&self, name: &str) -> bool {
        self.fields.iter().any(|field| field.name.eq_ignore_ascii_case(name))
    }

    /// The type of the content without its parameters, in small letters: `text/plain`
    /// when the field is missing or says no `main/sub`.
    pub fn content_type(&self) -> String {
        const PLAIN: &str = "text/plain";
        let Some(value) = self.get("Content-Type") else {
            return PLAIN.to_string();
        };
        let kind = value.split(';').next().unwrap_or(PLAIN).trim().to_lowercase();
        if kind.matches('/').count() == 1 { kind } else { PLAIN.to_string() }
    }

    /// Whether the request comes from a page of the very site it asks: `Origin` names the scheme http or https and the host the request
    /// is addressed to, `Host`, in any case of letters. No `Origin`, or no `Host`, is no.
    pub fn same_origin(&self) -> bool {
        let (Some(origin), Some(host)) = (self.get("Origin"), self.get("Host")) else {
            return false;
        };
        if origin.is_empty() || host.is_empty() {
            return false;
        }
        // As `urlsplit` reads a URL: the scheme up to the first colon, the place after `//` up to the path, the query or the fragment.
        let Some((scheme, rest)) = origin.split_once(':') else {
            return false;
        };
        let scheme = scheme.to_ascii_lowercase();
        let place = rest.strip_prefix("//").map_or("", |rest| rest.split(['/', '?', '#']).next().unwrap_or_default());
        (scheme == "http" || scheme == "https") && place.to_lowercase() == host.to_lowercase()
    }

    /// What `Content-Length` says.
    pub fn content_length(&self) -> ContentLength {
        let said = self.text_of("Content-Length");
        if said.is_empty() {
            ContentLength::Unsaid
        } else if Letters::is_digits(&said) {
            ContentLength::Bytes(said.parse().unwrap_or(usize::MAX))
        } else {
            ContentLength::Other(said)
        }
    }

    /// The names of the fields, in their order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.fields.iter().map(|field| field.name.as_str())
    }

    /// The fields in their order.
    pub fn iter(&self) -> std::slice::Iter<'_, Field> {
        self.fields.iter()
    }

    /// A value's bytes as latin-1 text. HTTP says nothing of a value's encoding, and this is how
    /// clients read it, so one key reads the same on both sides.
    fn text(value: &[u8]) -> String {
        value.iter().map(|byte| char::from(*byte)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields() -> Headers {
        let mut headers = Headers::new();
        headers.push("X-One", "1");
        headers.push("x-one", "2");
        headers.push("X-Empty", "");
        headers.push("X-Bytes", vec![0xE9]);
        headers
    }

    #[test]
    fn a_name_is_found_without_case_and_a_name_given_twice_stays_twice() {
        let headers = fields();
        assert_eq!(headers.get("X-ONE").as_deref(), Some("1"));
        assert_eq!(headers.all("x-One"), vec!["1", "2"]);
        assert!(headers.has("x-empty"));
        assert!(!headers.has("X-None"));
    }

    #[test]
    fn said_empty_and_not_said_are_two_answers_where_it_matters() {
        let headers = fields();
        assert_eq!(headers.get("X-Empty").as_deref(), Some(""));
        assert_eq!(headers.get("X-None"), None);
        assert_eq!(headers.text_of("X-Empty"), "");
        assert_eq!(headers.text_of("X-None"), "");
        assert_eq!(headers.text_of("X-One"), "1");
    }

    #[test]
    fn the_type_of_the_content_is_read_without_its_parameters() {
        let of = |value: &str| {
            let mut headers = Headers::new();
            headers.push("Content-Type", value);
            headers.content_type()
        };
        assert_eq!(of("Application/JSON; charset=utf-8"), "application/json");
        assert_eq!(of("nonsense"), "text/plain");
        assert_eq!(Headers::new().content_type(), "text/plain");
    }

    #[test]
    fn a_length_is_read_one_way() {
        let of = |value: &str| {
            let mut headers = Headers::new();
            headers.push("content-length", value);
            headers.content_length()
        };
        assert_eq!(Headers::new().content_length(), ContentLength::Unsaid);
        assert_eq!(of(""), ContentLength::Unsaid);
        assert_eq!(of("0"), ContentLength::Bytes(0));
        assert_eq!(of("12"), ContentLength::Bytes(12));
        assert_eq!(of("99999999999999999999999"), ContentLength::Bytes(usize::MAX));
        for other in ["+5", "-1", "1_000", "1.5", "abc"] {
            assert_eq!(of(other), ContentLength::Other(other.to_string()), "{other}");
        }
    }

    #[test]
    fn a_value_reads_as_latin_1() {
        assert_eq!(fields().text_of("X-Bytes"), "é");
    }

    #[test]
    fn a_page_of_the_same_site_is_told_by_its_origin() {
        let with = |origin: &str, host: &str| {
            let mut headers = Headers::new();
            if !origin.is_empty() {
                headers.push("Origin", origin);
            }
            if !host.is_empty() {
                headers.push("Host", host);
            }
            headers.same_origin()
        };
        assert!(with("http://127.0.0.1:8080", "127.0.0.1:8080"));
        assert!(with("HTTPS://Map.Example.Org", "map.example.org"));
        assert!(with("https://map.example.org/", "map.example.org"));
        assert!(!with("http://foreign.example", "127.0.0.1:8080"));
        assert!(!with("ftp://127.0.0.1:8080", "127.0.0.1:8080"));
        assert!(!with("null", "127.0.0.1:8080"));
        assert!(!with("", "127.0.0.1:8080"));
        assert!(!with("http://127.0.0.1:8080", ""));
    }
}
