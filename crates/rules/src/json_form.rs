//! A JSON value in one format, to the byte: a space after `,` and `:`, keys in the order they came, a float in the shortest digits that read back and always with a point or an exponent.
//!
//! What goes out as an answer could be spaced any way. But the home's docs app, where this writer comes from, hashes some of what it writes
//! into a revision that is kept (a note's, a drawing's, a skill's), and the files in `data/` are backed up as text, where a change of spacing
//! would look like a change of everything. So one writer, in the format they were all written in, for everything.

use serde_json::Value;

/// One way of writing the format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JsonForm {
    ascii: bool,
    between: &'static str,
    after_key: &'static str,
    indent: Option<usize>,
}

impl JsonForm {
    /// Letters past ASCII as they stand: what an answer and most files are.
    pub const TEXT: Self = Self { ascii: false, between: ", ", after_key: ": ", indent: None };
    /// With ASCII escapes.
    pub const ASCII: Self = Self { ascii: true, between: ", ", after_key: ": ", indent: None };

    /// Each item on its own line, `n` spaces to a level: `,` then ends the line with no space.
    pub const fn indented(self, n: usize) -> Self {
        Self { between: ",", indent: Some(n), ..self }
    }

    /// The value's text.
    pub fn write(&self, value: &Value) -> String {
        let mut out = String::new();
        self.put(&mut out, value, 0);
        out
    }

    fn put(&self, out: &mut String, value: &Value, depth: usize) {
        match value {
            Value::Null => out.push_str("null"),
            Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
            Value::Number(number) => match number.as_f64().filter(|_| number.is_f64()) {
                Some(float) => out.push_str(&Self::float(float)),
                None => out.push_str(&number.to_string()),
            },
            Value::String(text) => self.string(out, text),
            Value::Array(items) => {
                out.push('[');
                for (at, item) in items.iter().enumerate() {
                    self.before_item(out, at, depth + 1);
                    self.put(out, item, depth + 1);
                }
                self.closing(out, items.is_empty(), depth, ']');
            }
            Value::Object(fields) => {
                out.push('{');
                for (at, (key, item)) in fields.iter().enumerate() {
                    self.before_item(out, at, depth + 1);
                    self.string(out, key);
                    out.push_str(self.after_key);
                    self.put(out, item, depth + 1);
                }
                self.closing(out, fields.is_empty(), depth, '}');
            }
        }
    }

    fn before_item(&self, out: &mut String, at: usize, depth: usize) {
        if at > 0 {
            out.push_str(self.between);
        }
        self.line(out, depth);
    }

    fn closing(&self, out: &mut String, empty: bool, depth: usize, mark: char) {
        if !empty {
            self.line(out, depth);
        }
        out.push(mark);
    }

    fn line(&self, out: &mut String, depth: usize) {
        if let Some(indent) = self.indent {
            out.push('\n');
            out.push_str(&" ".repeat(indent * depth));
        }
    }

    /// A string, with ASCII escapes under `ascii`, a letter past the basic plane as its two surrogates.
    fn string(&self, out: &mut String, text: &str) {
        out.push('"');
        for letter in text.chars() {
            match letter {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                '\u{8}' => out.push_str("\\b"),
                '\u{c}' => out.push_str("\\f"),
                ' '..='~' => out.push(letter),
                '\u{0}'..='\u{1f}' => Self::escaped(out, letter),
                other if self.ascii => Self::escaped(out, other),
                other => out.push(other),
            }
        }
        out.push('"');
    }

    fn escaped(out: &mut String, letter: char) {
        let mut units = [0u16; 2];
        for unit in letter.encode_utf16(&mut units) {
            out.push_str(&format!("\\u{unit:04x}"));
        }
    }

    /// A float: the shortest digits that read back, in exponent form below 1e-4 and from 1e16.
    pub fn float(value: f64) -> String {
        let scientific = format!("{value:e}");
        let Some((digits, exponent)) = scientific.split_once('e') else {
            return scientific;
        };
        // absent-ok: Rust's exponent form always has a whole exponent; zero leaves the number in its plain form.
        let exponent: i32 = exponent.parse().unwrap_or(0);
        if (-4..16).contains(&exponent) {
            let plain = format!("{value}");
            return if plain.contains('.') { plain } else { format!("{plain}.0") };
        }
        let sign = if exponent < 0 { '-' } else { '+' };
        format!("{digits}e{sign}{:02}", exponent.abs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_float_is_written_as_python_repr_writes_it() {
        for (value, want) in [
            (0.0, "0.0"),
            (1.0, "1.0"),
            (0.7, "0.7"),
            (-2.5, "-2.5"),
            (100000.0, "100000.0"),
            (0.0001, "0.0001"),
            (0.00001, "1e-05"),
            (1.5e-7, "1.5e-07"),
            (1e15, "1000000000000000.0"),
            (1e16, "1e+16"),
            (1.5e22, "1.5e+22"),
            (1e100, "1e+100"),
            (1_790_000_000.25, "1790000000.25"),
        ] {
            assert_eq!(JsonForm::float(value), want, "{value}");
        }
    }

    #[test]
    fn the_ways_of_dumps_are_pythons() {
        let value = json!({"b": [1, 1.0, "я"], "a": {"x": null, "y": true}, "e": [], "o": {}});
        assert_eq!(JsonForm::TEXT.write(&value), r#"{"b": [1, 1.0, "я"], "a": {"x": null, "y": true}, "e": [], "o": {}}"#);
        assert_eq!(JsonForm::ASCII.write(&json!("я😀")), r#""\u044f\ud83d\ude00""#);
        assert_eq!(
            JsonForm::TEXT.indented(1).write(&json!({"a": [1, {"b": []}], "c": {}})),
            "{\n \"a\": [\n  1,\n  {\n   \"b\": []\n  }\n ],\n \"c\": {}\n}"
        );
    }

    #[test]
    fn control_letters_are_escaped_as_python_escapes_them() {
        assert_eq!(JsonForm::TEXT.write(&json!("a\"\\\n\t\u{1}\u{7f}я")), "\"a\\\"\\\\\\n\\t\\u0001\u{7f}я\"");
    }
}
