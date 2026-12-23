//! Shared multi-tab CAD document store with per-tab feature history and undo/redo stacks.

mod store;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use harness_cad::{CadBuild, CadDocument, DocumentHistory, ProjectInfo};
use serde::Serialize;

use store::{
    parse_workspace, persist_workspace, restore_latest_checkpoint, restore_workspace, saved_from,
    TabSlot, Workspace, WorkspaceStorage,
};

const MAX_UNDO_DEPTH: usize = 64;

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
    pub fn load_or_new(sessions_dir: PathBuf, import_root: PathBuf) -> Self {
        let storage = WorkspaceStorage {
            sessions_dir,
            import_root,
        };
        let mut seeded = false;
        let workspace = match restore_workspace(&storage) {
            Ok(Some(workspace)) => workspace,
            Ok(None) => {
                let fallback =
                    restore_latest_checkpoint(&storage.sessions_dir, &storage.import_root);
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

    /// Reload the workspace from the session database, returning the active document.
    pub fn reload_workspace(&self) -> Result<Option<CadDocument>, String> {
        let storage = self
            .storage
            .as_ref()
            .ok_or_else(|| "document workspace storage is unavailable".to_string())?;
        let mut seeded = false;
        let workspace = match restore_workspace(storage)? {
            Some(workspace) => workspace,
            None => match restore_latest_checkpoint(&storage.sessions_dir, &storage.import_root) {
                Some(workspace) => {
                    seeded = true;
                    workspace
                }
                None => Workspace::new(),
            },
        };
        let active = workspace
            .tabs
            .get(workspace.active)
            .and_then(|tab| tab.current.clone());
        {
            let mut guard = self.lock()?;
            *guard = workspace;
        }
        self.clear_checkpoints()?;
        if seeded {
            self.persist();
        }
        Ok(active)
    }

    /// Persist the current tabs, titles, and documents for restart recovery.
    fn persist(&self) {
        let Some(storage) = self.storage.as_ref() else {
            return;
        };
        let saved = match self.inner.lock() {
            Ok(workspace) => saved_from(&workspace),
            Err(_) => return,
        };
        if let Err(err) = persist_workspace(storage, &saved) {
            eprintln!("failed to persist document workspace: {err}");
        }
    }

    /// Serialize the current tabs, titles, active tab, and documents as workspace JSON.
    pub fn snapshot_workspace_json(&self) -> Result<String, String> {
        let workspace = self.lock()?;
        let saved = saved_from(&workspace);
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
        let restored = parse_workspace(text, &import_root)?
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
        let document = tab.current.as_ref();
        let features = document
            .map(|document| document.history_entries())
            .unwrap_or_default();
        let parameters = document
            .map(|document| document.parameter_infos())
            .unwrap_or_default();
        let bindings = document
            .map(|document| document.bindings().to_vec())
            .unwrap_or_default();
        Ok(DocumentHistory {
            can_undo: !tab.undo.is_empty(),
            can_redo: !tab.redo.is_empty(),
            features,
            parameters,
            bindings,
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

pub type SharedDocumentState = Arc<DocumentState>;
