//! `data/specs.json` on disk: `rules::specs` says what a card may hold.

use crate::json_file::JsonFile;
use crate::store_error::StoreError;
use rules::JsonForm;
use rules::specs::Specs;
use std::path::Path;

/// `data/specs.json`: `{"devices": {key: card}}`, read whole and written whole in one step, so that a reader sees the old cards or the
/// new ones, never half. No file is no cards yet. A file that does not read is somebody's work: `StoreError::Book` says why, and it is
/// never taken for no cards.
#[derive(Debug, Clone)]
pub struct SpecsFile {
    file: JsonFile,
}

impl SpecsFile {
    /// The file's name in `data/`.
    pub const FILE: &'static str = "specs.json";

    /// The cards' file under `data_dir`.
    pub fn new(data_dir: &Path) -> Self {
        Self { file: JsonFile::new(data_dir.join(Self::FILE)) }
    }

    /// Every card written; none while the file was never written.
    pub fn read(&self) -> Result<Specs, StoreError> {
        match self.file.read()? {
            None => Ok(Specs::default()),
            Some(payload) => Specs::from_payload(&payload).map_err(|bad| StoreError::Book(format!("{}: {bad}", Self::FILE))),
        }
    }

    /// Replaces the file with `specs`, through a temporary file: an interrupted write leaves no half-file.
    pub fn write(&self, specs: &Specs) -> Result<(), StoreError> {
        Ok(self.file.write(&specs.payload(), JsonForm::TEXT.indented(1))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;
    use std::path::PathBuf;

    const NOW: &str = "2026-10-10T18:00:00+00:00";
    const MAC: &str = "02:00:00:00:00:3E";

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("lan-map-specs-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&folder));
        folder
    }

    fn written(sent: serde_json::Value, by: &str) -> Specs {
        Specs::default().with_card(&[MAC], sent.as_object().unwrap(), &json!(by), NOW).unwrap()
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> =
            fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    #[test]
    fn the_file_comes_back_as_it_was_written() {
        let folder = folder("back");
        let written = written(json!({"os": "macOS", "disks": [{"size_gb": 4000, "type": "HDD"}]}), "me");
        let file = SpecsFile::new(&folder);
        file.write(&written).unwrap();
        assert_eq!(file.read().unwrap(), written);
        assert_eq!(SpecsFile::new(&folder.join("none")).read().unwrap(), Specs::default());
        assert_eq!(names(&folder), [SpecsFile::FILE]);
        fs::remove_dir_all(&folder).unwrap();
    }

    /// The bytes `json.dump({"devices": cards}, ensure_ascii=False, indent=1)` and a line end wrote: the old server reads what this one
    /// writes, and the backups see no change where there was none.
    #[test]
    fn the_file_is_written_to_the_byte_as_python_wrote_it() {
        let folder = folder("bytes");
        let sent = json!({"os": "macOS", "disks": [{"size_gb": 4000, "type": "HDD"}], "ram_gb": 15.5, "cpu_ghz": 5.4, "notes": "  one  \n\n two \t\n"});
        SpecsFile::new(&folder).write(&written(sent, "me")).unwrap();
        let stamp = format!("{{\n     \"updated\": \"{NOW}\",\n     \"by\": \"me\"\n    }}");
        let python = format!(
            "{{\n \"devices\": {{\n  \"{MAC}\": {{\n   \"os\": \"macOS\",\n   \"cpu_ghz\": 5.4,\n   \"ram_gb\": 15.5,\n   \"disks\": [\n    {{\n     \
             \"size_gb\": 4000,\n     \"type\": \"HDD\"\n    }}\n   ],\n   \"notes\": \"one\\n\\n two\",\n   \"stamps\": {{\n    \"os\": {stamp},\n    \
             \"cpu_ghz\": {stamp},\n    \"ram_gb\": {stamp},\n    \"disks\": {stamp},\n    \"notes\": {stamp}\n   }},\n   \"updated\": \"{NOW}\",\n   \
             \"by\": \"me\"\n  }}\n }}\n}}\n"
        );
        assert_eq!(fs::read_to_string(folder.join(SpecsFile::FILE)).unwrap(), python);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_file_that_does_not_read_says_why_and_is_no_empty_one() {
        let folder = folder("broken");
        fs::create_dir_all(&folder).unwrap();
        for (broken, why) in [("{not json", "specs.json: "), (r#"{"devices": []}"#, "specs.json: «devices» is not a table")] {
            fs::write(folder.join(SpecsFile::FILE), broken).unwrap();
            assert!(matches!(SpecsFile::new(&folder).read(), Err(StoreError::Book(words)) if words.starts_with(why)), "{broken}");
        }
        fs::remove_dir_all(&folder).unwrap();
    }
}
