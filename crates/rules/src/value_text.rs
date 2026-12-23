//! A JSON value as text, the way Python's `str()` writes what `json.loads` gave: the names in containers.json, the holes of the words in
//! /containers.md and the keys put together from a value were all made so, and a value of a kind nobody expected must read as it always did.

use crate::json_form::JsonForm;
use crate::quoted::Quoted;
use serde_json::Value;

/// Python's `str()` of a JSON value: a text as it stands, `None`, `True`, a number as its digits, a list or a table as Python's `repr`.
pub struct ValueText;

impl ValueText {
    /// The value as `str()` writes it.
    pub fn of(value: &Value) -> String {
        match value {
            Value::String(text) => text.clone(),
            other => Self::repr(other),
        }
    }

    /// The value as `repr()` writes it: a text in its quotes, inside a list or a table too.
    fn repr(value: &Value) -> String {
        match value {
            Value::Null => "None".to_string(),
            Value::Bool(true) => "True".to_string(),
            Value::Bool(false) => "False".to_string(),
            Value::Number(_) => JsonForm::TEXT.write(value),
            Value::String(text) => Quoted::text(text),
            Value::Array(items) => format!("[{}]", items.iter().map(Self::repr).collect::<Vec<_>>().join(", ")),
            Value::Object(fields) => {
                let pairs: Vec<String> =
                    fields.iter().map(|(key, item)| format!("{}: {}", Quoted::text(key), Self::repr(item))).collect();
                format!("{{{}}}", pairs.join(", "))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_value_reads_as_python_str_writes_it() {
        // Each as python3.14 gives `str(json.loads(text))`.
        for (value, text) in [
            (json!("plane"), "plane"),
            (json!(null), "None"),
            (json!(true), "True"),
            (json!(false), "False"),
            (json!(3000), "3000"),
            (json!(-1), "-1"),
            (json!(60.0), "60.0"),
            (json!(1e16), "1e+16"),
            (json!(["a", 1, null, true]), "['a', 1, None, True]"),
            (json!({"it's": [1.5, {"b": null}]}), "{\"it's\": [1.5, {'b': None}]}"),
            (json!([]), "[]"),
            (json!({}), "{}"),
        ] {
            assert_eq!(ValueText::of(&value), text, "{value}");
        }
    }
}
