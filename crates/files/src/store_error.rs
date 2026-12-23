//! What a file of the map answers when it cannot do what it was asked: one kind of failure for every file of this crate, so that `?` goes
//! through all of them.

use std::fmt;
use std::io;

/// A file's failure, each kind by its own name: the routes answer them differently.
#[derive(Debug)]
pub enum StoreError {
    /// The file is there and cannot be read as what it should hold: what it holds is not known, and it is not written over. The words say
    /// why, for the owner.
    Book(String),
    /// The disk failed.
    Io(io::Error),
}

impl fmt::Display for StoreError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Book(words) => out.write_str(words),
            Self::Io(error) => write!(out, "{error}"),
        }
    }
}

impl StoreError {
    /// What the asker hears of it: the system's words for a failure of the disk, as `strerror` says them, or the words of a file that
    /// does not read.
    pub fn words(&self) -> String {
        match self {
            Self::Book(words) => words.clone(),
            Self::Io(error) => Self::strerror(error),
        }
    }

    /// The system's words for a failure, as `strerror` says them — "Permission denied": Rust's own add ` (os error N)`, which no answer of
    /// the map ever held. A failure that is not the system's is said in its own words.
    pub fn strerror(error: &io::Error) -> String {
        let words = error.to_string();
        let Some(code) = error.raw_os_error() else {
            return words;
        };
        match words.strip_suffix(&format!(" (os error {code})")) {
            Some(bare) => bare.to_string(),
            None => words,
        }
    }
}

impl std::error::Error for StoreError {}

impl From<io::Error> for StoreError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_says_its_failure_as_strerror_does() {
        let denied = io::Error::from_raw_os_error(13);
        assert_eq!(StoreError::strerror(&denied), "Permission denied");
        assert_eq!(StoreError::Io(denied).words(), "Permission denied");
        assert_eq!(StoreError::strerror(&io::Error::other("no way")), "no way");
        assert_eq!(StoreError::Book("specs.json: not a table".into()).words(), "specs.json: not a table");
    }
}
