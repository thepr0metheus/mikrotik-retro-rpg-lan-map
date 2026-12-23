//! A regular expression written in the code.

use regex::Regex;

/// A constant pattern, compiled once: `static NAME: LazyLock<Regex> = LazyLock::new(|| Pattern::of(r"..."));`. It is no state: it never
/// changes after it is made, and the guard lets a `LazyLock<Regex>` stand at module level for that reason alone.
///
/// Two things this engine does not do that a reader of patterns may expect. No look-around: write such a rule by hand. And `$` is the very
/// end, not also before a last line end. A match of the whole text is written `^(?:...)$`.
pub struct Pattern;

impl Pattern {
    /// The pattern. A broken one is a mistake in the program and stops it the first time it is used, which its test does.
    #[allow(clippy::expect_used, reason = "the pattern is a constant of the program, not input: each has its test")]
    pub(crate) fn of(text: &str) -> Regex {
        Regex::new(text).expect("a pattern written in the code")
    }
}
