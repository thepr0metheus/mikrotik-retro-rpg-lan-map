//! Random bytes, for the names of temporary files.

use std::fs::File;
use std::io::{self, Read};

/// What the system's generator gives.
pub struct Random;

impl Random {
    /// `count` bytes as lowercase hex: two writers of one file never take one temporary name.
    pub(crate) fn hex(count: usize) -> io::Result<String> {
        let mut bytes = vec![0u8; count];
        File::open("/dev/urandom")?.read_exact(&mut bytes)?;
        Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_draws_differ_and_have_their_size() {
        let (one, other) = (Random::hex(8).unwrap(), Random::hex(8).unwrap());
        assert_eq!(one.len(), 16);
        assert_ne!(one, other);
    }
}
