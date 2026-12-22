//! SQLite-backed session storage: active session, workspace, checkpoints, and archives.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use harness_ai::ChatMessage;
use rusqlite::{params, Connection, OptionalExtension};

use crate::session::{HarnessSnapshot, TimelineEntry};

mod backup;
mod index;
mod migrate;

pub use backup::{
    backup_database, delete_backup, list_backups, preview_backup_active_workspace, restore_backup,
    rollback_to_safety, BackupInfo, BackupSummary, RestoreOutcome,
};
pub use index::{list_session_checkpoints, search_sessions, CheckpointRecord, SessionSearchHit};

pub const DB_FILE_NAME: &str = "sessions.db";
pub const SCHEMA_VERSION: i64 = 2;
pub const ACTIVE_SCOPE: &str = "active";
pub const ACTIVE_WORKSPACE_SLOT: &str = "active";
pub const META_ACTIVE_SESSION: &str = "active_session_id";
pub const META_SCHEMA_VERSION: &str = "schema_version";

const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    mode TEXT NOT NULL,
    prompt_count INTEGER NOT NULL DEFAULT 0,
    timeline_len INTEGER NOT NULL DEFAULT 0,
    message_count INTEGER NOT NULL DEFAULT 0,
    snapshot_json TEXT NOT NULL,
    archived_at INTEGER,
    authoritative_checkpoints INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_sessions_archived ON sessions(archived_at, updated_at);
