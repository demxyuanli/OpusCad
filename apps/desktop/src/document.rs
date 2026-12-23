//! Shared multi-tab CAD document store with per-tab feature history and undo/redo stacks.

mod evidence;
pub use evidence::evidence_target_from_selection;
pub mod import_state;
mod kernel_worker;
mod store;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use harness_cad::{
    CadBuild, CadDocument, DocumentHistory, EvidenceBundle, ProjectInfo,
    EVIDENCE_SOURCE_STORED,
};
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
    pub document_id: String,
    pub revision_id: u64,
    pub dirty: bool,
}

/// Stable error prefix returned when a mutation was prepared against a stale revision.
pub const STALE_REVISION: &str = "stale_revision";

pub fn stale_revision_message(
    expected: Option<&(String, u64)>,
    current: Option<&(String, u64)>,
) -> String {
    let describe = |identity: Option<&(String, u64)>| match identity {
        Some((id, revision)) => format!("{id}@{revision}"),
        None => "no active document".to_string(),
    };
    format!(
        "{STALE_REVISION}: expected {}, but active revision is {}; re-read the current model and retry",
        describe(expected),
        describe(current)
    )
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
    evidence: Mutex<HashMap<String, EvidenceBundle>>,
    operation: Mutex<()>,
    import: Mutex<import_state::ImportTaskState>,
    kernel_worker: Mutex<Option<harness_cad::worker::KernelWorker>>,
    intent: Mutex<Option<harness_cad::IntentSpec>>,
    storage: Option<WorkspaceStorage>,
}

/// A parsed and replayed workspace snapshot waiting to be installed atomically.
pub struct PreparedWorkspace(Workspace);

