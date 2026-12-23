//! Text measured and cut one way, where Rust's `str` goes another and the difference shows: a length in letters, a wider set of spaces and of line ends. What lies on the disk and
//! what clients are told was measured so, and a limit moved by a letter would refuse what was taken yesterday.

/// Text in this format. Every limit the map states is in letters, not bytes: a length is `Letters::len(text)` here, never `text.len()`.
pub struct Letters;

impl Letters {
    /// Its length in letters, not bytes.
    pub fn len(text: &str) -> usize {
        text.chars().count()
    }

    /// A space of this format: Rust's whitespace and the four separators U+001C to U+001F.
    pub fn is_space(letter: char) -> bool {
        letter.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&letter)
    }

    /// Without the spaces at its ends.
    pub fn strip(text: &str) -> &str {
        text.trim_matches(Self::is_space)
    }

    /// Without the spaces at its end.
    pub fn rstrip(text: &str) -> &str {
        text.trim_end_matches(Self::is_space)
    }

    /// The pieces between runs of spaces.
    pub fn words(text: &str) -> Vec<&str> {
        text.split(Self::is_space).filter(|piece| !piece.is_empty()).collect()
    }

    /// Its lines, at every line end of this format (`ends_line`), not only `\n`. No empty piece after a last line end.
    pub fn splitlines(text: &str) -> Vec<&str> {
        Self::lines_with_ends(text).into_iter().map(|(line, _)| line).collect()
    }

    /// Its lines, each with its end.
    pub fn splitlines_keepends(text: &str) -> Vec<&str> {
        Self::lines_with_ends(text).into_iter().map(|(_, whole)| whole).collect()
    }

    /// Each line without its end, and with it.
    fn lines_with_ends(text: &str) -> Vec<(&str, &str)> {
        let mut lines = Vec::new();
        let mut start = 0;
        let mut letters = text.char_indices().peekable();
        while let Some((at, letter)) = letters.next() {
            if !Self::ends_line(letter) {
                continue;
            }
            let mut after = at + letter.len_utf8();
            if letter == '\r' && letters.peek().is_some_and(|(_, next)| *next == '\n') {
                letters.next();
                after += 1;
            }
            lines.push((text.get(start..at).unwrap_or_default(), text.get(start..after).unwrap_or_default()));
            start = after;
        }
        if start < text.len() {
            let rest = text.get(start..).unwrap_or_default();
            lines.push((rest, rest));
        }
        lines
    }

    /// The letters that end a line in this format.
    fn ends_line(letter: char) -> bool {
        matches!(letter, '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}')
    }

    /// The form two texts are compared in, as far as the map compares: small letters, and the German sharp s, the one Russian and English text
    /// meets, as `ss`.
    pub(crate) fn casefold(text: &str) -> String {
        text.to_lowercase().replace('ß', "ss")
    }

    /// What is read as a number: ASCII digits, at least one. No client of the map sends another script's.
    pub fn is_digits(text: &str) -> bool {
        !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
    }

    /// The first `most` letters.
    pub fn head(text: &str, most: usize) -> &str {
        match text.char_indices().nth(most) {
            Some((at, _)) => text.get(..at).unwrap_or(text),
            None => text,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_is_in_letters() {
        assert_eq!(Letters::len("схема"), 5);
    }

    #[test]
    fn strip_takes_what_python_takes() {
        assert_eq!(Letters::strip(" \t\u{1c}\u{a0}текст\u{2003}\n"), "текст");
        assert_eq!(Letters::rstrip("  a "), "  a");
    }

    #[test]
    fn words_are_what_stands_between_whitespace() {
        assert_eq!(Letters::words("  a\t b\u{a0}c\n"), ["a", "b", "c"]);
        assert!(Letters::words(" ").is_empty());
    }

    #[test]
    fn lines_break_where_python_breaks_them() {
        assert_eq!(Letters::splitlines("a\nb\r\nc\rd\u{2028}e\u{c}f"), ["a", "b", "c", "d", "e", "f"]);
        assert_eq!(Letters::splitlines("a\n"), ["a"]);
        assert_eq!(Letters::splitlines("\n\na"), ["", "", "a"]);
        assert_eq!(Letters::splitlines(""), Vec::<&str>::new());
        assert_eq!(Letters::splitlines_keepends("a\r\nb\n"), ["a\r\n", "b\n"]);
    }

    #[test]
    fn casefold_finds_the_same_name() {
        assert_eq!(Letters::casefold("СЕКЦИЯ"), Letters::casefold("секция"));
        assert_eq!(Letters::casefold("Straße"), "strasse");
    }

    #[test]
    fn digits_and_heads() {
        assert!(Letters::is_digits("0123"));
        assert!(!Letters::is_digits("") && !Letters::is_digits("1a") && !Letters::is_digits("-1"));
        assert_eq!(Letters::head("абв", 2), "аб");
        assert_eq!(Letters::head("абв", 9), "абв");
    }
}
