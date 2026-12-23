//! A whole number written in text, read the way Python's `int(text)` reads it: the map reads the number of a door so, in a rule's
//! condition and in a walk alike, and a door must read the same in both.

use crate::pattern::Pattern;
use regex::Regex;
use std::sync::LazyLock;

/// A digit of any script: `int()` reads `٤٤٥` as 445 and `𝟐𝟏` as 21.
static DECIMAL: LazyLock<Regex> = LazyLock::new(|| Pattern::of(r"^\p{Nd}$"));

/// Python's `int(text)`: spaces around the number, then a sign, then digits of any one script or several, a single `_` allowed between two
/// of them.
pub(crate) struct Integer;

impl Integer {
    /// Python's limit on the digits `int()` reads (`sys.get_int_max_str_digits()`): past it a text is no number at all.
    const MOST_DIGITS: usize = 4300;

    /// The number in `text`, or `None` where `int(text)` raises. A number past `i64` stops at the end it passed: whoever reads one here
    /// wants a door's number or a count, and sees it out of range all the same.
    pub(crate) fn read(text: &str) -> Option<i64> {
        // `int()` skips the spaces Unicode calls spaces, which are Rust's: not the four separators `str.strip()` takes as well.
        let text = text.trim();
        let (negative, digits) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text.strip_prefix('+').unwrap_or(text)),
        };
        let mut number: i64 = 0;
        let mut count = 0;
        let mut after_digit = false;
        for letter in digits.chars() {
            if letter == '_' && after_digit {
                after_digit = false;
                continue;
            }
            let digit = i64::from(Self::digit(letter)?);
            number = number.saturating_mul(10);
            number = if negative { number.saturating_sub(digit) } else { number.saturating_add(digit) };
            count += 1;
            after_digit = true;
        }
        (after_digit && count <= Self::MOST_DIGITS).then_some(number)
    }

    /// The value of a digit of any script. Unicode keeps each script's ten in a row, zero first, and a run of digits that starts after a
    /// letter that is none starts with a zero: so the value is how far the digit stands from that start, counted in tens.
    fn digit(letter: char) -> Option<u32> {
        if letter.is_ascii() {
            return letter.to_digit(10);
        }
        if !Self::decimal(letter) {
            return None;
        }
        let mut zero = u32::from(letter);
        while let Some(before) = zero.checked_sub(1).and_then(char::from_u32).filter(|before| Self::decimal(*before)) {
            zero = u32::from(before);
        }
        Some((u32::from(letter) - zero) % 10)
    }

    fn decimal(letter: char) -> bool {
        DECIMAL.is_match(letter.encode_utf8(&mut [0; 4]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_reads_as_python_reads_it() {
        // Each value as python3.14 gives `int(text)`.
        for (text, number) in [
            ("445", 445),
            (" 22 ", 22),
            ("+445", 445),
            ("4_45", 445),
            ("1_000_0", 10000),
            ("-0", 0),
            ("-22", -22),
            ("007", 7),
            ("\u{664}\u{664}\u{665}", 445),
            ("\u{1d7d0}\u{1d7cf}", 21),
            ("\u{85}22\u{202f}", 22),
            ("\u{a0}22\u{2003}", 22),
        ] {
            assert_eq!(Integer::read(text), Some(number), "{text:?}");
        }
    }

    #[test]
    fn what_python_does_not_read_is_no_number() {
        for text in
            ["", " ", "+", "-", "2__2", "_22", "22_", "+-1", "- 1", "2 2", "\u{1c}22", "22\u{1f}", "много", "0x10", "1e3", "2.0"]
        {
            assert_eq!(Integer::read(text), None, "{text:?}");
        }
        assert_eq!(Integer::read(&"0".repeat(4300)), Some(0), "the most digits Python reads");
        assert_eq!(Integer::read(&format!("{}1", "0".repeat(4300))), None, "one digit more");
    }

    #[test]
    fn a_number_past_what_it_holds_stops_at_its_end() {
        assert_eq!(Integer::read("99999999999999999999999"), Some(i64::MAX));
        assert_eq!(Integer::read("-99999999999999999999999"), Some(i64::MIN));
    }
}
