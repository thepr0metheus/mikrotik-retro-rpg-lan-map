//! Who is shown the map, on the disk: `data/settings.json`, which a tick box on the map writes and every look at the map reads. What a list may
//! be is `rules::audience`'s.

use crate::json_file::JsonFile;
use rules::JsonForm;
use rules::addresses::{Address, Network};
use rules::audience::Audience;
use rules::said::Said;
use serde_json::Value;
use std::io;
use std::path::PathBuf;

/// Why a list was not chosen.
#[derive(Debug)]
pub enum AudienceError {
    /// The list cannot be taken, and the phrase says why: the asker's to mend.
    Refused(Said),
    /// The disk did not keep it.
    Io(io::Error),
}

/// The list of watchers a human chose, beside the snapshot; until one is chosen, what the environment set.
#[derive(Debug, Clone)]
pub struct AudienceFile {
    default: Vec<Network>,
    file: JsonFile,
}

impl AudienceFile {
    /// The list in the file at `path` (`data/settings.json`), and `default`, what the environment set: where the map starts its life.
    pub fn new(default: Vec<Network>, path: PathBuf) -> Self {
        Self { default, file: JsonFile::new(path) }
    }

    /// The networks the map is visible to. No file, or a broken one, means the default: the map has always read it so, and a file it cannot
    /// read must not shut everyone out.
    pub fn networks(&self) -> Vec<Network> {
        match self.file.read() {
            Ok(Some(payload)) => Audience::from_payload(&payload).unwrap_or_else(|| self.default.clone()),
            Ok(None) | Err(_) => self.default.clone(),
        }
    }

    /// A new list, refused as `Audience::choose` refuses it — `keeper`, the address of whoever chooses, cannot shut themselves out — and kept,
    /// whole, when it is taken.
    pub fn choose(&self, texts: &Value, keeper: Option<Address>) -> Result<Vec<Network>, AudienceError> {
        let chosen = Audience::choose(texts, keeper).map_err(AudienceError::Refused)?;
        self.write(&chosen).map_err(AudienceError::Io)?;
        Ok(chosen)
    }

    /// Writes the list, in one step and in the form the map has always written it.
    pub fn write(&self, chosen: &[Network]) -> io::Result<()> {
        self.file.write(&Audience::payload(chosen), JsonForm::TEXT.indented(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::access::Doorman;
    use serde_json::json;
    use std::fs;
    use std::path::Path;

    const HOME: &str = "192.168.88.10";

    fn nets(texts: &[&str]) -> Vec<Network> {
        texts.iter().map(|text| Network::parse(text).unwrap()).collect()
    }

    /// The test site's list: home and the guest network, in a folder of the test's own.
    fn audience(name: &str) -> AudienceFile {
        let root = std::env::temp_dir().join(format!("lan-map-audience-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&root));
        AudienceFile::new(nets(&["192.168.88.0/24", "192.168.20.0/24"]), root.join("data").join("settings.json"))
    }

    fn path(audience: &AudienceFile) -> &Path {
        audience.file.path()
    }

    fn clean(audience: &AudienceFile) {
        drop(fs::remove_dir_all(path(audience).parent().unwrap().parent().unwrap()));
    }

    #[test]
    fn home_chooses_who_sees_the_map() {
        let audience = audience("chooses");
        assert_eq!(audience.networks(), nets(&["192.168.88.0/24", "192.168.20.0/24"]), "no file: the default");
        let chosen = audience.choose(&json!(["192.168.88.0/24"]), Address::parse(HOME)).unwrap();
        assert_eq!(chosen, nets(&["192.168.88.0/24"]));
        assert_eq!(audience.networks(), chosen);
        let doorman = Doorman::new(vec![], vec![], nets(&["127.0.0.0/8"]));
        assert!(!doorman.may_see("127.0.0.1", Some("192.168.20.7"), &audience.networks()).allowed());
        assert!(doorman.may_see("127.0.0.1", Some(HOME), &audience.networks()).allowed());
        clean(&audience);
    }

    #[test]
    fn the_file_is_written_as_the_map_has_always_written_it() {
        let audience = audience("bytes");
        audience.choose(&json!(["192.168.88.5/24", "fd00::/8"]), Address::parse(HOME)).unwrap();
        assert_eq!(
            fs::read_to_string(path(&audience)).unwrap(),
            "{\n \"show\": [\n  \"192.168.88.0/24\",\n  \"fd00::/8\"\n ]\n}\n"
        );
        clean(&audience);
    }

    #[test]
    fn nobody_can_lock_himself_out_and_a_refused_list_writes_nothing() {
        let audience = audience("refused");
        for (texts, key) in [
            (json!(["192.168.20.0/24"]), "watchers.locks-you-out"),
            (json!([]), "watchers.empty"),
            (json!(["дом"]), "watchers.not-a-network"),
        ] {
            match audience.choose(&texts, Address::parse(HOME)) {
                Err(AudienceError::Refused(said)) => assert_eq!(said.key(), key, "{texts}"),
                other => panic!("{texts}: {other:?}"),
            }
        }
        assert!(!path(&audience).exists());
        clean(&audience);
    }

    #[test]
    fn a_broken_file_means_the_default_and_a_file_without_the_list_shows_nobody() {
        let audience = audience("broken");
        audience.write(&nets(&["192.168.88.0/24"])).unwrap();
        for broken in ["nonsense", "[]", "null", "{\"show\": [\"дом\"]}", "{\"show\": \"192.168.88.0/24\"}"] {
            fs::write(path(&audience), broken).unwrap();
            assert_eq!(audience.networks(), nets(&["192.168.88.0/24", "192.168.20.0/24"]), "{broken}");
        }
        fs::write(path(&audience), b"\xff\xfe").unwrap();
        assert_eq!(audience.networks().len(), 2, "what is not UTF-8 is no list");
        fs::write(path(&audience), "{}").unwrap();
        assert_eq!(audience.networks(), vec![]);
        clean(&audience);
    }

    #[test]
    fn a_disk_that_fails_says_so_and_is_no_refusal() {
        let audience = audience("disk");
        fs::create_dir_all(path(&audience)).unwrap();
        let failed = audience.choose(&json!(["192.168.88.0/24"]), Address::parse(HOME));
        assert!(matches!(failed, Err(AudienceError::Io(_))), "{failed:?}");
        assert_eq!(audience.networks().len(), 2, "a folder where the file should be is no list");
        clean(&audience);
    }
}
