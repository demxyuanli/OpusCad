//! Workspace tab storage and persistence codecs for the document store.

use std::path::{Path, PathBuf};

use harness_agent::session_db::{self, ACTIVE_SCOPE};
use harness_cad::{CadDocument, ProjectFile};
use serde::{Deserialize, Serialize};

use super::{DocumentTabInfo, DocumentWorkspace};

const WORKSPACE_FORMAT: &str = "opuscad-document-workspace";
const LEGACY_WORKSPACE_FORMAT: &str = "3dexplorer-document-workspace";
const WORKSPACE_VERSION: u32 = 1;
const CHECKPOINT_FORMAT: &str = "opuscad-checkpoint";
const LEGACY_CHECKPOINT_FORMAT: &str = "3dexplorer-checkpoint";
const CHECKPOINT_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct SavedTab {
    id: u64,
    title: String,
    document: Option<ProjectFile>,
    #[serde(default)]
    document_id: Option<String>,
    #[serde(default)]
    revision_id: u64,
    #[serde(default)]
    dirty: bool,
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
    pub(super) sessions_dir: PathBuf,
    pub(super) import_root: PathBuf,
}

#[derive(Clone)]
pub(super) struct TabSlot {
    pub(super) id: u64,
    pub(super) title: String,
    pub(super) current: Option<CadDocument>,
    pub(super) undo: Vec<CadDocument>,
    pub(super) redo: Vec<CadDocument>,
    pub(super) dirty: bool,
}

#[derive(Clone)]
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
            dirty: false,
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
                document_id: tab
                    .current
                    .as_ref()
                    .map(|document| document.document_id().to_string())
                    .unwrap_or_default(),
                revision_id: tab
                    .current
                    .as_ref()
                    .map(|document| document.revision_id())
                    .unwrap_or(0),
                dirty: tab.dirty,
            })
            .collect();
        DocumentWorkspace { active_id, tabs }
    }
}

fn checkpoint_number(id: &str) -> Option<u32> {
    let upper = id.to_ascii_uppercase();
    upper.strip_prefix("CP-")?.parse::<u32>().ok()
}

pub(super) fn restore_latest_checkpoint(
    sessions_dir: &Path,
    import_root: &Path,
) -> Option<Workspace> {
    let rows = session_db::list_stored_checkpoints(sessions_dir, ACTIVE_SCOPE).ok()?;
    let mut candidates: Vec<(u32, String, String)> = Vec::new();
    for record in rows {
        if record.status != session_db::CHECKPOINT_STATUS_SAVED {
            continue;
        }
        let Some(number) = checkpoint_number(&record.id) else {
            continue;
        };
        candidates.push((number, record.tab_id, record.payload));
    }
    candidates.sort_by(|left, right| right.0.cmp(&left.0));
    for (number, tab_id, payload) in candidates {
        if let Some(workspace) = restore_checkpoint_payload(number, &tab_id, &payload, import_root) {
            return Some(workspace);
        }
    }
    None
}

pub(super) fn restore_checkpoint_payload(
    number: u32,
    tab_id: &str,
    text: &str,
    import_root: &Path,
) -> Option<Workspace> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let format = value.get("format").and_then(|item| item.as_str());
    if format != Some(CHECKPOINT_FORMAT) && format != Some(LEGACY_CHECKPOINT_FORMAT) {
        return None;
    }
    let version = value
        .get("version")
        .and_then(|item| item.as_u64())
        .unwrap_or(1);
    if version > CHECKPOINT_VERSION as u64 {
        return None;
    }
    let document_value = value.get("document")?.clone();
    if document_value.is_null() {
        return None;
    }
    let project: ProjectFile = serde_json::from_value(document_value).ok()?;
    let mut document = CadDocument::from_project(project, Some(import_root)).ok()?;
    let document_id = value
        .get("document_id")
        .and_then(|item| item.as_str())
        .map(|item| item.to_string());
    let revision_id = value
        .get("revision_id")
        .and_then(|item| item.as_u64())
        .unwrap_or(0);
    document.set_identity(document_id, revision_id);
    let build = document.to_build().ok()?;
    if !build.verification.passed {
        return None;
    }
    let restored_tab_id = tab_id.trim().parse::<u64>().unwrap_or(1).max(1);
    Some(Workspace {
        tabs: vec![TabSlot {
            id: restored_tab_id,
            title: format!("Restored CP-{number:02}"),
            current: Some(document),
            undo: Vec::new(),
            redo: Vec::new(),
            dirty: true,
        }],
        active: 0,
        next_id: restored_tab_id + 1,
    })
}

pub(super) fn restore_workspace(storage: &WorkspaceStorage) -> Result<Option<Workspace>, String> {
    match session_db::load_active_workspace(&storage.sessions_dir)? {
        Some(text) => parse_workspace(&text, &storage.import_root),
        None => Ok(None),
    }
}

pub(super) fn parse_workspace(text: &str, import_root: &Path) -> Result<Option<Workspace>, String> {
    let saved: SavedWorkspace = serde_json::from_str(text)
        .map_err(|err| format!("invalid workspace file: {err}"))?;
    if saved.format != WORKSPACE_FORMAT && saved.format != LEGACY_WORKSPACE_FORMAT {
        return Err(format!("unsupported workspace format: {}", saved.format));
    }
    if saved.version > WORKSPACE_VERSION {
        return Err(format!("unsupported workspace version: {}", saved.version));
    }
    let mut tabs = Vec::new();
    for tab in saved.tabs {
        let current = match tab.document {
            Some(project) => match CadDocument::from_project(project, Some(import_root)) {
                Ok(mut document) => {
                    document.set_identity(tab.document_id, tab.revision_id);
                    match document.to_build() {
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
                    }
                }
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
            dirty: tab.dirty,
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
                document_id: tab
                    .current
                    .as_ref()
                    .map(|document| document.document_id().to_string()),
                revision_id: tab
                    .current
                    .as_ref()
                    .map(|document| document.revision_id())
                    .unwrap_or(0),
                dirty: tab.dirty,
            })
            .collect(),
    }
}

pub(super) fn persist_workspace(
    storage: &WorkspaceStorage,
    saved: &SavedWorkspace,
) -> Result<(), String> {
    let text = serde_json::to_string_pretty(saved)
        .map_err(|err| format!("failed to encode workspace snapshot: {err}"))?;
    session_db::save_active_workspace(&storage.sessions_dir, &text)
}
