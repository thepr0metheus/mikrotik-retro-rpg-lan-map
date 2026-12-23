//! A value in the words of a refusal: what a request or a file holds is quoted the way the service has always quoted it, a client reads these byte for byte.

use crate::json_form::JsonForm;
use crate::pattern::Pattern;
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

/// What past ASCII cannot be printed as it stands: the categories «other» and «separator».
static NOT_PRINTED: LazyLock<Regex> = LazyLock::new(|| Pattern::of(r"^[\p{C}\p{Z}]$"));

/// How a value reads in words: a text in single quotes, unless it has them and no double ones, what cannot be printed as an escape; `null`, `true`, `false` and a number as JSON writes them; a list in
/// `[ ]` and a table in `{ }` with `, ` and `: ` between. The answers that quote what was sent, and the words about a note's file that does not read, say values in it.
pub struct Quoted;

impl Quoted {
    /// A text: in single quotes, unless the text has them and no double ones; what cannot be printed is escaped.
    pub(crate) fn text(text: &str) -> String {
        let mark = if text.contains('\'') && !text.contains('"') { '"' } else { '\'' };
        let mut out = String::with_capacity(text.len() + 2);
        out.push(mark);
        for letter in text.chars() {
            match letter {
                '\\' => out.push_str("\\\\"),
                '\t' => out.push_str("\\t"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                other if other == mark => {
                    out.push('\\');
                    out.push(other);
                }
                ' '..='~' => out.push(letter),
                other if other.is_ascii() || NOT_PRINTED.is_match(other.encode_utf8(&mut [0; 4])) => {
                    Self::escaped(&mut out, other)
                }
                other => out.push(other),
            }
        }
        out.push(mark);
        out
    }

    /// `\xNN`, `\uNNNN` or `\UNNNNNNNN`, by how far the letter lies.
    fn escaped(out: &mut String, letter: char) {
        let code = u32::from(letter);
        out.push_str(&match code {
            0..=0xff => format!("\\x{code:02x}"),
            0x100..=0xffff => format!("\\u{code:04x}"),
            _ => format!("\\U{code:08x}"),
        });
    }

    /// A JSON value inside a list or a table: a text in its quotes.
    pub(crate) fn value(value: &Value) -> String {
        match value {
            Value::Null => "null".to_string(),
            Value::Bool(true) => "true".to_string(),
            Value::Bool(false) => "false".to_string(),
            Value::Number(_) => JsonForm::TEXT.write(value),
            Value::String(text) => Self::text(text),
            Value::Array(items) => format!("[{}]", items.iter().map(Self::value).collect::<Vec<String>>().join(", ")),
            Value::Object(fields) => {
                let pairs: Vec<String> =
                    fields.iter().map(|(key, item)| format!("{}: {}", Self::text(key), Self::value(item))).collect();
                format!("{{{}}}", pairs.join(", "))
            }
        }
    }

    /// A JSON value on its own, where a name should stand: a text is the text itself, without quotes, and anything else is `value`. The words of a refusal say what was sent this way, `«['a@b', 1]»`.
    pub fn shown(value: &Value) -> String {
        match value {
            Value::String(text) => text.clone(),
            other => Self::value(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_text_is_quoted_and_escaped_in_the_format() {
        for (text, want) in [
            ("что-то", "'что-то'"),
            ("a'b", "\"a'b\""),
            ("a\"b", "'a\"b'"),
            ("a'\"b", "'a\\'\"b'"),
            ("\t\u{7f}\u{1}\u{a0}\u{2003}\u{ad}😀\u{85}\u{2028}\\", "'\\t\\x7f\\x01\\xa0\\u2003\\xad😀\\x85\\u2028\\\\'"),
            ("x\n\u{a0}", "'x\\n\\xa0'"),
            ("\r", "'\\r'"),
            ("", "''"),
        ] {
            assert_eq!(Quoted::text(text), want, "{text:?}");
        }
    }

    #[test]
    fn a_letter_past_the_plane_that_is_not_printed_has_eight_digits() {
        assert_eq!(Quoted::text("\u{e0001}"), "'\\U000e0001'");
    }

    #[test]
    fn a_value_reads_in_the_format() {
        for (value, want) in [
            (json!(5), "5"),
            (json!(-3), "-3"),
            (json!(1.5), "1.5"),
            (json!(1e22), "1e+22"),
            (json!(null), "null"),
            (json!(true), "true"),
            (json!(false), "false"),
            (json!("it's"), "\"it's\""),
            (json!([1, "a"]), "[1, 'a']"),
            (json!({"a": 1, "b": null}), "{'a': 1, 'b': null}"),
            (json!([]), "[]"),
            (json!({}), "{}"),
        ] {
            assert_eq!(Quoted::value(&value), want, "{value}");
        }
    }

    #[test]
    fn a_value_shown_on_its_own_is_a_text_without_quotes_or_what_it_reads_as() {
        for (value, want) in [
            (json!(null), "null"),
            (json!(true), "true"),
            (json!(false), "false"),
            (json!(5), "5"),
            (json!(-5), "-5"),
            (json!(1.5), "1.5"),
            (json!(1e16), "1e+16"),
            (json!("текст 'как есть'"), "текст 'как есть'"),
            (json!([]), "[]"),
            (json!({}), "{}"),
            (json!(["a@b", 1, null, true]), "['a@b', 1, null, true]"),
            (json!({"a": [1.5, {"b": null}]}), "{'a': [1.5, {'b': null}]}"),
            (json!(["it's"]), "[\"it's\"]"),
            (json!(["it's \"so\""]), "['it\\'s \"so\"']"),
            (json!(["\"so\""]), "['\"so\"']"),
            (json!(["a\\b\t\n\r\u{1}\u{7f}"]), "['a\\\\b\\t\\n\\r\\x01\\x7f']"),
            (json!(["я\u{a0}\u{ad}\u{2028}\u{200b}😀\u{e000}\u{10ffff}"]), "['я\\xa0\\xad\\u2028\\u200b😀\\ue000\\U0010ffff']"),
        ] {
            assert_eq!(Quoted::shown(&value), want, "{value}");
        }
    }
}
