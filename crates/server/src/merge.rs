//! Answers made of two, as Python wrote them: `{**first, **then}`.

use serde_json::Value;

/// Answers made of two: Python's `{**first, **then}`, the later fields over the earlier ones.
pub struct Merge;

impl Merge {
    /// The fields of `first`, then those of `then`; a part that is not an object adds nothing.
    pub fn of(first: Value, then: Value) -> Value {
        let mut merged = match first {
            Value::Object(fields) => fields,
            _ => serde_json::Map::new(),
        };
        if let Value::Object(fields) = then {
            merged.extend(fields);
        }
        Value::Object(merged)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_later_fields_stand_over_the_earlier_and_the_order_stays() {
        let merged = Merge::of(json!({"a": 1, "b": 2}), json!({"b": 3, "c": 4}));
        assert_eq!(rules::JsonForm::TEXT.write(&merged), r#"{"a": 1, "b": 3, "c": 4}"#);
    }
}
