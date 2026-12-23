//! The only place that reads the time.

use rules::Clock;
#[cfg(feature = "test-doubles")]
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The wall clock: what the running service goes by.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> f64 {
        // absent-ok: a clock set before 1970 has no time to tell, and 0 is that moment.
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |since| since.as_secs_f64())
    }
}

/// How long something takes: monotonic, unlike the wall clock, and real even under a test's clock — a wait must end, and a round of
/// knocks says how long it took.
#[derive(Debug, Clone, Copy)]
pub struct Stopwatch {
    started: Instant,
}

impl Stopwatch {
    /// A stopwatch started now.
    pub fn start() -> Self {
        Self { started: Instant::now() }
    }

    /// How long since it started.
    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }
}

/// The tests' clock: time moves only when a file says so. Built in only with the `test-doubles` feature, which the image never has.
#[cfg(feature = "test-doubles")]
#[derive(Debug, Clone)]
pub struct FileClock {
    /// The file holding the seconds.
    pub path: PathBuf,
}

#[cfg(feature = "test-doubles")]
impl Clock for FileClock {
    fn now(&self) -> f64 {
        let text = std::fs::read_to_string(&self.path);
        // absent-ok: a test's clock that cannot be read is a broken test, and the time it then shows, 0, fails it at once.
        text.ok().and_then(|text| text.trim().parse().ok()).unwrap_or(0.0)
    }
}
