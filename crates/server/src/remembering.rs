//! The names the router gave before: read at start, added to by every snapshot and by the rounds that look into the router's DNS cache,
//! and read by every picture of the map.

use files::log::Log;
use files::{Locked, MemoryFile, Snapshots, StoreError};
use rules::Snapshot;
use rules::memory::Memory;
use serde_json::Value;
use std::sync::Arc;

/// One reading of the router's DNS cache: its rows, and when they were read (ISO, as the memory keeps its times).
pub type Reading<'a> = (&'a [Value], &'a str);

/// The memory, and its file. The memory is replaced whole, never changed in place: the writers take turns under `writing`, and a reader
/// only ever takes the current one, so a page waits for no disk.
pub struct Remembering {
    current: Locked<Arc<Memory>>,
    writing: Locked<()>,
    file: MemoryFile,
}

impl Remembering {
    /// The memory as it lies on disk. A file that cannot be read is set aside rather than written over: it may be the only copy of two
    /// weeks of names, and a person may want to look at why it broke.
    pub fn recall(file: MemoryFile) -> Self {
        let memory = file.read().unwrap_or_else(|error| {
            Log::warning(format!("the memory of names could not be read ({error}); set aside as {}", file.aside().display()));
            if let Err(error) = file.set_aside() {
                // The broken file then stays where it lies, and the next names written replace it: the warning above named it.
                Log::warning(format!("the unreadable memory of names was not set aside: {error}"));
            }
            Memory::default()
        });
        Self { current: Locked::new(Arc::new(memory)), writing: Locked::new(()), file }
    }

    /// The memory as it stands.
    pub fn memory(&self) -> Arc<Memory> {
        self.current.with(|memory| Arc::clone(memory))
    }

    /// Readings of the router's DNS cache into the memory at once, the names nobody has seen for two weeks before `now` forgotten, and the
    /// whole written down. How many addresses are new to it. A memory that could not be written is not taken up either.
    pub fn remember(&self, readings: &[Reading<'_>], now: f64) -> Result<usize, StoreError> {
        self.writing.with(|()| {
            let known = self.memory();
            let mut memory = (*known).clone();
            for (rows, seen) in readings {
                memory = memory.learned(rows.iter(), seen);
            }
            let memory = memory.forgotten(now);
            self.file.write(&memory)?;
            let new = memory.names().keys().filter(|address| !known.names().contains_key(*address)).count();
            self.current.with(|current| *current = Arc::new(memory));
            Ok(new)
        })
    }

    /// Whatever the stored snapshots saw, into the memory, oldest first; how many names it then holds.
    ///
    /// Run at start: the shelf holds hours of the router's answers, and a memory begun from them has something to say at once rather than
    /// in a week. Reading them again on the next start changes nothing that is fresher.
    pub fn remember_stored(&self, snapshots: &Snapshots, now: f64) -> Result<usize, StoreError> {
        let mut stored: Vec<Snapshot> = Vec::new();
        for path in snapshots.stored() {
            match Snapshots::read(&path) {
                Ok(snapshot) => stored.push(snapshot),
                Err(error) => {
                    Log::warning(format!("a stored snapshot could not be read for names: {} ({error})", path.display()))
                }
            }
        }
        stored.sort_by(|one, other| one.taken().cmp(other.taken()));
        let readings: Vec<Reading<'_>> = stored.iter().map(|snapshot| (Self::cache(snapshot), snapshot.taken())).collect();
        self.remember(&readings, now)?;
        Ok(self.memory().names().len())
    }

    /// A snapshot's reading of the DNS cache. A snapshot without that table saw no names: an older one, or one the router refused it to.
    pub fn cache(snapshot: &Snapshot) -> &[Value] {
        snapshot.table(Memory::CACHE).and_then(Value::as_array).map_or(&[], Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::Iso;
    use serde_json::{Map, json};
    use std::fs;
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("lan-map-remembering-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&root));
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn snapshot(taken: &str, cache: Value) -> Snapshot {
        let mut tables = Map::new();
        tables.insert(Memory::CACHE.to_string(), cache);
        Snapshot::new(taken, tables, Map::new())
    }

    fn row(name: &str, address: &str) -> Value {
        json!({"name": name, "data": address, "type": "A"})
    }

    #[test]
    fn the_stored_snapshots_seed_the_memory_and_the_newest_wins() {
        let root = folder("stored");
        let shelf = Snapshots::new(root.join("snapshot.json"));
        shelf.write(&snapshot("2026-10-01T10:00:00+00:00", json!([row("old.example", "203.0.113.5")]))).unwrap();
        shelf.write(&snapshot("2026-10-01T11:00:00+00:00", json!([row("new.example", "203.0.113.5")]))).unwrap();
        let remembering = Remembering::recall(MemoryFile::new(&root));
        let now = Iso::read("2026-10-02T00:00:00+00:00").unwrap();
        assert_eq!(remembering.remember_stored(&shelf, now).unwrap(), 1);
        assert_eq!(remembering.memory().name("203.0.113.5"), Some("new.example"));
        assert_eq!(Remembering::recall(MemoryFile::new(&root)).memory().name("203.0.113.5"), Some("new.example"));
        drop(fs::remove_dir_all(&root));
    }

    #[test]
    fn a_reading_counts_the_addresses_new_to_the_memory() {
        let root = folder("new");
        let remembering = Remembering::recall(MemoryFile::new(&root));
        let now = Iso::read("2026-10-02T00:00:00+00:00").unwrap();
        let rows = [row("a.example", "203.0.113.1"), row("b.example", "203.0.113.2")];
        assert_eq!(remembering.remember(&[(&rows, "2026-10-01T10:00:00+00:00")], now).unwrap(), 2);
        assert_eq!(remembering.remember(&[(&rows[..1], "2026-10-01T11:00:00+00:00")], now).unwrap(), 0);
        drop(fs::remove_dir_all(&root));
    }

    #[test]
    fn an_unreadable_memory_is_set_aside_and_begun_anew() {
        let root = folder("broken");
        fs::write(root.join(MemoryFile::FILE), "{not json").unwrap();
        let remembering = Remembering::recall(MemoryFile::new(&root));
        assert!(remembering.memory().names().is_empty());
        assert_eq!(fs::read_to_string(MemoryFile::new(&root).aside()).unwrap(), "{not json");
        drop(fs::remove_dir_all(&root));
    }
}
