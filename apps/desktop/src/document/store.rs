//! Workspace tab storage and persistence codecs for the document store.

use std::fs;
use std::path::{Path, PathBuf};

use harness_cad::{CadDocument, ProjectFile};
use serde::{Deserialize, Serialize};

use super::{DocumentTabInfo, DocumentWorkspace};

const WORKSPACE_FORMAT: &str = "3dexplorer-document-workspace";
const WORKSPACE_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct SavedTab {
    id: u64,
    title: String,
    document: Option<ProjectFile>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct SavedWorkspace {
    format: String,
    version: u32,
    active_id: u64,
    next_id: u64,
    tabs: Vec<SavedTab>,
}

pub(super) struct WorkspaceStorage {
    pub(super) path: PathBuf,
    pub(super) import_root: PathBuf,
}

pub(super) struct TabSlot {
    pub(super) id: u64,
    pub(super) title: String,
    pub(super) current: Option<CadDocument>,
    pub(super) undo: Vec<CadDocument>,
    pub(super) redo: Vec<CadDocument>,
}

pub(super) struct Workspace {
    pub(super) tabs: Vec<TabSlot>,
    pub(super) active: usize,
    pub(super) next_id: u64,
}

impl Workspace {
    pub(super) fn new() -> Self {
        let mut workspace = Self {
            tabs: Vec::new(),
            active: 0,
            next_id: 1,
        };
        let id = workspace.take_id();
        workspace.tabs.push(TabSlot {
            id,
            title: format!("Document {id}"),
            current: None,
            undo: Vec::new(),
            redo: Vec::new(),
        });
        workspace
    }

    pub(super) fn take_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub(super) fn active_tab(&self) -> Result<&TabSlot, String> {
        self.tabs
            .get(self.active)
            .ok_or_else(|| "no active document tab".to_string())
    }

    pub(super) fn active_tab_mut(&mut self) -> Result<&mut TabSlot, String> {
        let index = self.active;
        self.tabs
            .get_mut(index)
            .ok_or_else(|| "no active document tab".to_string())
    }

    pub(super) fn find_index(&self, id: u64) -> Result<usize, String> {
        self.tabs
            .iter()
            .position(|tab| tab.id == id)
            .ok_or_else(|| format!("document tab {id} not found"))
    }

    pub(super) fn info(&self) -> DocumentWorkspace {
        let active_id = self
            .tabs
            .get(self.active)
            .map(|tab| tab.id)
            .unwrap_or_default();
        let tabs = self
            .tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| DocumentTabInfo {
                id: tab.id,
                title: tab.title.clone(),
                active: index == self.active,
                has_document: tab.current.is_some(),
                feature_count: tab
                    .current
                    .as_ref()
                    .map(|document| document.history_entries().len())
                    .unwrap_or(0),
                can_undo: !tab.undo.is_empty(),
                can_redo: !tab.redo.is_empty(),
            })
            .collect();
        DocumentWorkspace { active_id, tabs }
    }
}

pub(super) fn restore_latest_checkpoint(checkpoint_dir: &Path, import_root: &Path) -> Option<Workspace> {
    let entries = fs::read_dir(checkpoint_dir).ok()?;
    let mut candidates: Vec<(u32, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        let Some(stem) = name
            .strip_prefix("CP-")
            .and_then(|rest| rest.strip_suffix(".json"))
        else {
            continue;
        };
        let Ok(number) = stem.parse::<u32>() else {
            continue;
        };
        candidates.push((number, path));
    }
    candidates.sort_by(|left, right| right.0.cmp(&left.0));
    for (number, path) in candidates {
        let Some(workspace) = restore_checkpoint_file(number, &path, import_root) else {
            continue;
        };
        return Some(workspace);
    }
    None
}