CREATE TABLE IF NOT EXISTS messages (
    session_id TEXT NOT NULL,
    seq INTEGER NOT NULL,
    role TEXT NOT NULL,
    content_json TEXT NOT NULL,
    PRIMARY KEY (session_id, seq),
    FOREIGN KEY (session_id) REFERENCES sessions(id) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS timeline_entries (
    session_id TEXT NOT NULL,
    seq INTEGER NOT NULL,
    entry_json TEXT NOT NULL,
    PRIMARY KEY (session_id, seq),
    FOREIGN KEY (session_id) REFERENCES sessions(id) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS workspaces (
    slot TEXT PRIMARY KEY,
    workspace_json TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS checkpoints (
    scope TEXT NOT NULL,
    checkpoint_id TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (scope, checkpoint_id)
);
CREATE TABLE IF NOT EXISTS checkpoint_index (
    session_id TEXT NOT NULL,
    checkpoint_id TEXT NOT NULL,
    turn INTEGER NOT NULL,
    label TEXT NOT NULL,
    timeline_len INTEGER NOT NULL,
    history_len INTEGER NOT NULL,
    PRIMARY KEY (session_id, checkpoint_id),
    FOREIGN KEY (session_id) REFERENCES sessions(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_checkpoint_index_session
    ON checkpoint_index(session_id, turn);
CREATE VIRTUAL TABLE IF NOT EXISTS sessions_fts USING fts5(
    session_id UNINDEXED,
    title,
    content,
    tokenize = 'trigram'
);
"#;

pub fn db_path(sessions_dir: &Path) -> PathBuf {
    sessions_dir.join(DB_FILE_NAME)
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

pub fn file_ms(path: &Path) -> u64 {
    fs::metadata(path)
        .ok()
        .and_then(|meta| meta.modified().ok())
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

pub fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
}

pub fn open(sessions_dir: &Path) -> Result<Connection, String> {
    fs::create_dir_all(sessions_dir).map_err(|err| {
        format!(
            "failed to create session directory '{}': {err}",
            sessions_dir.display()
        )
    })?;
    let path = db_path(sessions_dir);
    let mut conn = Connection::open(&path)
        .map_err(|err| format!("failed to open session database '{}': {err}", path.display()))?;
    conn.busy_timeout(Duration::from_secs(5))
        .map_err(|err| format!("failed to configure session database timeout: {err}"))?;
    let _ = conn.pragma_update(None, "journal_mode", "WAL");
    let _ = conn.pragma_update(None, "foreign_keys", "ON");
    conn.execute_batch(SCHEMA_SQL)
        .map_err(|err| format!("failed to initialize session database schema: {err}"))?;
    migrate::ensure_migrated(sessions_dir, &mut conn)?;
    Ok(conn)
}

pub(crate) fn meta_get_conn(conn: &Connection, key: &str) -> Result<Option<String>, String> {
    conn.query_row(
        "SELECT value FROM meta WHERE key = ?1",
        params![key],
        |row| row.get::<_, String>(0),
    )
    .optional()
    .map_err(|err| format!("failed to read session metadata '{key}': {err}"))
}

pub(crate) fn meta_set_conn(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO meta (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )
    .map_err(|err| format!("failed to write session metadata '{key}': {err}"))?;
    Ok(())
}

fn message_role(message: &ChatMessage) -> &'static str {
    match message {
        ChatMessage::System { .. } => "system",
        ChatMessage::User { .. } => "user",
        ChatMessage::UserImage { .. } => "user_image",
        ChatMessage::Assistant { .. } => "assistant",
        ChatMessage::Tool { .. } => "tool",
    }
}

pub(crate) fn replace_messages(
    conn: &Connection,
    session_id: &str,
    messages: &[ChatMessage],
) -> Result<(), String> {
    conn.execute(
        "DELETE FROM messages WHERE session_id = ?1",
        params![session_id],
    )
    .map_err(|err| format!("failed to clear session messages: {err}"))?;
    let mut stmt = conn
        .prepare("INSERT INTO messages (session_id, seq, role, content_json) VALUES (?1, ?2, ?3, ?4)")
        .map_err(|err| format!("failed to prepare session message insert: {err}"))?;
    for (index, message) in messages.iter().enumerate() {
        let content = serde_json::to_string(message)
            .map_err(|err| format!("failed to encode session message: {err}"))?;
        stmt.execute(params![
            session_id,
            index as i64,
            message_role(message),
            content
        ])
        .map_err(|err| format!("failed to store session message: {err}"))?;
    }
    Ok(())
}

pub(crate) fn replace_timeline_entries(
    conn: &Connection,
    session_id: &str,
    entries: &[TimelineEntry],
) -> Result<(), String> {
    conn.execute(
        "DELETE FROM timeline_entries WHERE session_id = ?1",
        params![session_id],
    )
    .map_err(|err| format!("failed to clear session timeline: {err}"))?;
    let mut stmt = conn
        .prepare("INSERT INTO timeline_entries (session_id, seq, entry_json) VALUES (?1, ?2, ?3)")
        .map_err(|err| format!("failed to prepare timeline insert: {err}"))?;
    for (index, entry) in entries.iter().enumerate() {
        let text = serde_json::to_string(entry)
            .map_err(|err| format!("failed to encode timeline entry: {err}"))?;
        stmt.execute(params![session_id, index as i64, text])
            .map_err(|err| format!("failed to store timeline entry: {err}"))?;
    }
    Ok(())
}

pub(crate) fn load_messages_for(
    conn: &Connection,
    session_id: &str,
) -> Result<Vec<ChatMessage>, String> {
    let mut stmt = conn
        .prepare("SELECT content_json FROM messages WHERE session_id = ?1 ORDER BY seq")
        .map_err(|err| format!("failed to prepare session message query: {err}"))?;
    let rows = stmt
        .query_map(params![session_id], |row| row.get::<_, String>(0))
        .map_err(|err| format!("failed to read session messages: {err}"))?;
    let mut messages = Vec::new();
    for row in rows {
        let text = row.map_err(|err| format!("failed to read session message row: {err}"))?;
        let message: ChatMessage = serde_json::from_str(&text)
            .map_err(|err| format!("invalid session message: {err}"))?;
        messages.push(message);
    }
    Ok(messages)
}

pub(crate) fn parse_snapshot(snapshot_json: &str) -> Result<HarnessSnapshot, String> {
    let mut snapshot: HarnessSnapshot = serde_json::from_str(snapshot_json)
        .map_err(|err| format!("invalid session snapshot: {err}"))?;
    snapshot.normalize();
    snapshot.busy = false;
    Ok(snapshot)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn upsert_session_row(
    conn: &Connection,
    id: &str,
    snapshot: &HarnessSnapshot,
    messages: &[ChatMessage],
    archived_at: Option<u64>,
    authoritative_checkpoints: bool,
    created_at: u64,
    updated_at: u64,
) -> Result<(), String> {
    let snapshot_json = serde_json::to_string(snapshot)
        .map_err(|err| format!("failed to encode session snapshot: {err}"))?;
    conn.execute(
        "INSERT INTO sessions (
            id, title, mode, prompt_count, timeline_len, message_count, snapshot_json,
            archived_at, authoritative_checkpoints, created_at, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT(id) DO UPDATE SET
            title = excluded.title,
            mode = excluded.mode,
            prompt_count = excluded.prompt_count,
            timeline_len = excluded.timeline_len,
            message_count = excluded.message_count,
            snapshot_json = excluded.snapshot_json,
            archived_at = excluded.archived_at,
            authoritative_checkpoints = excluded.authoritative_checkpoints,
            created_at = excluded.created_at,
            updated_at = excluded.updated_at",
        params![
            id,
            snapshot.title,
            snapshot.mode.as_str(),
            snapshot.prompt_count as i64,
            snapshot.timeline.len() as i64,
            messages.len() as i64,
            snapshot_json,
            archived_at.map(|value| value as i64),
            authoritative_checkpoints as i64,
            created_at as i64,
            updated_at as i64,
        ],
    )
    .map_err(|err| format!("failed to store session '{id}': {err}"))?;
    index::replace_checkpoint_index(conn, id, &snapshot.checkpoints)?;
    index::replace_search_index(conn, id, snapshot, messages)?;
    Ok(())
}

pub(crate) fn session_created_at(conn: &Connection, id: &str) -> Result<Option<u64>, String> {
    conn.query_row(
        "SELECT created_at FROM sessions WHERE id = ?1",
        params![id],
        |row| row.get::<_, i64>(0),
    )
    .optional()
    .map(|value| value.map(|ms| ms as u64))
    .map_err(|err| format!("failed to read session timestamp: {err}"))
}

pub(crate) fn read_workspace_slot(conn: &Connection, slot: &str) -> Result<Option<String>, String> {
    conn.query_row(
        "SELECT workspace_json FROM workspaces WHERE slot = ?1",
        params![slot],
        |row| row.get::<_, String>(0),
    )
    .optional()
    .map_err(|err| format!("failed to read workspace snapshot: {err}"))
}

pub(crate) fn save_workspace_slot(
    conn: &Connection,
    slot: &str,
    workspace_json: &str,
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO workspaces (slot, workspace_json, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(slot) DO UPDATE SET
            workspace_json = excluded.workspace_json,
            updated_at = excluded.updated_at",
        params![slot, workspace_json, now_ms() as i64],
    )
    .map_err(|err| format!("failed to store workspace snapshot: {err}"))?;
    Ok(())
}

pub(crate) fn upsert_checkpoint_row(
    conn: &Connection,
    scope: &str,
    checkpoint_id: &str,
    payload: &str,
    updated_at: u64,
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO checkpoints (scope, checkpoint_id, payload_json, updated_at)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(scope, checkpoint_id) DO UPDATE SET
            payload_json = excluded.payload_json,
            updated_at = excluded.updated_at",
        params![scope, checkpoint_id, payload, updated_at as i64],
    )
    .map_err(|err| format!("failed to store checkpoint '{checkpoint_id}': {err}"))?;
    Ok(())
}

pub(crate) fn list_checkpoints_conn(
    conn: &Connection,
    scope: &str,
) -> Result<Vec<(String, String)>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT checkpoint_id, payload_json FROM checkpoints WHERE scope = ?1 ORDER BY checkpoint_id",
        )
        .map_err(|err| format!("failed to prepare checkpoint query: {err}"))?;
    let rows = stmt
        .query_map(params![scope], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|err| format!("failed to read checkpoints: {err}"))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|err| format!("failed to read checkpoint row: {err}"))?);
    }
    Ok(out)
}

