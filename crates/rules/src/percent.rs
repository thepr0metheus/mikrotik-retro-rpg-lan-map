//! A value as a URL carries it.

/// Percent-coding, one for every crate: `wire` reads a URL's path and query with it, `guide` writes an address, and `rules` reads a name a browser sent and the kar a header names.
pub struct Percent;

impl Percent {
    /// A path as an address writes it: everything but letters, digits, `_.-~` and the slash escaped.
    pub fn encode(path: &str) -> String {
        let mut out = String::with_capacity(path.len());
        for byte in path.bytes() {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-' | b'~' | b'/') {
                out.push(char::from(byte));
            } else {
                out.push_str(&format!("%{byte:02X}"));
            }
        }
        out
    }

    /// `%XX` as the byte it says, a `%` that says none as itself, a `+` as a plus. Bytes that are no UTF-8 become the replacement mark: a name with one in it is nobody's, and whoever reads it says
    /// so.
    pub fn decode(value: &str) -> String {
        String::from_utf8_lossy(&Self::bytes(value)).into_owned()
    }

    /// The same, for a value read to the letter: `None` when the bytes it says are no UTF-8, never a replacement mark in a name that would then be nobody's.
    pub fn decode_exact(value: &str) -> Option<String> {
        String::from_utf8(Self::bytes(value)).ok()
    }

    /// `value`'s bytes with its `%XX` read.
    fn bytes(value: &str) -> Vec<u8> {
        let bytes = value.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut at = 0;
        while let Some(byte) = bytes.get(at).copied() {
            let escaped = (byte == b'%').then(|| Self::hex_pair(bytes.get(at + 1..at + 3))).flatten();
            match escaped {
                Some(decoded) => {
                    out.push(decoded);
                    at += 3;
                }
                None => {
                    out.push(byte);
                    at += 1;
                }
            }
        }
        out
    }

    fn hex_pair(pair: Option<&[u8]>) -> Option<u8> {
        let text = std::str::from_utf8(pair?).ok()?;
        // `from_str_radix` takes a sign, and `%+1` is no escape.
        if !text.bytes().all(|digit| digit.is_ascii_hexdigit()) {
            return None;
        }
        u8::from_str_radix(text, 16).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_goes_there_and_back_and_its_slashes_stay() {
        let path = "схема/один и два.md";
        assert_eq!(Percent::decode(&Percent::encode(path)), path);
        assert_eq!(Percent::encode("a b/c~_.-"), "a%20b/c~_.-");
        assert_eq!(Percent::encode(""), "");
        assert_eq!(Percent::decode(""), "");
    }

    #[test]
    fn a_percent_that_says_nothing_stays_and_a_plus_is_a_plus() {
        assert_eq!(Percent::decode("100%+%zz%2"), "100%+%zz%2");
        assert_eq!(Percent::decode("%+1"), "%+1");
    }

    #[test]
    fn bytes_that_are_no_utf_8_become_the_replacement_mark() {
        assert_eq!(Percent::decode("a%FFb"), "a\u{fffd}b");
    }

    #[test]
    fn read_to_the_letter_bytes_that_are_no_utf_8_are_no_text() {
        assert_eq!(Percent::decode_exact("%D0%A1%D0%B5%D1%82%D0%B8 100%").as_deref(), Some("Сети 100%"));
        assert_eq!(Percent::decode_exact("a%FFb"), None);
    }
}