pub(super) fn restore_checkpoint_file(
    number: u32,
    path: &Path,
    import_root: &Path,
) -> Option<Workspace> {
    let text = fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    if value.get("format").and_then(|item| item.as_str()) != Some("3dexplorer-checkpoint") {
        return None;
    }
    let document_value = value.get("document")?.clone();
    if document_value.is_null() {
        return None;
    }
    let project: ProjectFile = serde_json::from_value(document_value).ok()?;
    let document = CadDocument::from_project(project, Some(import_root)).ok()?;
    let build = document.to_build().ok()?;
    if !build.verification.passed {
        return None;
    }
    Some(Workspace {
        tabs: vec![TabSlot {
            id: 1,
            title: format!("Restored CP-{number:02}"),
            current: Some(document),
            undo: Vec::new(),
            redo: Vec::new(),
        }],
        active: 0,
        next_id: 2,
    })
}

pub(super) fn restore_workspace(storage: &WorkspaceStorage) -> Result<Option<Workspace>, String> {
    if !storage.path.is_file() {
        return Ok(None);
    }
    let text = fs::read_to_string(&storage.path)
        .map_err(|err| format!("failed to read workspace file: {err}"))?;
    parse_workspace(&text, &storage.import_root)
}

pub(super) fn parse_workspace(text: &str, import_root: &Path) -> Result<Option<Workspace>, String> {
    let saved: SavedWorkspace = serde_json::from_str(text)
        .map_err(|err| format!("invalid workspace file: {err}"))?;
    if saved.format != WORKSPACE_FORMAT {
        return Err(format!("unsupported workspace format: {}", saved.format));
    }
    if saved.version > WORKSPACE_VERSION {
        return Err(format!("unsupported workspace version: {}", saved.version));
    }
    let mut tabs = Vec::new();
    for tab in saved.tabs {
        let current = match tab.document {
            Some(project) => match CadDocument::from_project(project, Some(import_root)) {
                Ok(document) => match document.to_build() {
                    Ok(build) if build.verification.passed => Some(document),
                    Ok(build) => {
                        eprintln!(
                            "skipped restored tab {}: {}",
                            tab.title,
                            build.verification.summary()
                        );
                        None
                    }
                    Err(err) => {
                        eprintln!("failed to build restored tab {}: {err}", tab.title);
                        None
                    }
                },
                Err(err) => {
                    eprintln!("failed to replay restored tab {}: {err}", tab.title);
                    None
                }
            },
            None => None,
        };
        tabs.push(TabSlot {
            id: tab.id,
            title: tab.title,
            current,
            undo: Vec::new(),
            redo: Vec::new(),
        });
    }
    if tabs.is_empty() {
        return Ok(None);
    }
    let active = tabs
        .iter()
        .position(|tab| tab.id == saved.active_id)
        .unwrap_or(0);
    let max_id = tabs.iter().map(|tab| tab.id).max().unwrap_or(0);
    let next_id = saved.next_id.max(max_id + 1);
    Ok(Some(Workspace {
        tabs,
        active,
        next_id,
    }))
}

pub(super) fn saved_from(workspace: &Workspace) -> SavedWorkspace {
    let active_id = workspace
        .tabs
        .get(workspace.active)
        .map(|tab| tab.id)
        .unwrap_or_default();
    SavedWorkspace {
        format: WORKSPACE_FORMAT.to_string(),
        version: WORKSPACE_VERSION,
        active_id,
        next_id: workspace.next_id,
        tabs: workspace
            .tabs
            .iter()
            .map(|tab| SavedTab {
                id: tab.id,
                title: tab.title.clone(),
                document: tab.current.as_ref().map(|document| document.to_project()),
            })
            .collect(),
    }
}

pub(super) fn write_workspace_file(path: &Path, saved: &SavedWorkspace) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create workspace directory: {err}"))?;
    }
    let text = serde_json::to_string_pretty(saved)
        .map_err(|err| format!("failed to encode workspace file: {err}"))?;
    fs::write(path, text).map_err(|err| format!("failed to write workspace file: {err}"))
}
