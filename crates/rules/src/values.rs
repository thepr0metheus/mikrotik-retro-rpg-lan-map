//! A JSON value as Python treats it, where the map's rules lean on Python's own arithmetic and truth: the spot a layout keeps, the
//! number a card keeps and tells, a size left out, a list of looks sent empty.

use serde_json::Value;

/// Python's `round(number, digits)`: the float nearest to the number rounded to that many decimals, an exact tie to the even one.
pub struct Decimals;

impl Decimals {
    /// `round(number, digits)`: 20.25 is 20.2, 0.15 is 0.1 (it lies below 0.15), 2.675 is 2.67. Rust's fixed-point form rounds the exact
    /// binary value, a tie to even, as Python does; the text it gives reads back as the float nearest to it.
    pub fn round(number: f64, digits: usize) -> f64 {
        // The form of a float always reads back, `inf` and `NaN` too: the number itself stands for a reading that cannot fail.
        format!("{number:.digits$}").parse().unwrap_or(number)
    }
}

/// Python's `if value:` over a JSON value.
pub struct Truth;

impl Truth {
    /// False for `null`, `false`, a zero, and an empty text, list or table; true for everything else.
    pub fn of(value: &Value) -> bool {
        match value {
            Value::Null => false,
            Value::Bool(flag) => *flag,
            Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
            Value::String(text) => !text.is_empty(),
            Value::Array(items) => !items.is_empty(),
            Value::Object(fields) => !fields.is_empty(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_number_is_rounded_as_python_rounds_it() {
        for (number, digits, want) in [
            (20.25, 1, 20.2),
            (20.75, 1, 20.8),
            (0.15, 1, 0.1),
            (2.675, 2, 2.67),
            (5.764, 2, 5.76),
            (0.0004, 3, 0.0),
            (15.5, 3, 15.5),
            (-0.25, 1, -0.2),
        ] {
            assert_eq!(Decimals::round(number, digits), want, "{number}");
        }
        assert!(Decimals::round(-0.04, 1).is_sign_negative());
    }

    #[test]
    fn what_python_takes_for_false_is_false() {
        for value in [json!(null), json!(false), json!(0), json!(0.0), json!(-0.0), json!(""), json!([]), json!({})] {
            assert!(!Truth::of(&value), "{value}");
        }
        for value in [json!(true), json!(1), json!(-0.5), json!(" "), json!([0]), json!({"a": null})] {
            assert!(Truth::of(&value), "{value}");
        }
    }
}
