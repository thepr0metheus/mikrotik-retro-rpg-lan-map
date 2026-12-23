//! `data/layout.json` on disk: `rules::layout` says what a layout may be.

use crate::json_file::JsonFile;
use crate::store_error::StoreError;
use rules::JsonForm;
use rules::layout::{Layout, LayoutError};
use std::path::Path;

/// `data/layout.json`: `{"places": {...}, "looks": {...}, "field": [...]}`, read whole and written whole in one step, so that a reader
/// sees the old layout or the new one, never half. No file is a layout nobody moved anything in; a file that does not read is said out
/// loud, never taken for an empty one.
#[derive(Debug, Clone)]
pub struct LayoutFile {
    file: JsonFile,
}

impl LayoutFile {
    /// The file's name in `data/`.
    pub const FILE: &'static str = "layout.json";

    /// The layout's file under `data_dir`.
    pub fn new(data_dir: &Path) -> Self {
        Self { file: JsonFile::new(data_dir.join(Self::FILE)) }
    }

    /// The layout as the owner left it. A file that does not read is `layout.unreadable` with what the reading said; one that holds
    /// what the checks refuse, their refusal.
    pub fn read(&self) -> Result<Layout, LayoutError> {
        match self.file.read() {
            Ok(None) => Ok(Layout::default()),
            Ok(Some(payload)) => Layout::from_payload(&payload),
            Err(error) => Err(LayoutError::unreadable(&error.to_string())),
        }
    }

    /// Replaces the file with `layout`, through a temporary file: an interrupted write leaves no half-layout.
    pub fn write(&self, layout: &Layout) -> Result<(), StoreError> {
        Ok(self.file.write(&layout.payload(), JsonForm::TEXT.indented(1))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::layout::Spot;
    use std::fs;
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("lan-map-layout-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&folder));
        folder
    }

    fn castle(x: f64, y: f64) -> Layout {
        Layout::new(vec![("замок".to_string(), Spot { x, y })], vec![], None)
    }

    #[test]
    fn no_file_means_nobody_moved_anything() {
        let folder = folder("none");
        assert!(LayoutFile::new(&folder).read().unwrap().places().is_empty());
    }

    #[test]
    fn a_broken_file_is_said_out_loud() {
        let folder = folder("broken");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(LayoutFile::FILE), "{не json").unwrap();
        assert_eq!(LayoutFile::new(&folder).read().unwrap_err().said.key(), "layout.unreadable");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn what_was_written_reads_back() {
        let root = folder("back");
        let inner = root.join("inner");
        let file = LayoutFile::new(&inner);
        file.write(&castle(1.5, 2.5)).unwrap();
        assert_eq!(file.read().unwrap().places(), castle(1.5, 2.5).places());
        let written: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(inner.join(LayoutFile::FILE)).unwrap()).unwrap();
        assert_eq!(written["places"]["замок"], serde_json::json!([1.5, 2.5]));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn no_half_written_leftovers() {
        let folder = folder("leftovers");
        LayoutFile::new(&folder).write(&castle(1.0, 2.0)).unwrap();
        let names: Vec<String> =
            fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names, [LayoutFile::FILE]);
        fs::remove_dir_all(&folder).unwrap();
    }

    /// The bytes `json.dump(..., ensure_ascii=False, indent=1)` and a line end wrote, so that the old server reads what this one writes.
    #[test]
    fn the_file_is_written_to_the_byte_as_python_wrote_it() {
        let folder = folder("bytes");
        LayoutFile::new(&folder).write(&castle(1.0, 2.0)).unwrap();
        assert_eq!(
            fs::read_to_string(folder.join(LayoutFile::FILE)).unwrap(),
            "{\n \"places\": {\n  \"замок\": [\n   1.0,\n   2.0\n  ]\n },\n \"looks\": {},\n \"field\": []\n}\n"
        );
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_file_whose_layout_is_refused_says_why() {
        let folder = folder("refused");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(LayoutFile::FILE), r#"{"places": {"a": [0, 99999]}}"#).unwrap();
        assert_eq!(LayoutFile::new(&folder).read().unwrap_err().said.key(), "layout.off-the-edge");
        fs::remove_dir_all(&folder).unwrap();
    }
}