impl DocumentState {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Workspace::new()),
            checkpoints: Mutex::new(HashMap::new()),
            evidence: Mutex::new(HashMap::new()),
            operation: Mutex::new(()),
            import: Mutex::new(import_state::ImportTaskState::default()),
            kernel_worker: Mutex::new(None),
            intent: Mutex::new(None),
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
            evidence: Mutex::new(HashMap::new()),
            operation: Mutex::new(()),
            import: Mutex::new(import_state::ImportTaskState::default()),
            kernel_worker: Mutex::new(None),
            intent: Mutex::new(None),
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
        self.clear_evidence_cache();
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
        self.clear_evidence_cache();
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
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        checkpoints.insert(id.to_string(), document);
        Ok(())
    }

    /// Drop cached checkpoint documents so later rewinds read the on-disk files.
    pub fn clear_checkpoints(&self) -> Result<(), String> {
        let mut checkpoints = self
            .checkpoints
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        checkpoints.clear();
        Ok(())
    }

    pub fn restore_checkpoint_with(
        &self,
        id: &str,
        present: impl FnOnce(&Option<CadDocument>) -> Result<(), String>,
    ) -> Result<Option<CadDocument>, String> {
        let snapshot = {
            let checkpoints = self
                .checkpoints
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            checkpoints
                .get(id)
                .cloned()
                .ok_or_else(|| format!("checkpoint '{id}' was not saved"))?
        };
        let backup = self.lock()?.clone();
        let mut restored = snapshot;
        {
            let mut workspace = self.lock()?;
            let current_revision = workspace
                .active_tab()?
                .current
                .as_ref()
                .map(|document| document.revision_id())
                .unwrap_or(0);
            if let Some(document) = restored.as_mut() {
                document.set_identity(None, current_revision.saturating_add(1));
            }
            let tab = workspace.active_tab_mut()?;
            tab.undo.clear();
            tab.redo.clear();
            tab.current = restored.clone();
            tab.dirty = true;
        }
        if let Err(err) = present(&restored) {
            *self.lock()? = backup;
            return Err(err);
        }
        self.persist();
        Ok(restored)
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Workspace>, String> {
        Ok(self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()))
    }

    /// Fail-fast guard for direct UI document mutations. The guard is held
    /// only for the prepare -> verify -> present -> commit transaction window,
    /// never while the agent streams a model response or waits for approval.
    /// A poisoned lock (a holder panicked) is recovered instead of rejecting
    /// every later edit.
    pub fn begin_operation(&self) -> Result<std::sync::MutexGuard<'_, ()>, String> {
        use std::sync::TryLockError;
        match self.operation.try_lock() {
            Ok(guard) => Ok(guard),
            Err(TryLockError::WouldBlock) => Err(
                "another document mutation is in progress; wait for it to finish before editing"
                    .to_string(),
            ),
            Err(TryLockError::Poisoned(poisoned)) => Ok(poisoned.into_inner()),
        }
    }

    /// Blocking guard for agent tool mutations; waits for in-flight UI or
    /// agent transactions (short) and recovers a poisoned lock.
    pub fn lock_operation(&self) -> std::sync::MutexGuard<'_, ()> {
        self.operation
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn workspace(&self) -> Result<DocumentWorkspace, String> {
        Ok(self.lock()?.info())
    }

    pub fn current(&self) -> Result<Option<CadDocument>, String> {
        Ok(self.lock()?.active_tab()?.current.clone())
    }

    /// Identity `(document_id, revision_id)` of the active tab document.
    pub fn active_identity(&self) -> Result<Option<(String, u64)>, String> {
        let workspace = self.lock()?;
        Ok(workspace
            .active_tab()?
            .current
            .as_ref()
            .map(|document| (document.document_id().to_string(), document.revision_id())))
    }

    pub fn active_tab_id(&self) -> Result<u64, String> {
        let workspace = self.lock()?;
        Ok(workspace.active_tab()?.id)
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
                dirty: false,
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
        self.remove_tab_evidence(id);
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
                    tab.dirty = false;
                }
            }
            info
        };
        self.persist();
        Ok(info)
    }

    /// Commit a document, assigning the next monotonic revision automatically.
    pub fn commit(&self, mut document: CadDocument) -> Result<(), String> {
        let mut workspace = self.lock()?;
        let current_revision = workspace
            .active_tab()?
            .current
            .as_ref()
            .map(|current| current.revision_id())
            .unwrap_or(0);
        document.set_identity(None, current_revision.saturating_add(1));
        let label = document.history_entries().last().map(|entry| entry.label.clone());
        let tab = workspace.active_tab_mut()?;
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
        tab.dirty = true;
        drop(workspace);
        self.persist();
        Ok(())
    }

    /// Commit a prepared mutation only if the active revision still equals
    /// `expected_revision` and the candidate carries the next revision.
    pub fn commit_at(&self, document: CadDocument, expected_revision: u64) -> Result<(), String> {
        let mut workspace = self.lock()?;
        let tab = workspace.active_tab_mut()?;
        let current = tab.current.as_ref().map(|current| {
            (current.document_id().to_string(), current.revision_id())
        });
        let current_revision = current.as_ref().map(|(_, rev)| *rev).unwrap_or(0);
        if current_revision != expected_revision {
            return Err(stale_revision_message(
                Some(&(current.as_ref().map(|(id, _)| id.clone()).unwrap_or_default(), expected_revision)),
                current.as_ref(),
            ));
        }
        if document.revision_id() != expected_revision.saturating_add(1) {
            return Err(format!(
                "internal_revision_mismatch: candidate revision {} does not follow expected revision {expected_revision}",
                document.revision_id()
            ));
        }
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
        tab.dirty = true;
        drop(workspace);
        self.persist();
        Ok(())
    }

    /// Clear the active tab back to a blank document without touching the session.
    pub fn clear_active_document(&self) -> Result<DocumentWorkspace, String> {
        let info = {
            let mut workspace = self.lock()?;
            let tab = workspace.active_tab_mut()?;
            tab.current = None;
            tab.undo.clear();
            tab.redo.clear();
            tab.dirty = false;
            workspace.info()
        };
        self.persist();
        Ok(info)
    }

    /// Mark the active tab as saved (used after loading a project file).
    pub fn mark_active_saved(&self) -> Result<(), String> {
        {
            let mut workspace = self.lock()?;
            workspace.active_tab_mut()?.dirty = false;
        }
        self.persist();
        Ok(())
    }

    pub fn clear_active_evidence(&self) {
        if let Ok(workspace) = self.lock() {
            if let Ok(tab) = workspace.active_tab() {
                self.remove_tab_evidence(tab.id);
            }
        }
    }

    /// Unified mutation transaction: prepare the next revision, build and
    /// verify, present to the viewport, then commit. If the commit fails the
    /// previously committed document is re-presented as compensation.
    ///
    /// Callers must hold the operation lock for the whole transaction.
    pub fn commit_transaction<F>(
        &self,
        document: CadDocument,
        present: F,
    ) -> Result<CadBuild, String>
    where
        F: FnMut(&CadBuild) -> Result<(), String>,
    {
        self.commit_transaction_with_source(document, EVIDENCE_SOURCE_STORED, present)
    }

    /// Commit a prepared mutation, tagging its evidence as `stored` (GUI and
    /// agent edits) or `recomputed` (reopened project files).
    pub fn commit_transaction_with_source<F>(
        &self,
        document: CadDocument,
        evidence_source: &str,
        present: F,
    ) -> Result<CadBuild, String>
    where
        F: FnMut(&CadBuild) -> Result<(), String>,
    {
        self.commit_transaction_scoped(document, evidence_source, None, &[], present)
    }

    /// Commit a prepared mutation and attach the selected topology target and
    /// before/after measurements to the persisted evidence bundle for the new
    /// revision.
    pub fn commit_transaction_with_target<F>(
        &self,
        document: CadDocument,
        evidence_source: &str,
        target: harness_cad::EvidenceTarget,
        extra_measurements: &[harness_cad::Measurement],
        present: F,
    ) -> Result<CadBuild, String>
    where
        F: FnMut(&CadBuild) -> Result<(), String>,
    {
        self.commit_transaction_scoped(
            document,
            evidence_source,
            Some(&target),
            extra_measurements,
            present,
        )
    }

    fn commit_transaction_scoped<F>(
        &self,
        mut document: CadDocument,
        evidence_source: &str,
        target: Option<&harness_cad::EvidenceTarget>,
        extra_measurements: &[harness_cad::Measurement],
        mut present: F,
    ) -> Result<CadBuild, String>
    where
        F: FnMut(&CadBuild) -> Result<(), String>,
    {
        let current = self.active_identity()?;
        let tab_id = self.active_tab_id()?;
        let expected_revision = current.as_ref().map(|(_, rev)| *rev).unwrap_or(0);
        let target_revision = expected_revision.saturating_add(1);
        let document_id = current
            .as_ref()
            .map(|(id, _)| id.clone())
            .unwrap_or_else(|| document.document_id().to_string());
        let mut log_ids = harness_agent::logging::current_ids();
        if log_ids.actor.is_empty() {
            log_ids.actor = "system".to_string();
        }
        log_ids = log_ids.for_document(&document_id, target_revision);
        harness_agent::logging::set_current_ids(log_ids.clone());
        log_ids.result = "prepared".to_string();
        harness_agent::logging::emit_event(
            "mutation.prepared",
            &format!("mutation prepared for revision {target_revision}"),
            &log_ids,
        );
        document.set_identity(current.as_ref().map(|(id, _)| id.clone()), target_revision);
        let build = match document.to_build() {
            Ok(build) => build,
            Err(err) => {
                log_ids.result = "failed".to_string();
                harness_agent::logging::emit_event("mutation.failed", &err, &log_ids);
                return Err(err);
            }
        };
        if !build.verification.passed {
            let err = format!(
                "geometry verification failed: {}",
                build.verification.summary()
            );
            log_ids.result = "failed".to_string();
            harness_agent::logging::emit_event("mutation.failed", &err, &log_ids);
            return Err(err);
        }
        let evidence = self.persist_commit_evidence(
            &build,
            tab_id,
            evidence_source,
            target,
            extra_measurements,
        )?;
        if let Err(err) = present(&build) {
            self.discard_evidence(evidence.as_ref());
            log_ids.result = "failed".to_string();
            harness_agent::logging::emit_event(
                "viewport.ack_failed",
                &format!("viewport rejected revision {target_revision}"),
                &log_ids,
            );
            return Err(err);
        }
        let mut ack_ids = log_ids.clone();
        ack_ids.result = "applied".to_string();
        harness_agent::logging::emit_event(
            "viewport.ack",
            &format!("viewport applied revision {target_revision}"),
            &ack_ids,
        );
        if let Err(err) = self.commit_at(document, expected_revision) {
            self.discard_evidence(evidence.as_ref());
            ack_ids.result = "failed".to_string();
            harness_agent::logging::emit_event("mutation.failed", &err, &ack_ids);
            if let Ok(Some(previous)) = self.current() {
                if let Ok(previous_build) = previous.to_build() {
                    let _ = present(&previous_build);
                }
            }
            return Err(err);
        }
        if let Some(bundle) = evidence.as_ref() {
            self.remember_evidence(bundle);
            harness_agent::logging::emit_event(
                "evidence.persisted",
                &format!("evidence stored for revision {target_revision}"),
                &ack_ids,
            );
        }
        let mut committed_ids = ack_ids;
        committed_ids.result = "committed".to_string();
        harness_agent::logging::emit_event(
            "mutation.committed",
            &format!("revision {target_revision} committed"),
            &committed_ids,
        );
        Ok(build)
    }

    /// Move one step in history, bump and present the restored document, and
    /// roll back the history move if verification or presentation fails.
    pub fn step_with<F>(
        &self,
        direction: HistoryDirection,
        present: F,
    ) -> Result<CadBuild, String>
    where
        F: FnOnce(&CadBuild) -> Result<(), String>,
    {
        let (document, tab_id) = {
            let mut workspace = self.lock()?;
            let tab = workspace.active_tab_mut()?;
            let tab_id = tab.id;
            let mut next = match direction {
                HistoryDirection::Undo => tab.undo.pop(),
                HistoryDirection::Redo => tab.redo.pop(),
            };
            let Some(target) = next.as_mut() else {
                return Err(match direction {
                    HistoryDirection::Undo => "nothing to undo".to_string(),
                    HistoryDirection::Redo => "nothing to redo".to_string(),
                });
            };
            let current_revision = tab
                .current
                .as_ref()
                .map(|current| current.revision_id())
                .unwrap_or(0);
            target.set_identity(None, current_revision.saturating_add(1));
            (next.expect("target checked above"), tab_id)
        };
        let restore_stack = |state: &Self| -> Result<(), String> {
            let mut workspace = state.lock()?;
            let tab = workspace.active_tab_mut()?;
            match direction {
                HistoryDirection::Undo => tab.undo.push(document.clone()),
                HistoryDirection::Redo => tab.redo.push(document.clone()),
            }
            Ok(())
        };
        let build = match document.to_build() {
            Ok(build) => build,
            Err(err) => {
                restore_stack(self)?;
                return Err(err);
            }
        };
        if !build.verification.passed {
            restore_stack(self)?;
            return Err(format!(
                "geometry verification failed: {}",
                build.verification.summary()
            ));
        }
        let evidence = match self.persist_commit_evidence(&build, tab_id, EVIDENCE_SOURCE_STORED, None, &[]) {
            Ok(evidence) => evidence,
            Err(err) => {
                restore_stack(self)?;
                return Err(err);
            }
        };
        if let Err(err) = present(&build) {
            self.discard_evidence(evidence.as_ref());
            restore_stack(self)?;
            return Err(err);
        }
        {
            let mut workspace = self.lock()?;
            let tab = workspace.active_tab_mut()?;
            if let Some(current) = tab.current.replace(document) {
                match direction {
                    HistoryDirection::Undo => tab.redo.push(current),
                    HistoryDirection::Redo => tab.undo.push(current),
                }
            }
            tab.dirty = true;
        }
        if let Some(bundle) = evidence.as_ref() {
            self.remember_evidence(bundle);
        }
        self.persist();
        Ok(build)
    }
}

impl Default for DocumentState {
    fn default() -> Self {
        Self::new()
    }
}

pub type SharedDocumentState = Arc<DocumentState>;

#[cfg(test)]
mod tests;
