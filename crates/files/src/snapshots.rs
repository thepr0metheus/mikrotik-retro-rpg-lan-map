//! The snapshots on disk: the latest, the one before it — what "what changed" is worked out against — and a shelf of the last few, from
//! which the map can show how yesterday looked.
//!
//! Every file is written whole or not at all. Snapshots written before secrets were dropped still carry them; `scrub` puts each back
//! without them, so that the disk agrees with what is read.

use crate::atomic::AtomicFile;
use crate::store_error::StoreError;
use rules::{JsonForm, Snapshot};
use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The snapshots beside `data/snapshot.json`.
#[derive(Debug, Clone)]
pub struct Snapshots {
    latest: PathBuf,
}

impl Snapshots {
    /// How many snapshots the shelf keeps. Past that, the oldest leave.
    pub const KEEP: usize = 12;

    /// The snapshots whose latest lies at `latest`.
    pub fn new(latest: PathBuf) -> Self {
        Self { latest }
    }

    /// Where the latest lies.
    pub fn latest(&self) -> &Path {
        &self.latest
    }

    /// Where the previous snapshot lies: "what changed" is worked out against it.
    pub fn before(&self) -> PathBuf {
        let name = self.latest.file_name().map_or_else(|| "snapshot.json".into(), |name| name.to_string_lossy().into_owned());
        self.latest.with_file_name(format!("before-{name}"))
    }

    /// The shelf.
    pub fn shelf(&self) -> PathBuf {
        self.latest.parent().map_or_else(|| PathBuf::from("history"), |folder| folder.join("history"))
    }

    /// A snapshot from a file. A file that is not there is `Io` of its kind; one that does not read as a snapshot, `Book`.
    pub fn read(path: &Path) -> Result<Snapshot, StoreError> {
        let text = fs::read_to_string(path)?;
        let payload: Value = serde_json::from_str(&text).map_err(|error| StoreError::Book(error.to_string()))?;
        Snapshot::from_payload(&payload).map_err(|error| StoreError::Book(error.to_string()))
    }

    /// All or nothing: the snapshot replaces the latest, the latest steps aside as the one before, and a copy goes onto the shelf.
    pub fn write(&self, snapshot: &Snapshot) -> io::Result<PathBuf> {
        if let Some(folder) = self.latest.parent() {
            fs::create_dir_all(folder)?;
        }
        if self.latest.is_file() {
            fs::rename(&self.latest, self.before())?;
        }
        Self::lay(&self.latest, &snapshot.payload())?;
        self.keep(snapshot)?;
        Ok(self.latest.clone())
    }

    /// A payload written as the map always wrote it: one space of indent, letters as they are.
    fn lay(path: &Path, payload: &Value) -> io::Result<()> {
        AtomicFile::write(path, format!("{}\n", JsonForm::TEXT.indented(1).write(payload)).as_bytes())
    }

