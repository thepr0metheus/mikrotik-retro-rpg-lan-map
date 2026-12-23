//! The dictionaries on disk: `web/lang/<code>.json`, the very files the page reads, so that the picture and the text say the same words.

use rules::Shelf;
use serde_json::Value;
use std::fs;
use std::path::Path;

/// The folder of dictionaries.
pub struct Dictionaries;

impl Dictionaries {
    /// Every dictionary in `folder`, by the code its file is named with. One that cannot be read, or is not JSON, says nothing, and a
    /// language with no words is not on the shelf at all — as the map always treated it. No folder is a shelf of no languages: every key is
    /// then said as itself.
    pub fn read(folder: &Path) -> Shelf {
        let Ok(entries) = fs::read_dir(folder) else {
            return Shelf::of([]);
        };
        let mut books: Vec<(String, Value)> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ending| ending == "json"))
            .filter_map(|path| {
                let code = path.file_stem()?.to_str()?.to_string();
                let text = fs::read_to_string(&path).ok()?;
                Some((code, serde_json::from_str(&text).ok()?))
            })
            .collect();
        books.sort_by(|one, other| one.0.cmp(&other.0));
        Shelf::of(books)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("lan-map-dictionaries-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&root));
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn every_dictionary_that_reads_is_a_language_and_the_rest_are_not() {
        let root = folder("some");
        fs::write(root.join("en.json"), r#"{"lang.name": "English", "a": "A"}"#).unwrap();
        fs::write(root.join("ru.json"), r#"{"lang.name": "Русский", "a": "А"}"#).unwrap();
        fs::write(root.join("xx.json"), "not json").unwrap();
        fs::write(root.join("yy.json"), "[]").unwrap();
        fs::write(root.join("notes.txt"), r#"{"a": "B"}"#).unwrap();
        let shelf = Dictionaries::read(&root);
        let codes: Vec<String> = shelf.known().into_iter().map(|one| one.code).collect();
        assert_eq!(codes, ["en", "ru"]);
        assert_eq!(shelf.tongue("ru").say("a", &[]), "А");
        drop(fs::remove_dir_all(&root));
    }

    #[test]
    fn no_folder_is_no_language() {
        let shelf = Dictionaries::read(&folder("none").join("lang"));
        assert!(shelf.known().is_empty());
        assert_eq!(shelf.tongue("en").say("refuse.inside", &[]), "refuse.inside");
    }

    #[test]
    fn the_page_dictionaries_are_read_whole() {
        let shelf = Dictionaries::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/lang"));
        assert_eq!(shelf.known().first().map(|one| one.code.as_str()), Some("en"));
        assert_ne!(shelf.tongue("en").say("refuse.inside", &[]), "refuse.inside");
    }
}
