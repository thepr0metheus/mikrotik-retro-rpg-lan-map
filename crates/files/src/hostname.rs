//! This machine's name, as the kernel keeps it. Docker names a container's host after the container's id, and the container watcher finds
//! its own row among Docker's containers by it.

use std::fs;
use std::path::Path;

/// The kernel's name for this machine: what Python's `socket.gethostname()` gave.
pub struct Hostname;

impl Hostname {
    /// Where Linux keeps it.
    pub const KERNEL: &'static str = "/proc/sys/kernel/hostname";

    /// The name; `None` where the kernel keeps no such file — on a Mac — or it says nothing.
    pub fn own() -> Option<String> {
        Self::read(Path::new(Self::KERNEL))
    }

    fn read(path: &Path) -> Option<String> {
        let text = fs::read_to_string(path).ok()?;
        let name = text.trim();
        (!name.is_empty()).then(|| name.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_is_the_files_one_line_and_none_without_it() {
        let path = std::env::temp_dir().join(format!("lan-map-hostname-{}", std::process::id()));
        fs::write(&path, "a1b2c3d4e5f6\n").unwrap();
        assert_eq!(Hostname::read(&path).as_deref(), Some("a1b2c3d4e5f6"));
        fs::write(&path, "\n").unwrap();
        assert_eq!(Hostname::read(&path), None);
        fs::remove_file(&path).unwrap();
        assert_eq!(Hostname::read(&path), None);
    }
}
