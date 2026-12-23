//! The watcher's schedule, as its snapshot says it.

use crate::json_form::JsonForm;
use crate::values::Truth;
use serde_json::{Value, json};

/// Seconds between the watcher's rounds, as its snapshot wrote them: 0 is no schedule — a snapshot at the watcher's start and whenever
/// the map asks. Kept as written, so that the answers echo it unchanged; read as a number the way Python's arithmetic read it.
#[derive(Debug, Clone, PartialEq)]
pub struct Every {
    written: Value,
}

impl Every {
    /// The schedule of a snapshot older than the field: hourly.
    pub const HOURLY: u64 = 3600;

    /// From the snapshot's field: none, or `null`, is hourly.
    pub fn of(written: Option<&Value>) -> Self {
        match written {
            None | Some(Value::Null) => Self { written: json!(Self::HOURLY) },
            Some(written) => Self { written: written.clone() },
        }
    }

    /// As the answers echo it.
    pub fn written(&self) -> Value {
        self.written.clone()
    }

    /// The seconds, `true` being 1 as in Python's arithmetic; `None` for a schedule that is no number.
    pub fn seconds(&self) -> Option<f64> {
        match &self.written {
            Value::Bool(on) => Some(f64::from(u8::from(*on))),
            other => other.as_f64(),
        }
    }

    /// Whether there is a schedule at all: 0 is none.
    pub fn on(&self) -> bool {
        Truth::of(&self.written)
    }

    /// The minutes between rounds, as Python's `every // 60` wrote them: a whole number for a whole one, a float for a float; `None` for a
    /// schedule that is no number.
    pub fn minutes(&self) -> Option<String> {
        let Value::Number(number) = &self.written else {
            return matches!(self.written, Value::Bool(_)).then(|| "0".to_string());
        };
        if let Some(whole) = number.as_i64() {
            return Some(whole.div_euclid(60).to_string());
        }
        if let Some(whole) = number.as_u64() {
            return Some((whole / 60).to_string());
        }
        number.as_f64().map(|seconds| JsonForm::float((seconds / 60.0).floor()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_schedule_reads_as_python_read_it() {
        // `every`, `every // 60` and `bool(every)` as python3.14 gives them.
        for (written, seconds, minutes, on) in [
            (json!(3600), Some(3600.0), Some("60"), true),
            (json!(0), Some(0.0), Some("0"), false),
            (json!(90), Some(90.0), Some("1"), true),
            (json!(-30), Some(-30.0), Some("-1"), true),
            (json!(3600.0), Some(3600.0), Some("60.0"), true),
            (json!(true), Some(1.0), Some("0"), true),
            (json!("hourly"), None, None, true),
        ] {
            let every = Every::of(Some(&written));
            assert_eq!((every.seconds(), every.minutes().as_deref(), every.on()), (seconds, minutes, on), "{written}");
        }
        assert_eq!(Every::of(None).written(), json!(3600));
        assert_eq!(Every::of(Some(&Value::Null)).written(), json!(3600));
    }
}
