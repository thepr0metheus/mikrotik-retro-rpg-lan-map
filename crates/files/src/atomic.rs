//! A file replaced whole: a reader sees the old one or the new one, never half.

use crate::random::Random;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// A write through a hidden temporary file beside the target, then a rename. Hidden, so that
/// Obsidian and the listings pass over it; a killed process leaves at worst one such file, never a half target.
pub struct AtomicFile;

impl AtomicFile {
    /// The mode of what the owner reads over SSH too.
    pub const MODE: u32 = 0o644;

    /// Replaces `path` with `body`, with the mode `MODE`. The folder is made if it is missing. A failed write leaves the old file and no temporary one.
    pub(crate) fn write(path: &Path, body: &[u8]) -> io::Result<()> {
        Self::write_with_mode(path, body, Self::MODE)
    }

    /// As `write`, with a mode of its own.
    pub(crate) fn write_with_mode(path: &Path, body: &[u8], mode: u32) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let temporary = Self::temporary(path)?;
        let written = fs::write(&temporary, body)
            .and_then(|()| fs::set_permissions(&temporary, fs::Permissions::from_mode(mode)))
            .and_then(|()| fs::rename(&temporary, path));
        if written.is_err() {
            // The write's own failure is what the caller hears; a temporary file that was never made cannot be removed.
            drop(fs::remove_file(&temporary));
        }
        written
    }

    fn temporary(path: &Path) -> io::Result<PathBuf> {
        Ok(path.with_file_name(format!(".{}.tmp", Random::hex(8)?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("lan-map-atomic-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&folder));
        folder
    }

    #[test]
    fn replaces_the_file_and_leaves_nothing_beside_it() {
        let root = folder("replaces");
        let path = root.join("deep").join("state.json");
        AtomicFile::write(&path, b"one").unwrap();
        AtomicFile::write(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o644);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_mode_of_its_own_is_kept() {
        let root = folder("mode");
        let path = root.join("tokens.json");
        AtomicFile::write_with_mode(&path, b"{}", 0o600).unwrap();
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        fs::remove_dir_all(&root).unwrap();
    }
}
