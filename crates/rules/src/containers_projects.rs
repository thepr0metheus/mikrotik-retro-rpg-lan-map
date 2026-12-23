//! The compose projects of a snapshot: the folders beside the map's that hold a compose file, and the containers compose started.

use super::{Container, PosixPath};
use crate::value_text::ValueText;
use crate::values::Truth;
use serde_json::{Map, Value, json};

/// How much of a project runs. Codes: the words for the idle ones are `containers.idle.<code>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectState {
    /// A folder with a compose file and no containers: present, never started.
    NotStarted,
    /// Every container of it runs.
    Running,
    /// Some do.
    Partly,
    /// None does.
    Stopped,
}

impl ProjectState {
    /// The code, as the answers and the dictionaries know it.
    pub fn code(self) -> &'static str {
        match self {
            Self::NotStarted => "not-started",
            Self::Running => "running",
            Self::Partly => "partly",
            Self::Stopped => "stopped",
        }
    }

    /// Present and not running: what is told apart, as there already and idle.
    pub fn idle(self) -> bool {
        matches!(self, Self::Stopped | Self::NotStarted)
    }
}

/// A compose project as the map tells it: its folder, its containers, and how many of them run. The fields are values as the snapshot
/// wrote them, so that the answer echoes them unchanged.
#[derive(Debug, Clone, PartialEq)]
pub struct Project<'a> {
    /// Its name: compose's label on its containers, or its folder's name while none was started.
    pub project: Value,
    /// Its folder: beside the map's, or where compose's label says.
    pub folder: Value,
    /// Its compose file's name; "" when the folder is not among those beside the map's.
    pub compose: Value,
    /// Its containers.
    pub containers: Vec<&'a Container>,
}

impl<'a> Project<'a> {
    /// Every compose project of a snapshot, by name. A folder with a compose file but no containers is a project too — present, never
    /// started. A container is matched to a folder by compose's own label, or by project name when the label is missing.
    pub(super) fn all(payload: &Map<String, Value>, containers: &[&'a Container]) -> Vec<Self> {
        let apps = payload.get("apps").cloned().unwrap_or_else(|| json!(""));
        let mut found: Vec<(Value, Self)> = Vec::new();
        for one in payload.get("folders").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_object) {
            let folder = one.get("folder").cloned().unwrap_or(Value::Null);
            let shown = if Truth::of(&apps) {
                json!(format!("{}/{}", ValueText::of(&apps), ValueText::of(&folder)))
            } else {
                folder.clone()
            };
            let compose = one.get("compose").cloned().unwrap_or(Value::Null);
            let entry = Self { project: folder.clone(), folder: shown, compose, containers: Vec::new() };
            match found.iter_mut().find(|(key, _)| *key == folder) {
                Some(slot) => slot.1 = entry,
                None => found.push((folder, entry)),
            }
        }
        for &container in containers {
            let Some(project) = container.get("project").filter(|project| Truth::of(project)) else {
                continue;
            };
            let key = match container.get("folder").filter(|folder| Truth::of(folder)) {
                Some(folder) => json!(PosixPath::name(&ValueText::of(folder))),
                None => project.clone(),
            };
            let at = found.iter().position(|(have, _)| *have == key).unwrap_or_else(|| {
                let folder = container.get("folder").cloned().unwrap_or_else(|| json!(""));
                found.push((key, Self { project: project.clone(), folder, compose: json!(""), containers: Vec::new() }));
                found.len() - 1
            });
            if let Some((_, entry)) = found.get_mut(at) {
                entry.project = project.clone();
                entry.containers.push(container);
            }
        }
        let mut projects: Vec<Self> = found.into_iter().map(|(_, entry)| entry).collect();
        projects.sort_by_key(|entry| ValueText::of(&entry.project).to_lowercase());
        projects
    }

    /// How many of its containers run.
    pub fn running(&self) -> usize {
        self.containers.iter().filter(|one| one.get("state").is_some_and(|state| state == "running")).count()
    }

    /// How much of it runs.
    pub fn state(&self) -> ProjectState {
        match self.running() {
            _ if self.containers.is_empty() => ProjectState::NotStarted,
            all if all == self.containers.len() => ProjectState::Running,
            0 => ProjectState::Stopped,
            _ => ProjectState::Partly,
        }
    }

    /// The project as /api/containers tells it, each container as `told` tells it.
    pub fn payload(&self, told: &dyn Fn(&Container) -> Value) -> Value {
        let containers: Vec<Value> = self.containers.iter().map(|one| told(one)).collect();
        json!({"project": self.project, "folder": self.folder, "compose": self.compose, "containers": containers,
               "running": self.running(), "state": self.state().code()})
    }
}
