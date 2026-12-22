//! Tauri commands for archived conversation history.

use std::sync::Arc;

use serde::Serialize;
use harness_agent::session_db::{BackupInfo, SessionSearchHit};
use harness_agent::session_store::{self, SessionHistory};
use harness_agent::HarnessSnapshot;
use harness_cad::{CadBuild, CadDocument};
use tauri::{AppHandle, State};

use crate::agent_host::{ensure_idle, persist_session, publish, session_dir, AgentState};
use crate::document::SharedDocumentState;
use crate::sandbox::sandbox_root;
use crate::ViewportState;

#[derive(Clone, Serialize)]
pub struct SessionBackupRestore {
    pub snapshot: HarnessSnapshot,
    pub backup_file: String,
    pub safety_file: Option<String>,
    pub sessions: usize,
    pub archived: usize,
    pub checkpoints: usize,
}

fn exports_dir(app: &AppHandle) -> std::path::PathBuf {
    sandbox_root(app).join("exports")
}

#[tauri::command]
pub fn list_session_backups(app: AppHandle) -> Result<Vec<BackupInfo>, String> {
    harness_agent::session_db::list_backups(&exports_dir(&app))
}

#[tauri::command]
pub fn delete_session_backup(
    app: AppHandle,
    agent: State<'_, AgentState>,
    file: String,
) -> Result<Vec<BackupInfo>, String> {
    ensure_idle(&agent, "delete a session backup")?;
    let exports = exports_dir(&app);
    harness_agent::session_db::delete_backup(&exports, &file)?;
    harness_agent::session_db::list_backups(&exports)
}

#[tauri::command]
pub fn restore_session_backup(
    app: AppHandle,
    agent: State<'_, AgentState>,
    documents: State<'_, SharedDocumentState>,
    viewport: State<'_, ViewportState>,
    file: String,
) -> Result<SessionBackupRestore, String> {
    ensure_idle(&agent, "restore a session backup")?;
    let dir = session_dir(&app);
    let exports = exports_dir(&app);

    // Validate the backup payload and restored model before replacing live data.
    let preview_workspace =
        harness_agent::session_db::preview_backup_active_workspace(&exports, &file)?;
    let prepared = match preview_workspace.as_deref() {
        Some(workspace) => Some(documents.prepare_workspace_json(workspace)?),
        None => None,
    };
    let active_build = match prepared.as_ref().and_then(|(_, active)| active.as_ref()) {
        Some(document) => {
            let build = document.to_build()?;
            if !build.verification.passed {
                return Err(format!(
                    "geometry verification failed: {}",
                    build.verification.summary()
                ));
            }
            Some(build)
        }
        None => None,
    };
    let previous_workspace_json = documents.snapshot_workspace_json().ok();
    let previous_build = documents
        .current()
        .ok()
        .flatten()
        .and_then(|document| document.to_build().ok())
        .filter(|build| build.verification.passed);

    let outcome = harness_agent::session_db::restore_backup(&dir, &exports, &file)?;
    let loaded = match harness_agent::persistence::load_session(&dir) {
        Ok(loaded) => loaded,
        Err(err) => {
            if let Some(safety) = outcome.safety_file.as_deref() {
                let _ = harness_agent::session_db::rollback_to_safety(&dir, &exports, safety);
            }
            return Err(err);
        }
    };

    let mut prepared = prepared;
    let apply_result = (|| -> Result<(), String> {
        match prepared.take() {
            Some((workspace, _active)) => {
                present_archived_build(&viewport, active_build.as_ref())?;
                documents.commit_workspace(workspace)?;
            }
            None => {
                let active = documents.reload_workspace()?;
                present_archived_workspace(&viewport, active)?;
            }
        }
        documents.clear_checkpoints()?;
        Ok(())
    })();

    if let Err(err) = apply_result {
        if let Some(safety) = outcome.safety_file.as_deref() {
            if harness_agent::session_db::rollback_to_safety(&dir, &exports, safety).is_ok() {
                match previous_workspace_json.as_deref() {
                    Some(previous) => {
                        if let Ok(active) = documents.restore_workspace_json(previous) {
                            let _ = present_archived_workspace(&viewport, active);
                        }
                    }
                    None => {
                        let _ = present_archived_build(&viewport, previous_build.as_ref());
                    }
                }
            }
        }
        return Err(err);
    }

    let (snapshot, messages) = match loaded {
        Some((snapshot, messages)) => (snapshot, messages),
        None => {
            let planner = agent
                .config
                .lock()
                .map_err(|_| "provider config lock poisoned".to_string())?
                .provider_label();
            let mut fresh = HarnessSnapshot::new();
            fresh.set_planner(&planner);
            (fresh, Vec::new())
        }
    };
    {
        let mut guard = agent
            .snapshot
            .lock()
            .map_err(|_| "agent state lock poisoned".to_string())?;
        *guard = snapshot.clone();
    }
    if let Ok(mut guard) = agent.messages.lock() {
        *guard = messages;
    }
    publish(&app, &agent.snapshot, &agent.seq, &snapshot);
    Ok(SessionBackupRestore {
        snapshot,
        backup_file: outcome.backup_file,
        safety_file: outcome.safety_file,
        sessions: outcome.sessions,
        archived: outcome.archived,
        checkpoints: outcome.checkpoints,
    })
}

