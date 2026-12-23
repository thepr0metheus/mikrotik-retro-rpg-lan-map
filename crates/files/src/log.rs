//! The service's journal.

use std::fmt::Display;

/// Lines on stderr, where Docker keeps them: a level and the words. The words are in English, and quote Russian where they quote an answer. No state:
/// a line is written and gone.
pub struct Log;

impl Log {
    /// What happened as it should.
    pub fn info(words: impl Display) {
        Self::line("INFO", words);
    }

    /// What is odd and goes on.
    pub fn warning(words: impl Display) {
        Self::line("WARNING", words);
    }

    /// What failed.
    pub fn error(words: impl Display) {
        Self::line("ERROR", words);
    }

    #[allow(clippy::print_stderr, reason = "this is the one place that writes to the journal")]
    fn line(level: &str, words: impl Display) {
        eprintln!("{level} {words}");
    }
}
