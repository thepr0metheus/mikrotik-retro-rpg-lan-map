//! The lump the page gets, read where the telling needs it: a field as text, a list, a yes.

use crate::atlas::Atlas;
use crate::said::Part;
use serde_json::Value;

/// How the telling reads the lump.
pub(super) struct Lump;

impl Lump {
    /// A field as text, as Python's `str` once wrote it; "" when the lump does not have it.
    pub(super) fn text(value: &Value, key: &str) -> String {
        // absent-ok: the view writes every field it has; one it leaves out is told as nothing, as Python's `.get(key, "")` told it.
        value.get(key).map(Self::shown).unwrap_or_default()
    }

    /// A value as text: a number as its digits, `true` as `True`, nothing as "".
    pub(super) fn shown(value: &Value) -> String {
        match Part::of_value(value) {
            Part::Text(text) => text,
            Part::Phrase(said) => said.key().to_string(),
        }
    }

    /// A field that is a list; an empty one when the lump does not have it.
    pub(super) fn list<'v>(value: &'v Value, key: &str) -> &'v [Value] {
        value.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
    }

    /// Whether a field says yes, as Python's `bool` read it.
    pub(super) fn yes(value: &Value, key: &str) -> bool {
        value.get(key).is_some_and(Self::truthy)
    }

    /// Whether a value says yes, as Python's `bool` read it.
    pub(super) fn truthy(value: &Value) -> bool {
        Atlas::truthy(value)
    }
}
