//! The names the router once resolved, on disk: `rules::memory` says what they are.

use crate::json_file::JsonFile;
use crate::store_error::StoreError;
use rules::JsonForm;
use rules::memory::Memory;
use std::fs;
use std::path::{Path, PathBuf};

/// `data/names.json`: `{"names": {address: [name, when it was last seen]}}`, by address, written whole and in one step.
///
/// A file that cannot be read is no empty memory, and is not treated as one: emptiness would be written over it at the next round, and two
/// weeks of names gone unsaid. Reading it is an error, and whoever reads decides what to do with a memory lost — the server sets the file
/// aside (`set_aside`) and begins again.
#[derive(Debug, Clone)]
pub struct MemoryFile {
    file: JsonFile,
}

impl MemoryFile {
    /// The file's name in `data/`.
    pub const FILE: &'static str = "names.json";
    /// What an unreadable file's name ends in once it is set aside.
    pub const ASIDE: &'static str = ".unreadable";

    /// The file under `data_dir`.
    pub fn new(data_dir: &Path) -> Self {
        Self { file: JsonFile::new(data_dir.join(Self::FILE)) }
    }

    /// The memory as it lies on disk. No file is an empty memory: the map has only just begun to remember. A file that is there and cannot
    /// be read as one is `StoreError::Book`.
    pub fn read(&self) -> Result<Memory, StoreError> {
        // A folder where the file should be is no file either: the old server asked `is_file` too.
        if !self.file.path().is_file() {
            return Ok(Memory::default());
        }
        match self.file.read()? {
            None => Ok(Memory::default()),
            Some(payload) => Memory::from_payload(&payload).map_err(|words| StoreError::Book(format!("{}: {words}", Self::FILE))),
        }
    }

    /// Replaces the file with this memory.
    pub fn write(&self, memory: &Memory) -> Result<(), StoreError> {
        Ok(self.file.write(&memory.payload(), JsonForm::TEXT.indented(1))?)
    }

    /// Where an unreadable file is set aside: beside itself, as `names.json.unreadable`.
    pub fn aside(&self) -> PathBuf {
        self.file.path().with_file_name(format!("{}{}", Self::FILE, Self::ASIDE))
    }

    /// Moves an unreadable file aside rather than letting it be written over: it may be the only copy of two weeks of names, and a person
    /// may want to look at why it broke. One set aside before is replaced.
    pub fn set_aside(&self) -> Result<(), StoreError> {
        Ok(fs::rename(self.file.path(), self.aside())?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const MORNING: &str = "2026-09-24T08:00:00+00:00";

    /// A data folder of a test's own, empty.
    fn folder(test: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("lan-map-memory-{test}-{}", std::process::id()));
        drop(fs::remove_dir_all(&root));
        root
    }

    fn remembered() -> Memory {
        Memory::default()
            .learned(&[json!({"name": "push.apple.com", "data": "17.57.144.10", "type": "A", "ttl": "00:04:33"})], MORNING)
    }

    // --- from tests/test_memory.py ---------------------------------------------------------------

    #[test]
    fn written_and_read_back_is_the_same() {
        let root = folder("again");
        let file = MemoryFile::new(&root);
        file.write(&remembered()).unwrap();
        assert_eq!(file.read().unwrap(), remembered());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn no_file_is_an_empty_memory() {
        let root = folder("none");
        assert_eq!(MemoryFile::new(&root).read().unwrap(), Memory::default());
    }

    /// Emptiness would be written over it at the next round, and two weeks gone unsaid.
    #[test]
    fn a_broken_file_is_an_error_not_an_empty_memory() {
        let root = folder("broken");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join(MemoryFile::FILE), "{not json").unwrap();
        assert!(matches!(MemoryFile::new(&root).read(), Err(StoreError::Book(words)) if words.starts_with("names.json: ")));
        fs::remove_dir_all(&root).unwrap();
    }

    /// To the byte as the old server wrote it, and read it: `json.dumps(..., ensure_ascii=False, indent=1)` and a line end.
    #[test]
    fn the_file_is_a_plain_table() {
        let root = folder("plain");
        MemoryFile::new(&root).write(&remembered()).unwrap();
        let text = fs::read_to_string(root.join(MemoryFile::FILE)).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&text).unwrap(),
            json!({"names": {"17.57.144.10": ["push.apple.com", MORNING]}})
        );
        assert_eq!(
            text,
            "{\n \"names\": {\n  \"17.57.144.10\": [\n   \"push.apple.com\",\n   \"2026-09-24T08:00:00+00:00\"\n  ]\n }\n}\n"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    // --- from tests/test_remembering.py ----------------------------------------------------------

    /// What the server's recall does with it: the file goes aside as it was, and the memory begins again, empty.
    #[test]
    fn an_unreadable_memory_is_set_aside_not_written_over() {
        let root = folder("aside");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join(MemoryFile::FILE), "{not json").unwrap();
        let file = MemoryFile::new(&root);
        assert!(file.read().is_err());
        file.set_aside().unwrap();
        assert_eq!(file.aside(), root.join("names.json.unreadable"));
        assert_eq!(fs::read_to_string(file.aside()).unwrap(), "{not json");
        assert_eq!(file.read().unwrap(), Memory::default());
        file.write(&remembered()).unwrap();
        assert_eq!(fs::read_to_string(file.aside()).unwrap(), "{not json");
        fs::remove_dir_all(&root).unwrap();
    }

    // --- its own ---------------------------------------------------------------------------------

    #[test]
    fn a_folder_where_the_file_should_be_is_no_file() {
        let root = folder("folder");
        fs::create_dir_all(root.join(MemoryFile::FILE)).unwrap();
        assert_eq!(MemoryFile::new(&root).read().unwrap(), Memory::default());
        fs::remove_dir_all(&root).unwrap();
    }
}