pub fn save_active_session(
    sessions_dir: &Path,
    snapshot: &HarnessSnapshot,
    messages: &[ChatMessage],
) -> Result<String, String> {
    let mut conn = open(sessions_dir)?;
    let tx = conn
        .transaction()
        .map_err(|err| format!("failed to start session transaction: {err}"))?;
    let id = snapshot.session_id.clone();
    if let Some(previous) = meta_get_conn(&tx, META_ACTIVE_SESSION)? {
        if previous != id {
            tx.execute(
                "DELETE FROM sessions_fts WHERE session_id = ?1",
                params![previous],
            )
            .map_err(|err| format!("failed to clear previous search index: {err}"))?;
            tx.execute(
                "DELETE FROM sessions WHERE id = ?1 AND archived_at IS NULL",
                params![previous],
            )
            .map_err(|err| format!("failed to replace previous active session: {err}"))?;
        }
    }
    let now = now_ms();
    let created_at = session_created_at(&tx, &id)?.unwrap_or(now);
    upsert_session_row(
        &tx,
        &id,
        snapshot,
        messages,
        None,
        false,
        created_at,
        now,
    )?;
    replace_messages(&tx, &id, messages)?;
    replace_timeline_entries(&tx, &id, &snapshot.timeline)?;
    meta_set_conn(&tx, META_ACTIVE_SESSION, &id)?;
    tx.commit()
        .map_err(|err| format!("failed to commit session transaction: {err}"))?;
    Ok(display_path(&db_path(sessions_dir)))
}

