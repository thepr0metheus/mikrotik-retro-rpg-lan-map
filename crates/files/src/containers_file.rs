//! data/containers.json on disk: the container watcher writes it whole, and the map reads it. What it holds is `rules::containers`.
//!
//! Beside it lies the map's note, data/containers.ask: how a reader's POST /api/refresh reaches the watcher, a service with no network.
//! The map leaves it; the watcher takes it away before the round that answers it.

use crate::atomic::AtomicFile;
use crate::json_file::JsonFile;
use crate::log::Log;
use rules::JsonForm;
use rules::containers::Written;
use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// data/containers.json, and the note beside it.
#[derive(Debug, Clone)]
pub struct ContainersFile {
    path: PathBuf,
}

impl ContainersFile {
    /// The snapshot's name in the data folder.
    pub const FILE: &'static str = "containers.json";
    /// The note the map leaves beside the snapshot when a reader wants it fresh.
    pub const ASK: &'static str = "containers.ask";

    /// The snapshot in the data folder `data_dir`.
    pub fn new(data_dir: &Path) -> Self {
        Self { path: data_dir.join(Self::FILE) }
    }

    /// The snapshot at a path of its own: the watcher's `--out`. The note lies beside it.
    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    /// Where the snapshot lies.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// What the file holds: no file yet, a file that does not read as a snapshot, or the snapshot. A file that does not read is said in
    /// the journal, and never taken for an empty host.
    pub fn read(&self) -> Written {
        match JsonFile::new(self.path.clone()).read() {
            Ok(None) => Written::NoFile,
            Ok(Some(value)) => {
                let written = Written::of(value);
                if written == Written::Unreadable {
                    Log::warning(format!("{} does not read: no table", Self::FILE));
                }
                written
            }
            Err(error) => {
                Log::warning(format!("{} does not read: {error}", Self::FILE));
                Written::Unreadable
            }
        }
    }

    /// Writes the snapshot whole or not at all: through a temporary file, 644 so that the map can read it, and byte for byte as the Python
    /// watcher wrote it — `json.dump(snapshot, ensure_ascii=False, indent=1)`, with no line end after it. The old map reads what the new
    /// watcher writes, and the other way round.
    pub fn write(&self, snapshot: &Value) -> io::Result<()> {
        AtomicFile::write(&self.path, JsonForm::TEXT.indented(1).write(snapshot).as_bytes())
    }

    /// Where the note lies: beside the snapshot.
    pub fn note(&self) -> PathBuf {
        self.path.with_file_name(Self::ASK)
    }

    /// Leaves the note, saying when it was asked: the map's half.
    pub fn ask(&self, asked: &str) -> io::Result<()> {
        fs::write(self.note(), asked)
    }

    /// Whether a note is waiting.
    pub fn asked(&self) -> bool {
        self.note().exists()
    }

    /// Takes the note away: no note is no fault.
    pub fn take_note(&self) -> io::Result<()> {
        match fs::remove_file(self.note()) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            done => done,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("lan-map-containers-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&folder));
        folder
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> =
            fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    #[test]
    fn the_file_is_written_whole_and_readable_by_the_map() {
        let data = folder("whole").join("data");
        let file = ContainersFile::new(&data);
        let snapshot = json!({"taken": "2026-09-28T12:00:00+00:00", "every": 0, "host": {"name": "NAS01"}, "folders": [], "containers": [{"name": "я"}]});
        file.write(&snapshot).unwrap();
        assert_eq!(file.read(), Written::of(snapshot));
        assert_eq!(fs::metadata(file.path()).unwrap().permissions().mode() & 0o777, 0o644);
        assert_eq!(names(&data), [ContainersFile::FILE]);
        // As python3.14's `json.dump(…, ensure_ascii=False, indent=1)` wrote it: no line end after the last brace.
        assert_eq!(
            fs::read_to_string(file.path()).unwrap(),
            "{\n \"taken\": \"2026-09-28T12:00:00+00:00\",\n \"every\": 0,\n \"host\": {\n  \"name\": \"NAS01\"\n },\n \"folders\": [],\n \"containers\": [\n  {\n   \"name\": \"я\"\n  }\n ]\n}"
        );
        fs::remove_dir_all(data.parent().unwrap()).unwrap();
    }

    #[test]
    fn no_file_is_no_snapshot_and_a_broken_one_is_unreadable_not_an_empty_host() {
        let data = folder("broken");
        let file = ContainersFile::new(&data);
        assert_eq!(file.read(), Written::NoFile);
        fs::create_dir_all(&data).unwrap();
        for broken in [b"{\"taken\": ".as_slice(), b"\xff\xfe", b"[]"] {
            fs::write(file.path(), broken).unwrap();
            assert_eq!(file.read(), Written::Unreadable, "{broken:?}");
        }
        fs::remove_file(file.path()).unwrap();
        fs::create_dir(file.path()).unwrap();
        assert_eq!(file.read(), Written::Unreadable, "a folder in its place");
        fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn the_note_lies_beside_the_snapshot_and_taking_none_is_no_fault() {
        let data = folder("note");
        fs::create_dir_all(&data).unwrap();
        let file = ContainersFile::at(data.join("snapshot.json"));
        assert_eq!(file.note(), data.join(ContainersFile::ASK));
        assert!(!file.asked());
        file.take_note().unwrap();
        file.ask("2026-09-28T09:30:00+00:00").unwrap();
        assert!(file.asked());
        assert_eq!(fs::read_to_string(file.note()).unwrap(), "2026-09-28T09:30:00+00:00");
        file.take_note().unwrap();
        assert!(!file.asked());
        fs::remove_dir_all(&data).unwrap();
    }
}
