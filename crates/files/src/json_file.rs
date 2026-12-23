//! A JSON file of this service's own in `data/`, written whole and in one step.

use crate::atomic::AtomicFile;
use crate::store_error::StoreError;
use rules::JsonForm;
use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// A book of the service: `access.json`, `kars.json`, `trash.json`. Which store owns it says what it means; this is how it lies on the disk. A file that cannot be
/// read is never taken for an empty one and never written over: nothing is known of what it held, and the owner is told why.
#[derive(Debug, Clone)]
pub struct JsonFile {
    path: PathBuf,
}

impl JsonFile {
    /// The file at this path.
    pub(crate) fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Where it lies.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// Its name, as the words about it say it.
    pub(crate) fn name(&self) -> String {
        self.path.file_name().map_or_else(|| self.path.display().to_string(), |name| name.to_string_lossy().into_owned())
    }

    /// What it holds; `None` while it was never written. `StoreError::Book` when it is there and cannot be read.
    pub(crate) fn read(&self) -> Result<Option<Value>, StoreError> {
        let bytes = match fs::read(&self.path) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(self.broken(&err)),
            Ok(bytes) => bytes,
        };
        let text = String::from_utf8(bytes).map_err(|err| self.broken(&err))?;
        serde_json::from_str(&text).map(Some).map_err(|err| self.broken(&err))
    }

    fn broken(&self, why: &dyn std::fmt::Display) -> StoreError {
        StoreError::Book(format!("{}: {why}", self.name()))
    }

    /// Replaces it, with the line end the owner's editor expects.
    pub(crate) fn write(&self, value: &Value, style: JsonForm) -> io::Result<()> {
        AtomicFile::write(&self.path, format!("{}\n", style.write(value)).as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn file(name: &str) -> JsonFile {
        let root = std::env::temp_dir().join(format!("lan-map-json-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&root));
        JsonFile::new(root.join("deep").join("book.json"))
    }

    #[test]
    fn it_is_absent_till_written_and_then_reads_back_in_its_order() {
        let book = file("back");
        assert!(book.read().unwrap().is_none());
        book.write(&json!({"я": 1, "a": [true]}), JsonForm::TEXT.indented(2)).unwrap();
        assert_eq!(fs::read_to_string(book.path()).unwrap(), "{\n  \"я\": 1,\n  \"a\": [\n    true\n  ]\n}\n");
        assert_eq!(serde_json::to_string(&book.read().unwrap().unwrap()).unwrap(), "{\"я\":1,\"a\":[true]}");
        fs::remove_dir_all(book.path().parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn what_cannot_be_read_says_so_and_is_no_empty_book() {
        let book = file("broken");
        book.write(&json!({}), JsonForm::TEXT).unwrap();
        for broken in [b"not json".as_slice(), b"\xff\xfe"] {
            fs::write(book.path(), broken).unwrap();
            assert!(matches!(book.read(), Err(StoreError::Book(words)) if words.starts_with("book.json: ")));
        }
        fs::remove_dir_all(book.path().parent().unwrap().parent().unwrap()).unwrap();
    }
}