#[tauri::command]
pub fn list_session_history(
    app: AppHandle,
    agent: State<'_, AgentState>,
) -> Result<SessionHistory, String> {
    let snapshot = agent
        .snapshot
        .lock()
        .map_err(|_| "agent state lock poisoned".to_string())?
        .clone();
    session_store::list_history(&session_dir(&app), &snapshot)
}

#[tauri::command]
pub fn search_session_history(
    app: AppHandle,
    query: String,
) -> Result<Vec<SessionSearchHit>, String> {
    harness_agent::session_db::search_sessions(&session_dir(&app), &query)
}

#[derive(Clone, Serialize)]
pub struct SessionBackup {
    pub file: String,
    pub relative_path: String,
    pub path: String,
    pub bytes: u64,
    pub sessions: usize,
    pub archived: usize,
    pub checkpoints: usize,
    pub listing: crate::sandbox::SandboxListing,
}

#[tauri::command]
pub fn backup_session_database(
    app: AppHandle,
    agent: State<'_, AgentState>,
) -> Result<SessionBackup, String> {
    ensure_idle(&agent, "back up the session database")?;
    let dir = session_dir(&app);
    let root = crate::sandbox::ensure_dirs(&crate::sandbox::sandbox_root(&app))?;
    let exports = root.join("exports");
    let file_name = format!(
        "session-backup-{}.db",
        harness_agent::transcript::file_stamp()
    );
    let target = crate::sandbox::unique_target(&exports, &file_name);
    let summary = harness_agent::session_db::backup_database(&dir, &target)?;
    let file = target
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("session-backup.db")
        .to_string();
    let listing = crate::sandbox::list(&root)?;
    Ok(SessionBackup {
        relative_path: format!("exports/{file}"),
        file,
        path: summary.path,
        bytes: summary.bytes,
        sessions: summary.sessions,
        archived: summary.archived,
        checkpoints: summary.checkpoints,
        listing,
    })
}

#[tauri::command]
pub fn archive_current_session(
    app: AppHandle,
    agent: State<'_, AgentState>,
    documents: State<'_, SharedDocumentState>,
) -> Result<SessionHistory, String> {
    let snapshot = ensure_idle(&agent, "archive the session")?;
    if snapshot.prompt_count == 0 {
        return Err("there is no conversation to archive yet".to_string());
    }
    let messages = agent
        .messages
        .lock()
        .map_err(|_| "agent messages lock poisoned".to_string())?
        .clone();
    let workspace_json = documents.snapshot_workspace_json()?;
    let dir = session_dir(&app);
    session_store::archive_session(&dir, &snapshot, &messages, Some(&workspace_json))?;
    session_store::list_history(&dir, &snapshot)
}

fn present_archived_build(
    viewport: &State<'_, ViewportState>,
    build: Option<&CadBuild>,
) -> Result<(), String> {
    let guard = viewport
        .host
        .lock()
        .map_err(|_| "viewport state lock poisoned".to_string())?;
    let Some(host) = guard.as_ref() else {
        return Ok(());
    };
    match build {
        Some(build) => host.set_cad_build(Arc::new(build.clone())),
        None => host.clear_cad(),
    }
}

fn present_archived_workspace(
    viewport: &State<'_, ViewportState>,
    document: Option<CadDocument>,
) -> Result<(), String> {
    match document {
        Some(document) => {
            let build = document.to_build()?;
            if !build.verification.passed {
                return Err(format!(
                    "geometry verification failed: {}",
                    build.verification.summary()
                ));
            }
            present_archived_build(viewport, Some(&build))
        }
        None => present_archived_build(viewport, None),
    }
}