pub fn load_active_session(
    sessions_dir: &Path,
) -> Result<Option<(HarnessSnapshot, Vec<ChatMessage>)>, String> {
    let conn = open(sessions_dir)?;
    let row = match meta_get_conn(&conn, META_ACTIVE_SESSION)? {
        Some(id) => conn
            .query_row(
                "SELECT id, snapshot_json FROM sessions WHERE id = ?1 AND archived_at IS NULL",
                params![id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional(),
        None => conn
            .query_row(
                "SELECT id, snapshot_json FROM sessions WHERE archived_at IS NULL
                 ORDER BY updated_at DESC LIMIT 1",
                [],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional(),
    }
    .map_err(|err| format!("failed to read active session: {err}"))?;
    let Some((id, snapshot_json)) = row else {
        return Ok(None);
    };
    let snapshot = parse_snapshot(&snapshot_json)?;
    let messages = load_messages_for(&conn, &id)?;
    let messages = crate::context::sanitize_tool_history(&messages);
    Ok(Some((snapshot, messages)))
}

pub fn delete_active_session(sessions_dir: &Path) -> Result<bool, String> {
    let mut conn = open(sessions_dir)?;
    let tx = conn
        .transaction()
        .map_err(|err| format!("failed to start session transaction: {err}"))?;
    let removed = match meta_get_conn(&tx, META_ACTIVE_SESSION)? {
        Some(id) => {
            let count = tx
                .execute(
                    "DELETE FROM sessions WHERE id = ?1 AND archived_at IS NULL",
                    params![id],
                )
                .map_err(|err| format!("failed to delete active session: {err}"))?;
            tx.execute("DELETE FROM sessions_fts WHERE session_id = ?1", params![id])
                .map_err(|err| format!("failed to clear active search index: {err}"))?;
            tx.execute(
                "DELETE FROM meta WHERE key = ?1",
                params![META_ACTIVE_SESSION],
            )
            .map_err(|err| format!("failed to clear active session pointer: {err}"))?;
            count > 0
        }
        None => {
            let stale: Vec<String> = {
                let mut stmt = tx
                    .prepare("SELECT id FROM sessions WHERE archived_at IS NULL")
                    .map_err(|err| format!("failed to list active sessions: {err}"))?;
                let rows = stmt
                    .query_map([], |row| row.get::<_, String>(0))
                    .map_err(|err| format!("failed to read active session ids: {err}"))?;
                let mut ids = Vec::new();
                for row in rows {
                    ids.push(row.map_err(|err| format!("failed to read active session id: {err}"))?);
                }
                ids
            };
            for id in &stale {
                tx.execute("DELETE FROM sessions_fts WHERE session_id = ?1", params![id])
                    .map_err(|err| format!("failed to clear active search index: {err}"))?;
            }
            let count = tx
                .execute("DELETE FROM sessions WHERE archived_at IS NULL", [])
                .map_err(|err| format!("failed to delete active session: {err}"))?;
            count > 0
        }
    };
    tx.commit()
        .map_err(|err| format!("failed to commit session deletion: {err}"))?;
    Ok(removed)
}

pub fn save_active_workspace(sessions_dir: &Path, workspace_json: &str) -> Result<(), String> {
    let conn = open(sessions_dir)?;
    save_workspace_slot(&conn, ACTIVE_WORKSPACE_SLOT, workspace_json)
}

pub fn load_active_workspace(sessions_dir: &Path) -> Result<Option<String>, String> {
    let conn = open(sessions_dir)?;
    read_workspace_slot(&conn, ACTIVE_WORKSPACE_SLOT)
}

pub fn save_checkpoint(
    sessions_dir: &Path,
    scope: &str,
    checkpoint_id: &str,
    payload: &str,
) -> Result<(), String> {
    let conn = open(sessions_dir)?;
    upsert_checkpoint_row(&conn, scope, checkpoint_id, payload, now_ms())
}

pub fn load_checkpoint(
    sessions_dir: &Path,
    scope: &str,
    checkpoint_id: &str,
) -> Result<Option<String>, String> {
    let conn = open(sessions_dir)?;
    conn.query_row(
        "SELECT payload_json FROM checkpoints WHERE scope = ?1 AND checkpoint_id = ?2",
        params![scope, checkpoint_id],
        |row| row.get::<_, String>(0),
    )
    .optional()
    .map_err(|err| format!("failed to read checkpoint '{checkpoint_id}': {err}"))
}

pub fn list_checkpoints(sessions_dir: &Path, scope: &str) -> Result<Vec<(String, String)>, String> {
    let conn = open(sessions_dir)?;
    list_checkpoints_conn(&conn, scope)
}
