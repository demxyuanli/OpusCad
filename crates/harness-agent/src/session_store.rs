//! Archived conversation storage backed by the SQLite session database.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use harness_ai::ChatMessage;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::Serialize;

use crate::session_db::{
    self, display_path, list_stored_checkpoints_conn, load_messages_for, now_ms, parse_snapshot,
    read_workspace_slot, replace_messages, replace_timeline_entries, save_workspace_slot,
    upsert_checkpoint_row_scoped, upsert_session_row, CheckpointMeta, StoredCheckpoint,
    ACTIVE_SCOPE,
};
use crate::transcript::file_stamp;
use crate::HarnessSnapshot;

pub const ARCHIVE_DIR_NAME: &str = "archive";

pub struct ArchivedSession {
    pub snapshot: HarnessSnapshot,
    pub messages: Vec<ChatMessage>,
    pub workspace: Option<String>,
    /// Directory archives own the active checkpoint set; legacy flat archives do not.
    pub authoritative_checkpoints: bool,
}

/// Prepared checkpoint restore with enough prior state to roll back.
pub struct CheckpointRestore {
    sessions_dir: PathBuf,
    files: Vec<(String, String, CheckpointMeta)>,
    backups: Vec<(String, String, CheckpointMeta)>,
    stale: Vec<String>,
    applied: bool,
}

fn stored_meta(record: &StoredCheckpoint) -> CheckpointMeta {
    CheckpointMeta {
        tab_id: record.tab_id.clone(),
        document_id: record.document_id.clone(),
        revision_id: record.revision_id,
        status: record.status.clone(),
    }
}

impl CheckpointRestore {
    /// Replace the active checkpoint set with the prepared archive set in one transaction.
    pub fn apply(&mut self) -> Result<(), String> {
        if self.files.is_empty() && self.stale.is_empty() {
            return Ok(());
        }
        let mut conn = session_db::open(&self.sessions_dir)?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|err| format!("failed to start checkpoint restore: {err}"))?;
        tx.execute(
            "DELETE FROM checkpoints WHERE scope = ?1",
            params![ACTIVE_SCOPE],
        )
        .map_err(|err| format!("failed to clear active checkpoints: {err}"))?;
        let now = now_ms();
        for (id, payload, meta) in &self.files {
            upsert_checkpoint_row_scoped(&tx, ACTIVE_SCOPE, id, meta, payload, now)?;
        }
        tx.commit()
            .map_err(|err| format!("failed to commit checkpoint restore: {err}"))?;
        self.applied = true;
        Ok(())
    }

    /// Revert the active checkpoint set to the backups captured during preparation.
    pub fn rollback(&self) {
        if !self.applied {
            return;
        }
        let Ok(mut conn) = session_db::open(&self.sessions_dir) else {
            return;
        };
        let Ok(tx) = conn.transaction_with_behavior(TransactionBehavior::Immediate) else {
            return;
        };
        let _ = tx.execute(
            "DELETE FROM checkpoints WHERE scope = ?1",
            params![ACTIVE_SCOPE],
        );
        let now = now_ms();
        for (id, payload, meta) in &self.backups {
            let _ = upsert_checkpoint_row_scoped(&tx, ACTIVE_SCOPE, id, meta, payload, now);
        }
        let _ = tx.commit();
    }

    /// Consume the restore once the surrounding transaction has committed.
    pub fn commit(mut self) {
        self.backups.clear();
        self.stale.clear();
        self.applied = false;
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct SessionSummary {
    pub id: String,
    pub title: String,
    pub mode: String,
    pub prompt_count: u32,
    pub timeline_len: usize,
    pub message_count: usize,
    pub checkpoint_count: usize,
    pub updated_ms: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct SessionHistory {
    pub active_title: String,
    pub active_mode: String,
    pub active_prompt_count: u32,
    pub active_timeline_len: usize,
    pub archived: Vec<SessionSummary>,
    pub directory: String,
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 120
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn display_title(raw: &str) -> String {
    let title = raw.trim();
    if title.is_empty() {
        "Untitled session".to_string()
    } else {
        title.to_string()
    }
}

fn slug(title: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
        if out.len() >= 24 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "session".to_string()
    } else {
        trimmed
    }
}

fn summary_from(
    id: String,
    snapshot: &HarnessSnapshot,
    messages: &[ChatMessage],
    updated_ms: u64,
) -> SessionSummary {
    SessionSummary {
        id,
        title: display_title(&snapshot.title),
        mode: snapshot.mode.as_str().to_string(),
        prompt_count: snapshot.prompt_count,
        timeline_len: snapshot.timeline.len(),
        message_count: messages.len(),
        checkpoint_count: snapshot.checkpoints.len(),
        updated_ms,
    }
}

fn copy_referenced_checkpoints(
    conn: &Connection,
    archive_id: &str,
    snapshot: &HarnessSnapshot,
) -> Result<(), String> {
    let now = now_ms();
    for checkpoint in &snapshot.checkpoints {
        if !valid_id(&checkpoint.id) {
            continue;
        }
        let row: Option<(String, String, i64, String, String)> = conn
            .query_row(
                "SELECT tab_id, document_id, revision_id, status, payload_json
                 FROM checkpoints WHERE scope = ?1 AND checkpoint_id = ?2",
                params![ACTIVE_SCOPE, checkpoint.id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                },
            )
            .optional()
            .map_err(|err| format!("failed to read active checkpoint '{}': {err}", checkpoint.id))?;
        if let Some((tab_id, document_id, revision_id, status, payload)) = row {
            let meta = CheckpointMeta {
                tab_id,
                document_id,
                revision_id: revision_id.max(0) as u64,
                status,
            };
            upsert_checkpoint_row_scoped(conn, archive_id, &checkpoint.id, &meta, &payload, now)?;
        }
    }
    Ok(())
}

fn claim_archive_id(tx: &Connection, base: &str) -> Result<String, String> {
    let mut counter: u32 = 1;
    loop {
        let candidate = if counter == 1 {
            base.to_string()
        } else {
            format!("{base}-{counter}")
        };
        let exists: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM sessions WHERE id = ?1",
                params![candidate],
                |row| row.get(0),
            )
            .optional()
            .map_err(|err| format!("failed to check archive id collision: {err}"))?;
        if exists.is_none() {
            return Ok(candidate);
        }
        counter = counter
            .checked_add(1)
            .ok_or_else(|| "archive id counter overflowed".to_string())?;
    }
}

/// Persist a copy of the active conversation, workspace snapshot, and checkpoints.
pub fn archive_session(
    sessions_dir: &Path,
    snapshot: &HarnessSnapshot,
    messages: &[ChatMessage],
    workspace_json: Option<&str>,
) -> Result<SessionSummary, String> {
    let mut conn = session_db::open(sessions_dir)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|err| format!("failed to start session archive: {err}"))?;
    let base = format!("{}-{}", file_stamp(), slug(&snapshot.title));
    let id = claim_archive_id(&tx, &base)?;
    let now = now_ms();
    upsert_session_row(&tx, &id, snapshot, messages, Some(now), true, now, now)?;
    replace_messages(&tx, &id, messages)?;
    replace_timeline_entries(&tx, &id, &snapshot.timeline)?;
    if let Some(text) = workspace_json {
        save_workspace_slot(&tx, &id, text)?;
    }
    copy_referenced_checkpoints(&tx, &id, snapshot)?;
    tx.commit()
        .map_err(|err| format!("failed to commit session archive: {err}"))?;
    Ok(summary_from(id, snapshot, messages, now))
}