#[tauri::command]
pub fn restore_archived_session(
    app: AppHandle,
    agent: State<'_, AgentState>,
    documents: State<'_, SharedDocumentState>,
    viewport: State<'_, ViewportState>,
    id: String,
) -> Result<HarnessSnapshot, String> {
    ensure_idle(&agent, "restore an archived session")?;
    let dir = session_dir(&app);
    let archived = session_store::restore_archived(&dir, &id)?;
    let restored = archived.snapshot;
    let messages = archived.messages;

    // Validate the archived workspace and active model before any state changes.
    let prepared = match archived.workspace.as_deref() {
        Some(workspace) => Some(documents.prepare_workspace_json(workspace)?),
        None => None,
    };
    let active_build = match prepared.as_ref().and_then(|(_, active)| active.as_ref()) {
        Some(document) => {
            let build = document.to_build()?;
            if !build.verification.passed {
                return Err(format!(
                    "geometry verification failed: {}",
                    build.verification.summary()
                ));
            }
            Some(build)
        }
        None => None,
    };
    let checkpoint_restore = if archived.authoritative_checkpoints {
        Some(session_store::prepare_checkpoint_restore(&dir, &id)?)
    } else {
        None
    };
    let has_workspace = prepared.is_some();
    let previous_workspace = if has_workspace {
        Some(documents.snapshot_workspace_json()?)
    } else {
        None
    };

    // Commit the transaction in order, rolling back earlier stages on failure.
    let mut checkpoint_restore = checkpoint_restore;
    if let Some(restore) = checkpoint_restore.as_mut() {
        restore.apply()?;
    }
    if let Some((workspace, _)) = prepared {
        if let Err(err) = documents.commit_workspace(workspace) {
            if let Some(restore) = checkpoint_restore.as_ref() {
                restore.rollback();
            }
            return Err(err);
        }
    }
    let rollback_workspace = |viewport: &State<'_, ViewportState>| {
        if let Some(previous) = previous_workspace.as_deref() {
            if let Ok(previous_active) = documents.restore_workspace_json(previous) {
                let _ = present_archived_workspace(viewport, previous_active);
            }
        }
        if let Some(restore) = checkpoint_restore.as_ref() {
            restore.rollback();
        }
    };
    if has_workspace {
        if let Err(err) = present_archived_build(&viewport, active_build.as_ref()) {
            rollback_workspace(&viewport);
            return Err(err);
        }
    }
    if let Err(err) = documents.clear_checkpoints() {
        rollback_workspace(&viewport);
        return Err(err);
    }
    if let Some(restore) = checkpoint_restore {
        restore.commit();
    }
    {
        let mut guard = agent
            .snapshot
            .lock()
            .map_err(|_| "agent state lock poisoned".to_string())?;
        *guard = restored.clone();
    }
    if let Ok(mut guard) = agent.messages.lock() {
        *guard = messages.clone();
    }
    persist_session(&app, &restored, &messages);
    publish(&app, &agent.snapshot, &agent.seq, &restored);
    Ok(restored)
}

#[tauri::command]
pub fn delete_active_session(
    app: AppHandle,
    agent: State<'_, AgentState>,
) -> Result<HarnessSnapshot, String> {
    ensure_idle(&agent, "delete the current session")?;
    let planner = agent
        .config
        .lock()
        .map_err(|_| "provider config lock poisoned".to_string())?
        .provider_label();
    harness_agent::persistence::delete_session(&session_dir(&app))?;
    {
        let mut messages = agent
            .messages
            .lock()
            .map_err(|_| "agent messages lock poisoned".to_string())?;
        messages.clear();
    }
    let mut fresh = HarnessSnapshot::new();
    fresh.set_planner(&planner);
    publish(&app, &agent.snapshot, &agent.seq, &fresh);
    Ok(fresh)
}

#[tauri::command]
pub fn delete_archived_session(
    app: AppHandle,
    agent: State<'_, AgentState>,
    id: String,
) -> Result<SessionHistory, String> {
    let snapshot = ensure_idle(&agent, "delete an archived session")?;
    let dir = session_dir(&app);
    session_store::delete_archived(&dir, &id)?;
    session_store::list_history(&dir, &snapshot)
}

#[tauri::command]
pub fn clear_archived_sessions(
    app: AppHandle,
    agent: State<'_, AgentState>,
) -> Result<SessionHistory, String> {
    let snapshot = ensure_idle(&agent, "clear archived sessions")?;
    let dir = session_dir(&app);
    session_store::clear_archived(&dir)?;
    session_store::list_history(&dir, &snapshot)
}
