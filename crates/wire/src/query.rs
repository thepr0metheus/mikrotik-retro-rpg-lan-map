//! A URL's query.

use rules::Percent;

/// The pairs of a query string, in their order. A `+` is a space, `%XX` the byte it says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    pairs: Vec<(String, String)>,
}

impl Query {
    /// The pairs of this text, with every name asked: `values` leaves out the empty ones. A piece with no `=` is a name with an empty value.
    pub fn parse(text: &str) -> Self {
        let pairs = text
            .split('&')
            .filter(|piece| !piece.is_empty())
            .map(|piece| {
                let (name, value) = piece.split_once('=').unwrap_or((piece, ""));
                (Self::word(name), Self::word(value))
            })
            .collect();
        Self { pairs }
    }

    fn word(raw: &str) -> String {
        Percent::decode(&raw.replace('+', " "))
    }

    /// The names asked, each once, sorted.
    pub fn names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.pairs.iter().map(|(name, _)| name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    /// The values of `name` that are not empty, in their order.
    pub fn values(&self, name: &str) -> Vec<&str> {
        self.pairs.iter().filter(|(key, value)| key == name && !value.is_empty()).map(|(_, value)| value.as_str()).collect()
    }

    /// The first value of `name` that is not empty.
    pub fn first(&self, name: &str) -> Option<&str> {
        self.values(name).first().copied()
    }

    /// Whether `name` was asked, even with nothing.
    pub fn has(&self, name: &str) -> bool {
        self.pairs.iter().any(|(key, _)| key == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_is_read_as_python_reads_it() {
        let query = Query::parse("name=a+b%20c.md&x=1&x=2&empty=&bare&&=z");
        assert_eq!(query.values("name"), ["a b c.md"]);
        assert_eq!(query.values("x"), ["1", "2"]);
        assert_eq!(query.first("x"), Some("1"));
        assert!(query.has("empty") && query.has("bare"));
        assert_eq!(query.values("empty"), Vec::<&str>::new());
        assert_eq!(query.first("none"), None);
        assert_eq!(query.names(), ["", "bare", "empty", "name", "x"]);
    }

    #[test]
    fn no_query_has_no_names() {
        assert!(Query::parse("").names().is_empty());
    }
}
