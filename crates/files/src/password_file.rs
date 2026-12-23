//! The router's password where it lies: in a variable, or in the file a variable names. What the file says is read by
//! `rules::settings::Settings::password`; here is the disk under it.

use crate::store_error::StoreError;
use rules::said::Said;
use rules::settings::{Settings, TextReader};
use std::collections::BTreeMap;
use std::fs;

/// The file `LAN_MAP_ROUTER_PASSWORD_FILE` names, read afresh each time it is asked: drop it next to the snapshot and the next walk to the
/// router finds it, with no restart.
#[derive(Debug, Clone, Copy)]
pub struct PasswordFile;

impl PasswordFile {
    /// The password: `LAN_MAP_ROUTER_PASSWORD`, or what the file `LAN_MAP_ROUTER_PASSWORD_FILE` names holds. The refusal says what to set, or
    /// what is wrong with the file.
    pub fn password(env: &BTreeMap<String, String>) -> Result<String, Said> {
        Settings::password(env, &Self)
    }
}

impl TextReader for PasswordFile {
    fn read_text(&self, path: &str) -> Result<String, String> {
        let bytes = fs::read(path).map_err(|error| StoreError::strerror(&error))?;
        String::from_utf8(bytes).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::Shelf;
    use std::path::{Path, PathBuf};

    const BASE: &str = "/opt/lan-map";

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("lan-map-password-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&folder));
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn env(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(name, value)| ((*name).to_string(), (*value).to_string())).collect()
    }

    fn from_file(where_: &Path) -> Result<Settings, Said> {
        Settings::from_env(
            &env(&[("LAN_MAP_ROUTER_PASSWORD_FILE", where_.to_str().unwrap())]),
            Path::new(BASE),
            true,
            &PasswordFile,
        )
    }

    #[test]
    fn password_from_a_file() {
        let folder = folder("lines");
        for text in
            ["LAN_MAP_ROUTER_PASSWORD=секрет\n", "# комментарий\n\nсекрет\n", "# подсказка\nLAN_MAP_ROUTER_PASSWORD=секрет\n"]
        {
            let where_ = folder.join("router.env");
            fs::write(&where_, text).unwrap();
            assert_eq!(from_file(&where_).unwrap().router_password.as_deref(), Some("секрет"), "{text}");
        }
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn without_a_password_it_says_what_to_set() {
        let english = Shelf::of([("en".to_string(), serde_json::from_str(include_str!("../../../web/lang/en.json")).unwrap())]);
        let refused = Settings::from_env(&env(&[]), Path::new(BASE), true, &PasswordFile).err().unwrap();
        assert!(english.tongue("en").tell(&refused).contains("LAN_MAP_ROUTER_PASSWORD_FILE"));
    }

    #[test]
    fn an_empty_file_is_not_a_password() {
        let folder = folder("empty");
        let where_ = folder.join("router.env");
        fs::write(&where_, "# только подсказка\n\n").unwrap();
        assert_eq!(from_file(&where_).err().unwrap().key(), "settings.password-file-empty");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_missing_file_says_so() {
        let refused = from_file(Path::new("/нет/такого")).err().unwrap();
        assert_eq!(refused.key(), "settings.password-unreadable");
        assert_eq!(
            refused,
            Said::of("settings.password-unreadable").with("where", "/нет/такого").with("why", "No such file or directory")
        );
    }

    #[test]
    fn a_folder_or_what_is_no_text_is_no_password_file() {
        let folder = folder("strange");
        let refused = PasswordFile::password(&env(&[("LAN_MAP_ROUTER_PASSWORD_FILE", folder.to_str().unwrap())])).unwrap_err();
        assert_eq!(
            refused,
            Said::of("settings.password-unreadable").with("where", folder.to_str().unwrap()).with("why", "Is a directory")
        );
        let where_ = folder.join("router.env");
        fs::write(&where_, b"\xff\xfe").unwrap();
        assert_eq!(from_file(&where_).err().unwrap().key(), "settings.password-unreadable");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_variable_needs_no_file_and_the_file_is_read_afresh() {
        assert_eq!(PasswordFile::password(&env(&[("LAN_MAP_ROUTER_PASSWORD", "x")])).as_deref(), Ok("x"));
        let folder = folder("afresh");
        let where_ = folder.join("router.env");
        let named = env(&[("LAN_MAP_ROUTER_PASSWORD_FILE", where_.to_str().unwrap())]);
        assert!(PasswordFile::password(&named).is_err());
        fs::write(&where_, "первый\n").unwrap();
        assert_eq!(PasswordFile::password(&named).as_deref(), Ok("первый"));
        fs::write(&where_, "второй\n").unwrap();
        assert_eq!(PasswordFile::password(&named).as_deref(), Ok("второй"));
        fs::remove_dir_all(&folder).unwrap();
    }
}
