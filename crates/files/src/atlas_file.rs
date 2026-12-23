//! The atlas on disk: `data/atlas.json`, what the owner named and drew, written whole or not at all.

use crate::json_file::JsonFile;
use crate::store_error::StoreError;
use rules::JsonForm;
use rules::atlas::Atlas;
use std::io;
use std::path::PathBuf;

/// The file of the atlas.
#[derive(Debug, Clone)]
pub struct AtlasFile {
    file: JsonFile,
}

impl AtlasFile {
    /// The atlas at this path.
    pub fn new(path: PathBuf) -> Self {
        Self { file: JsonFile::new(path) }
    }

    /// The atlas; an empty one while none was ever written. A file that does not read as an atlas is a refusal, never an empty atlas:
    /// it is the owner's work.
    pub fn read(&self) -> Result<Atlas, StoreError> {
        match self.file.read()? {
            None => Ok(Atlas::empty()),
            Some(payload) => {
                Atlas::from_payload(&payload).map_err(|bad| StoreError::Book(format!("{}: {bad}", self.file.name())))
            }
        }
    }

    /// Replaces the atlas, as it was always written: one space of indent, letters as they are.
    pub fn write(&self, atlas: &Atlas) -> io::Result<()> {
        self.file.write(&atlas.payload(), JsonForm::TEXT.indented(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::fs;

    fn file(name: &str) -> (PathBuf, AtlasFile) {
        let root = std::env::temp_dir().join(format!("lan-map-atlas-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&root));
        let path = root.join("atlas.json");
        (root, AtlasFile::new(path))
    }

    #[test]
    fn no_file_is_an_empty_atlas_and_a_written_one_reads_back_as_python_wrote_it() {
        let (root, atlas) = file("back");
        assert_eq!(atlas.read().unwrap(), Atlas::empty());
        let fields = json!({"name": "ноутбук"});
        let written = Atlas::empty().with_device("AA:BB", fields.as_object().unwrap());
        atlas.write(&written).unwrap();
        let text = fs::read_to_string(root.join("atlas.json")).unwrap();
        assert_eq!(
            text,
            "{\n \"segments\": {},\n \"devices\": {\n  \"AA:BB\": {\n   \"name\": \"ноутбук\"\n  }\n },\n \"same\": [],\n \"ports\": {}\n}\n"
        );
        assert_eq!(atlas.read().unwrap(), written);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_file_that_is_no_atlas_is_said_so() {
        let (root, atlas) = file("broken");
        fs::create_dir_all(&root).unwrap();
        for broken in [Value::String("not json {".into()), json!({"devices": [1]})] {
            let text = match &broken {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            fs::write(root.join("atlas.json"), text).unwrap();
            assert!(matches!(atlas.read(), Err(StoreError::Book(words)) if words.starts_with("atlas.json: ")));
        }
        fs::remove_dir_all(root).unwrap();
    }
}
