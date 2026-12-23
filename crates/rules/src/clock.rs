//! Where the time comes from.

/// Seconds since the epoch. A parameter of whatever needs the time: a test moves it by hand, and nothing reads the wall itself (the
/// real one is the server's, `crates/server/src/clock.rs`).
pub trait Clock: Send + Sync {
    /// Now.
    fn now(&self) -> f64;
}
