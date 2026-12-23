//! The folder that holds the map's own folder and its neighbours, as mounted for the container watcher: which of them hold a compose file.
//! Only names are read here; no compose file is ever opened.

use rules::containers::Round;
use std::fs;
use std::io;
use std::path::PathBuf;

/// The folder beside the map's.
#[derive(Debug, Clone)]
pub struct AppsFolder {
    path: PathBuf,
}

impl AppsFolder {
    /// Where the watcher's compose file mounts it.
    pub const MOUNTED: &'static str = "/apps";

    /// The folder at `path`.
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// The folders in it that hold a compose file, with the file's name: projects, started or not, by name, small letters and capitals
    /// alike. None when the folder is not there. A name that is no UTF-8 is told with `�` where its bytes do not read.
    pub fn folders(&self) -> io::Result<Vec<(String, String)>> {
        if !self.path.is_dir() {
            return Ok(Vec::new());
        }
        let mut entries = fs::read_dir(&self.path)?
            .map(|entry| entry.map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path())))
            .collect::<io::Result<Vec<_>>>()?;
        entries.sort_by_key(|(name, _)| Round::folder_key(name));
        let mut found = Vec::new();
        for (name, path) in entries {
            if Round::skipped(&name) || !path.is_dir() {
                continue;
            }
            if let Some(compose) = Round::COMPOSE.iter().find(|compose| path.join(compose).is_file()) {
                found.push((name, compose.to_string()));
            }
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folders_beside_the_maps_are_those_with_a_compose_file() {
        let root = std::env::temp_dir().join(format!("lan-map-apps-{}", std::process::id()));
        drop(fs::remove_dir_all(&root));
        for (name, compose) in
            [("lan-map", "compose.yaml"), ("plane", "docker-compose.yml"), ("Chat", "compose.yml"), ("xwiki", "compose.yaml")]
        {
            fs::create_dir_all(root.join(name)).unwrap();
            fs::write(root.join(name).join(compose), "secret: hunter2-do-not-leak\n").unwrap();
        }
        fs::create_dir(root.join("notes")).unwrap();
        fs::create_dir_all(root.join("#recycle").join("old")).unwrap();
        fs::write(root.join("#recycle").join("compose.yaml"), "x").unwrap();
        fs::create_dir(root.join(".hidden")).unwrap();
        fs::write(root.join(".hidden").join("compose.yaml"), "x").unwrap();
        fs::write(root.join("stray.yaml"), "x").unwrap();
        let found = AppsFolder::new(root.clone()).folders().unwrap();
        let want =
            [("Chat", "compose.yml"), ("lan-map", "compose.yaml"), ("plane", "docker-compose.yml"), ("xwiki", "compose.yaml")];
        assert_eq!(found, want.map(|(folder, compose)| (folder.to_string(), compose.to_string())));
        assert_eq!(AppsFolder::new(root.join("gone")).folders().unwrap(), Vec::new(), "not mounted: no folders");
        fs::remove_dir_all(&root).unwrap();
    }
}