/// Load an archived conversation by id without modifying the active session.
pub fn restore_archived(sessions_dir: &Path, id: &str) -> Result<ArchivedSession, String> {
    if !valid_id(id) {
        return Err(format!("invalid archived session id: '{id}'"));
    }
    let conn = session_db::open(sessions_dir)?;
    let row: Option<(String, i64)> = conn
        .query_row(
            "SELECT snapshot_json, authoritative_checkpoints FROM sessions
             WHERE id = ?1 AND archived_at IS NOT NULL",
            params![id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()
        .map_err(|err| format!("failed to read archived session '{id}': {err}"))?;
    let Some((snapshot_json, authoritative)) = row else {
        return Err(format!("archived session '{id}' was not found"));
    };
    let snapshot = parse_snapshot(&snapshot_json)
        .map_err(|err| format!("invalid session file in archive '{id}': {err}"))?;
    let messages = load_messages_for(&conn, id)?;
    let messages = crate::context::sanitize_tool_history(&messages);
    let workspace = read_workspace_slot(&conn, id)?;
    Ok(ArchivedSession {
        snapshot,
        messages,
        workspace,
        authoritative_checkpoints: authoritative != 0,
    })
}

/// Prepare the active checkpoint set replacement from an archived session.
pub fn prepare_checkpoint_restore(
    sessions_dir: &Path,
    archive_id: &str,
) -> Result<CheckpointRestore, String> {
    if !valid_id(archive_id) {
        return Err(format!("invalid archived session id: '{archive_id}'"));
    }
    let conn = session_db::open(sessions_dir)?;
    let exists: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM sessions WHERE id = ?1 AND archived_at IS NOT NULL",
            params![archive_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|err| format!("failed to read archived session '{archive_id}': {err}"))?;
    if exists.is_none() {
        return Err(format!("archived session '{archive_id}' was not found"));
    }
    let files: Vec<(String, String, CheckpointMeta)> =
        list_stored_checkpoints_conn(&conn, archive_id)?
            .into_iter()
            .map(|record| (record.id.clone(), record.payload.clone(), stored_meta(&record)))
            .collect();
    let backups: Vec<(String, String, CheckpointMeta)> =
        list_stored_checkpoints_conn(&conn, ACTIVE_SCOPE)?
            .into_iter()
            .map(|record| (record.id.clone(), record.payload.clone(), stored_meta(&record)))
            .collect();
    let archived_ids: BTreeSet<String> = files
        .iter()
        .map(|(id, _, _)| id.to_ascii_lowercase())
        .collect();
    let stale = backups
        .iter()
        .filter(|(id, _, _)| !archived_ids.contains(&id.to_ascii_lowercase()))
        .map(|(id, _, _)| id.clone())
        .collect();
    Ok(CheckpointRestore {
        sessions_dir: sessions_dir.to_path_buf(),
        files,
        backups,
        stale,
        applied: false,
    })
}

/// List archived sessions, newest first, together with active session metadata.
pub fn list_history(
    sessions_dir: &Path,
    active: &HarnessSnapshot,
) -> Result<SessionHistory, String> {
    let conn = session_db::open(sessions_dir)?;
    let mut stmt = conn
        .prepare(
            "SELECT s.id, s.title, s.mode, s.prompt_count, s.timeline_len, s.message_count,
                    s.updated_at,
                    (SELECT COUNT(*) FROM checkpoint_index ci WHERE ci.session_id = s.id)
             FROM sessions s WHERE s.archived_at IS NOT NULL
             ORDER BY s.updated_at DESC, s.id DESC",
        )
        .map_err(|err| format!("failed to prepare session history query: {err}"))?;
    let rows = stmt
        .query_map([], |row| {
            let title: String = row.get(1)?;
            Ok(SessionSummary {
                id: row.get(0)?,
                title: display_title(&title),
                mode: row.get(2)?,
                prompt_count: row.get::<_, i64>(3)? as u32,
                timeline_len: row.get::<_, i64>(4)? as usize,
                message_count: row.get::<_, i64>(5)? as usize,
                checkpoint_count: row.get::<_, i64>(7)? as usize,
                updated_ms: row.get::<_, i64>(6)? as u64,
            })
        })
        .map_err(|err| format!("failed to read session history: {err}"))?;
    let mut archived = Vec::new();
    for row in rows {
        archived.push(row.map_err(|err| format!("failed to read archived session row: {err}"))?);
    }
    Ok(SessionHistory {
        active_title: display_title(&active.title),
        active_mode: active.mode.as_str().to_string(),
        active_prompt_count: active.prompt_count,
        active_timeline_len: active.timeline.len(),
        archived,
        directory: display_path(&session_db::db_path(sessions_dir)),
    })
}

/// Delete a single archived session, its workspace snapshot, and its checkpoints.
pub fn delete_archived(sessions_dir: &Path, id: &str) -> Result<(), String> {
    if !valid_id(id) {
        return Err(format!("invalid archived session id: '{id}'"));
    }
    let mut conn = session_db::open(sessions_dir)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|err| format!("failed to start archived session deletion: {err}"))?;
    let removed = tx
        .execute(
            "DELETE FROM sessions WHERE id = ?1 AND archived_at IS NOT NULL",
            params![id],
        )
        .map_err(|err| format!("failed to delete archived session '{id}': {err}"))?;
    if removed == 0 {
        return Err(format!("archived session '{id}' was not found"));
    }
    tx.execute("DELETE FROM sessions_fts WHERE session_id = ?1", params![id])
        .map_err(|err| format!("failed to delete archived search index '{id}': {err}"))?;
    tx.execute("DELETE FROM workspaces WHERE slot = ?1", params![id])
        .map_err(|err| format!("failed to delete archived workspace '{id}': {err}"))?;
    tx.execute("DELETE FROM checkpoints WHERE scope = ?1", params![id])
        .map_err(|err| format!("failed to delete archived checkpoints '{id}': {err}"))?;
    tx.commit()
        .map_err(|err| format!("failed to commit archived session deletion: {err}"))?;
    Ok(())
}

/// Delete every archived session and return how many were removed.
pub fn clear_archived(sessions_dir: &Path) -> Result<usize, String> {
    let mut conn = session_db::open(sessions_dir)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|err| format!("failed to start archive cleanup: {err}"))?;
    let ids: Vec<String> = {
        let mut stmt = tx
            .prepare("SELECT id FROM sessions WHERE archived_at IS NOT NULL")
            .map_err(|err| format!("failed to list archived sessions: {err}"))?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|err| format!("failed to read archived session ids: {err}"))?;
        let mut ids = Vec::new();
        for row in rows {
            ids.push(row.map_err(|err| format!("failed to read archived session id: {err}"))?);
        }
        ids
    };
    for id in &ids {
        tx.execute("DELETE FROM sessions_fts WHERE session_id = ?1", params![id])
            .map_err(|err| format!("failed to delete archived search index '{id}': {err}"))?;
        tx.execute("DELETE FROM workspaces WHERE slot = ?1", params![id])
            .map_err(|err| format!("failed to delete archived workspace '{id}': {err}"))?;
        tx.execute("DELETE FROM checkpoints WHERE scope = ?1", params![id])
            .map_err(|err| format!("failed to delete archived checkpoints '{id}': {err}"))?;
    }
    let removed = tx
        .execute("DELETE FROM sessions WHERE archived_at IS NOT NULL", [])
        .map_err(|err| format!("failed to clear archived sessions: {err}"))?;
    tx.commit()
        .map_err(|err| format!("failed to commit archive cleanup: {err}"))?;
    Ok(removed)
}
