//! Shared multi-tab CAD document store with per-tab feature history and undo/redo stacks.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use harness_cad::{CadBuild, CadDocument, DocumentHistory, ProjectFile, ProjectInfo};
use serde::{Deserialize, Serialize};

const MAX_UNDO_DEPTH: usize = 64;
const WORKSPACE_FORMAT: &str = "3dexplorer-document-workspace";
const WORKSPACE_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct SavedTab {
    id: u64,
    title: String,
    document: Option<ProjectFile>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct SavedWorkspace {
    format: String,
    version: u32,
    active_id: u64,
    next_id: u64,
    tabs: Vec<SavedTab>,
}

struct WorkspaceStorage {
    path: PathBuf,
    import_root: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryDirection {
    Undo,
    Redo,
}

#[derive(Clone, Debug, Serialize)]
pub struct DocumentTabInfo {
    pub id: u64,
    pub title: String,
    pub active: bool,
    pub has_document: bool,
    pub feature_count: usize,
    pub can_undo: bool,
    pub can_redo: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct DocumentWorkspace {
    pub active_id: u64,
    pub tabs: Vec<DocumentTabInfo>,
}

impl Default for DocumentWorkspace {
    fn default() -> Self {
        Self {
            active_id: 0,
            tabs: Vec::new(),
        }
    }
}

struct TabSlot {
    id: u64,
    title: String,
    current: Option<CadDocument>,
    undo: Vec<CadDocument>,
    redo: Vec<CadDocument>,
}

struct Workspace {
    tabs: Vec<TabSlot>,
    active: usize,
    next_id: u64,
}

impl Workspace {
    fn new() -> Self {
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

    fn take_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn active_tab(&self) -> Result<&TabSlot, String> {
        self.tabs
            .get(self.active)
            .ok_or_else(|| "no active document tab".to_string())
    }

    fn active_tab_mut(&mut self) -> Result<&mut TabSlot, String> {
        let index = self.active;
        self.tabs
            .get_mut(index)
            .ok_or_else(|| "no active document tab".to_string())
    }

    fn find_index(&self, id: u64) -> Result<usize, String> {
        self.tabs
            .iter()
            .position(|tab| tab.id == id)
            .ok_or_else(|| format!("document tab {id} not found"))
    }

    fn info(&self) -> DocumentWorkspace {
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

pub struct DocumentState {
    inner: Mutex<Workspace>,
    checkpoints: Mutex<HashMap<String, Option<CadDocument>>>,
    storage: Option<WorkspaceStorage>,
}

/// A parsed and replayed workspace snapshot waiting to be installed atomically.
pub struct PreparedWorkspace(Workspace);

impl DocumentState {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Workspace::new()),
            checkpoints: Mutex::new(HashMap::new()),
            storage: None,
        }
    }

    /// Create the document store and restore the saved workspace when present.
    pub fn load_or_new(path: PathBuf, import_root: PathBuf) -> Self {
        let storage = WorkspaceStorage { path, import_root };
        let mut seeded = false;
        let workspace = match Self::restore_workspace(&storage) {
            Ok(Some(workspace)) => workspace,
            Ok(None) => {
                let checkpoint_dir = storage
                    .path
                    .parent()
                    .map(|dir| dir.join("checkpoints"));
                let fallback = checkpoint_dir
                    .as_deref()
                    .and_then(|dir| Self::restore_latest_checkpoint(dir, &storage.import_root));
                match fallback {
                    Some(workspace) => {
                        seeded = true;
                        workspace
                    }
                    None => Workspace::new(),
                }
            }
            Err(err) => {
                eprintln!("failed to restore document workspace: {err}");
                Workspace::new()
            }
        };
        let state = Self {
            inner: Mutex::new(workspace),
            checkpoints: Mutex::new(HashMap::new()),
            storage: Some(storage),
        };
        if seeded {
            state.persist();
        }
        state
    }

    fn restore_latest_checkpoint(checkpoint_dir: &Path, import_root: &Path) -> Option<Workspace> {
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
            let Some(workspace) = Self::restore_checkpoint_file(number, &path, import_root) else {
                continue;
            };
            return Some(workspace);
        }
        None
    }

    fn restore_checkpoint_file(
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

    fn restore_workspace(storage: &WorkspaceStorage) -> Result<Option<Workspace>, String> {
        if !storage.path.is_file() {
            return Ok(None);
        }
        let text = fs::read_to_string(&storage.path)
            .map_err(|err| format!("failed to read workspace file: {err}"))?;
        Self::parse_workspace(&text, &storage.import_root)
    }

    fn parse_workspace(text: &str, import_root: &Path) -> Result<Option<Workspace>, String> {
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

    fn saved_from(workspace: &Workspace) -> SavedWorkspace {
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

    /// Persist the current tabs, titles, and documents for restart recovery.
    fn persist(&self) {
        let Some(storage) = self.storage.as_ref() else {
            return;
        };
        let saved = match self.inner.lock() {
            Ok(workspace) => Self::saved_from(&workspace),
            Err(_) => return,
        };
        if let Err(err) = write_workspace_file(&storage.path, &saved) {
            eprintln!("failed to persist document workspace: {err}");
        }
    }

    /// Serialize the current tabs, titles, active tab, and documents as workspace JSON.
    pub fn snapshot_workspace_json(&self) -> Result<String, String> {
        let workspace = self.lock()?;
        let saved = Self::saved_from(&workspace);
        serde_json::to_string_pretty(&saved)
            .map_err(|err| format!("failed to encode workspace snapshot: {err}"))
    }

    /// Parse and replay a workspace snapshot without touching the active workspace.
    pub fn prepare_workspace_json(
        &self,
        text: &str,
    ) -> Result<(PreparedWorkspace, Option<CadDocument>), String> {
        let import_root = self
            .storage
            .as_ref()
            .map(|storage| storage.import_root.clone())
            .ok_or_else(|| "document workspace storage is unavailable".to_string())?;
        let restored = Self::parse_workspace(text, &import_root)?
            .ok_or_else(|| "workspace snapshot contains no tabs".to_string())?;
        let active = restored
            .tabs
            .get(restored.active)
            .and_then(|tab| tab.current.clone());
        Ok((PreparedWorkspace(restored), active))
    }

    /// Install a previously prepared workspace snapshot and persist it.
    pub fn commit_workspace(&self, prepared: PreparedWorkspace) -> Result<(), String> {
        {
            let mut workspace = self.lock()?;
            *workspace = prepared.0;
        }
        self.persist();
        Ok(())
    }

    /// Replace the current workspace with a saved snapshot and return its active document.
    pub fn restore_workspace_json(&self, text: &str) -> Result<Option<CadDocument>, String> {
        let (prepared, active) = self.prepare_workspace_json(text)?;
        self.commit_workspace(prepared)?;
        Ok(active)
    }

    pub fn save_checkpoint(&self, id: &str) -> Result<(), String> {
        let document = self.current()?;
        self.set_checkpoint(id, document)
    }

    pub fn set_checkpoint(&self, id: &str, document: Option<CadDocument>) -> Result<(), String> {
        let mut checkpoints = self
            .checkpoints
            .lock()
            .map_err(|_| "checkpoint state lock poisoned".to_string())?;
        checkpoints.insert(id.to_string(), document);
        Ok(())
    }

    /// Drop cached checkpoint documents so later rewinds read the on-disk files.
    pub fn clear_checkpoints(&self) -> Result<(), String> {
        let mut checkpoints = self
            .checkpoints
            .lock()
            .map_err(|_| "checkpoint state lock poisoned".to_string())?;
        checkpoints.clear();
        Ok(())
    }

    pub fn restore_checkpoint(&self, id: &str) -> Result<Option<CadDocument>, String> {
        let snapshot = {
            let checkpoints = self
                .checkpoints
                .lock()
                .map_err(|_| "checkpoint state lock poisoned".to_string())?;
            checkpoints
                .get(id)
                .cloned()
                .ok_or_else(|| format!("checkpoint '{id}' was not saved"))?
        };
        {
            let mut workspace = self.lock()?;
            let tab = workspace.active_tab_mut()?;
            tab.undo.clear();
            tab.redo.clear();
            tab.current = snapshot.clone();
        }
        self.persist();
        Ok(snapshot)
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Workspace>, String> {
        self.inner
            .lock()
            .map_err(|_| "document state lock poisoned".to_string())
    }

    pub fn workspace(&self) -> Result<DocumentWorkspace, String> {
        Ok(self.lock()?.info())
    }

    pub fn current(&self) -> Result<Option<CadDocument>, String> {
        Ok(self.lock()?.active_tab()?.current.clone())
    }

    pub fn history(&self) -> Result<DocumentHistory, String> {
        let workspace = self.lock()?;
        let tab = workspace.active_tab()?;
        let features = tab
            .current
            .as_ref()
            .map(|document| document.history_entries())
            .unwrap_or_default();
        Ok(DocumentHistory {
            can_undo: !tab.undo.is_empty(),
            can_redo: !tab.redo.is_empty(),
            features,
        })
    }

    pub fn create_tab(&self) -> Result<DocumentWorkspace, String> {
        let info = {
            let mut workspace = self.lock()?;
            let id = workspace.take_id();
            workspace.tabs.push(TabSlot {
                id,
                title: format!("Document {id}"),
                current: None,
                undo: Vec::new(),
                redo: Vec::new(),
            });
            workspace.active = workspace.tabs.len() - 1;
            workspace.info()
        };
        self.persist();
        Ok(info)
    }

    /// Activate a tab and return its restored document, if it has one.
    pub fn activate_tab(&self, id: u64) -> Result<Option<CadDocument>, String> {
        let restored = {
            let mut workspace = self.lock()?;
            let index = workspace.find_index(id)?;
            workspace.active = index;
            workspace.active_tab()?.current.clone()
        };
        self.persist();
        Ok(restored)
    }

    /// Close a tab and return the newly active tab's restored document, if it has one.
    pub fn close_tab(&self, id: u64) -> Result<Option<CadDocument>, String> {
        let restored = {
            let mut workspace = self.lock()?;
            let index = workspace.find_index(id)?;
            if workspace.tabs.len() <= 1 {
                return Err("cannot close the last document tab".to_string());
            }
            let was_active = workspace.active == index;
            workspace.tabs.remove(index);
            if was_active {
                workspace.active = index.min(workspace.tabs.len() - 1);
            } else if workspace.active > index {
                workspace.active -= 1;
            }
            workspace.active_tab()?.current.clone()
        };
        self.persist();
        Ok(restored)
    }

    pub fn set_tab_title(&self, title: impl Into<String>) -> Result<(), String> {
        let title = title.into();
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        {
            let mut workspace = self.lock()?;
            workspace.active_tab_mut()?.title = trimmed.to_string();
        }
        self.persist();
        Ok(())
    }

    pub fn save_project(&self, path: &std::path::Path) -> Result<ProjectInfo, String> {
        let info = {
            let mut workspace = self.lock()?;
            let index = workspace.active;
            let document = workspace
                .tabs
                .get(index)
                .and_then(|tab| tab.current.as_ref())
                .ok_or_else(|| "no active CAD document to save".to_string())?;
            let info = document.save_project(path)?;
            if let Some(stem) = path.file_stem().and_then(|value| value.to_str()) {
                if let Some(tab) = workspace.tabs.get_mut(index) {
                    tab.title = stem.to_string();
                }
            }
            info
        };
        self.persist();
        Ok(info)
    }

    pub fn commit(&self, document: CadDocument) -> Result<(), String> {
        {
            let mut workspace = self.lock()?;
            let tab = workspace.active_tab_mut()?;
            let label = document.history_entries().last().map(|entry| entry.label.clone());
            if let Some(previous) = tab.current.replace(document) {
                tab.undo.push(previous);
                if tab.undo.len() > MAX_UNDO_DEPTH {
                    tab.undo.remove(0);
                }
            } else if let Some(label) = label {
                if tab.title.starts_with("Document ") {
                    tab.title = label;
                }
            }
            tab.redo.clear();
        }
        self.persist();
        Ok(())
    }

    fn shift(&self, direction: HistoryDirection) -> Result<CadDocument, String> {
        let next = {
            let mut workspace = self.lock()?;
            let tab = workspace.active_tab_mut()?;
            let next = match direction {
                HistoryDirection::Undo => tab.undo.pop(),
                HistoryDirection::Redo => tab.redo.pop(),
            };
            let Some(next) = next else {
                return Err(match direction {
                    HistoryDirection::Undo => "nothing to undo".to_string(),
                    HistoryDirection::Redo => "nothing to redo".to_string(),
                });
            };
            if let Some(current) = tab.current.replace(next.clone()) {
                match direction {
                    HistoryDirection::Undo => tab.redo.push(current),
                    HistoryDirection::Redo => tab.undo.push(current),
                }
            }
            next
        };
        self.persist();
        Ok(next)
    }

    /// Move one step in history, build and present the restored document, and roll back
    /// the history move if verification or presentation fails.
    pub fn step_with<F>(
        &self,
        direction: HistoryDirection,
        present: F,
    ) -> Result<CadBuild, String>
    where
        F: FnOnce(&CadBuild) -> Result<(), String>,
    {
        let document = self.shift(direction)?;
        let result = (|| {
            let build = document.to_build()?;
            if !build.verification.passed {
                return Err(format!(
                    "geometry verification failed: {}",
                    build.verification.summary()
                ));
            }
            present(&build)?;
            Ok(build)
        })();
        if result.is_err() {
            let opposite = match direction {
                HistoryDirection::Undo => HistoryDirection::Redo,
                HistoryDirection::Redo => HistoryDirection::Undo,
            };
            let _ = self.shift(opposite);
        }
        result
    }
}

impl Default for DocumentState {
    fn default() -> Self {
        Self::new()
    }
}

fn write_workspace_file(path: &Path, saved: &SavedWorkspace) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create workspace directory: {err}"))?;
    }
    let text = serde_json::to_string_pretty(saved)
        .map_err(|err| format!("failed to encode workspace file: {err}"))?;
    fs::write(path, text).map_err(|err| format!("failed to write workspace file: {err}"))
}

pub type SharedDocumentState = Arc<DocumentState>;