    /// A snapshot onto the shelf, named by when it was taken; the oldest past `KEEP` leave.
    fn keep(&self, snapshot: &Snapshot) -> io::Result<PathBuf> {
        let shelf = self.shelf();
        fs::create_dir_all(&shelf)?;
        let kept = shelf.join(format!("{}.json", snapshot.taken().replace(':', "-")));
        Self::lay(&kept, &snapshot.payload())?;
        let all = self.kept();
        for gone in all.iter().take(all.len().saturating_sub(Self::KEEP)) {
            match fs::remove_file(gone) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
        Ok(kept)
    }

    /// What lies on the shelf, oldest first.
    pub fn kept(&self) -> Vec<PathBuf> {
        let Ok(entries) = fs::read_dir(self.shelf()) else {
            return Vec::new();
        };
        let mut kept: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ending| ending == "json"))
            .collect();
        kept.sort();
        kept
    }

    /// Every snapshot on disk: the current one, the one stepped aside, and the shelf.
    pub fn stored(&self) -> Vec<PathBuf> {
        let mut stored = vec![self.latest.clone(), self.before()];
        stored.extend(self.kept());
        stored.into_iter().filter(|path| path.is_file()).collect()
    }

    /// Rewrites every stored snapshot that still holds secrets, and names the ones rewritten.
    pub fn scrub(&self) -> Result<Vec<PathBuf>, StoreError> {
        let mut done = Vec::new();
        for one in self.stored() {
            let mut payload: Value =
                serde_json::from_str(&fs::read_to_string(&one)?).map_err(|error| StoreError::Book(error.to_string()))?;
            let clean = Snapshot::from_payload(&payload).map_err(|error| StoreError::Book(error.to_string()))?;
            let tables = Value::Object(clean.tables().clone());
            // A snapshot read is an object: `from_payload` refuses anything else.
            if let Some(fields) = payload.as_object_mut().filter(|fields| fields.get("tables") != Some(&tables)) {
                fields.insert("tables".to_string(), tables);
                Self::lay(&one, &payload)?;
                done.push(one);
            }
        }
        Ok(done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Map, json};

    fn folder(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("lan-map-snapshots-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&root));
        root
    }

    fn taken(at: &str) -> Snapshot {
        let tables = json!({"ip/arp": [{"address": "192.168.88.2"}]});
        Snapshot::new(at, tables.as_object().unwrap().clone(), Map::new())
    }

    #[test]
    fn the_latest_steps_aside_and_a_copy_goes_onto_the_shelf() {
        let root = folder("write");
        let snapshots = Snapshots::new(root.join("snapshot.json"));
        snapshots.write(&taken("2026-09-20T08:25:23+00:00")).unwrap();
        snapshots.write(&taken("2026-09-20T09:25:23+00:00")).unwrap();
        assert_eq!(Snapshots::read(snapshots.latest()).unwrap().taken(), "2026-09-20T09:25:23+00:00");
        assert_eq!(Snapshots::read(&snapshots.before()).unwrap().taken(), "2026-09-20T08:25:23+00:00");
        let names: Vec<String> =
            snapshots.kept().iter().map(|path| path.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["2026-09-20T08-25-23+00-00.json", "2026-09-20T09-25-23+00-00.json"]);
        assert_eq!(snapshots.stored().len(), 4);
        let text = fs::read_to_string(snapshots.latest()).unwrap();
        assert!(
            text.starts_with("{\n \"taken\": \"2026-09-20T09:25:23+00:00\",\n \"tables\": {\n  \"ip/arp\": [\n   {\n"),
            "{text}"
        );
        assert!(text.ends_with("\"missing\": {}\n}\n"), "{text}");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_shelf_keeps_the_last_twelve() {
        let root = folder("keep");
        let snapshots = Snapshots::new(root.join("snapshot.json"));
        for hour in 0..15 {
            snapshots.write(&taken(&format!("2026-09-20T{hour:02}:00:00+00:00"))).unwrap();
        }
        let kept = snapshots.kept();
        assert_eq!(kept.len(), Snapshots::KEEP);
        assert!(kept[0].ends_with("2026-09-20T03-00-00+00-00.json"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_old_snapshot_is_scrubbed_of_its_secrets_once() {
        let root = folder("scrub");
        fs::create_dir_all(&root).unwrap();
        let snapshots = Snapshots::new(root.join("snapshot.json"));
        let old = json!({"taken": "2026-09-20T08:25:23+00:00", "tables": {"interface/wireguard/peers": [{"name": "phone", "private-key": "k"}]}, "missing": {}});
        fs::write(snapshots.latest(), old.to_string()).unwrap();
        assert_eq!(snapshots.scrub().unwrap(), [snapshots.latest().to_path_buf()]);
        assert!(!fs::read_to_string(snapshots.latest()).unwrap().contains("private-key"));
        assert!(snapshots.scrub().unwrap().is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_missing_snapshot_and_a_broken_one_are_two_answers() {
        let root = folder("read");
        fs::create_dir_all(&root).unwrap();
        assert!(
            matches!(Snapshots::read(&root.join("none.json")), Err(StoreError::Io(error)) if error.kind() == io::ErrorKind::NotFound)
        );
        fs::write(root.join("broken.json"), "{").unwrap();
        assert!(matches!(Snapshots::read(&root.join("broken.json")), Err(StoreError::Book(_))));
        fs::remove_dir_all(root).unwrap();
    }
}
