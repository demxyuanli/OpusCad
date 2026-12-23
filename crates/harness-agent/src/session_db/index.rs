//! Relational checkpoint metadata index and FTS5 session search index.

use std::path::Path;

use harness_ai::ChatMessage;
use rusqlite::{params, Connection};
use serde::Serialize;

use super::{load_messages_for, open, parse_snapshot};
use crate::session::{CheckpointInfo, HarnessSnapshot};

#[derive(Clone, Debug, Serialize)]
pub struct CheckpointRecord {
    pub id: String,
    pub turn: u32,
    pub label: String,
    pub timeline_len: usize,
    pub history_len: usize,
    pub tab_id: String,
    pub document_id: String,
    pub revision_id: u64,
    pub status: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SessionSearchHit {
    pub id: String,
    pub title: String,
    pub mode: String,
    pub prompt_count: u32,
    pub timeline_len: usize,
    pub message_count: usize,
    pub updated_ms: u64,
    pub archived: bool,
    pub snippet: String,
}

fn clean_title(raw: &str) -> String {
    let title = raw.trim();
    if title.is_empty() {
        "Untitled session".to_string()
    } else {
        title.to_string()
    }
}

pub(super) fn replace_checkpoint_index(
    conn: &Connection,
    session_id: &str,
    checkpoints: &[CheckpointInfo],
) -> Result<(), String> {
    conn.execute(
        "DELETE FROM checkpoint_index WHERE session_id = ?1",
        params![session_id],
    )
    .map_err(|err| format!("failed to clear checkpoint index: {err}"))?;
    let mut stmt = conn
        .prepare(
            "INSERT INTO checkpoint_index (
                session_id, checkpoint_id, turn, label, timeline_len, history_len,
                tab_id, document_id, revision_id, status
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(session_id, checkpoint_id) DO UPDATE SET
                turn = excluded.turn,
                label = excluded.label,
                timeline_len = excluded.timeline_len,
                history_len = excluded.history_len,
                tab_id = excluded.tab_id,
                document_id = excluded.document_id,
                revision_id = excluded.revision_id,
                status = excluded.status",
        )
        .map_err(|err| format!("failed to prepare checkpoint index insert: {err}"))?;
    for checkpoint in checkpoints {
        if checkpoint.id.trim().is_empty() {
            continue;
        }
        let status = super::normalize_checkpoint_status(&checkpoint.status);
        stmt.execute(params![
            session_id,
            checkpoint.id,
            checkpoint.turn as i64,
            checkpoint.label,
            checkpoint.timeline_len as i64,
            checkpoint.history_len as i64,
            checkpoint.tab_id,
            checkpoint.document_id,
            checkpoint.revision_id as i64,
            status,
        ])
        .map_err(|err| format!("failed to index checkpoint '{}': {err}", checkpoint.id))?;
    }
    Ok(())
}

fn collect_search_text(snapshot: &HarnessSnapshot, messages: &[ChatMessage]) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for message in messages {
        match message {
            ChatMessage::System { .. } => {}
            ChatMessage::User { content } => {
                if !content.is_empty() {
                    parts.push(content);
                }
            }
            ChatMessage::UserImage { content, .. } => {
                if !content.is_empty() {
                    parts.push(content);
                }
            }
            ChatMessage::Assistant {
                content, reasoning, ..
            } => {
                if !content.is_empty() {
                    parts.push(content);
                }
                if !reasoning.is_empty() {
                    parts.push(reasoning);
                }
            }
            ChatMessage::Tool { name, content, .. } => {
                if !name.is_empty() {
                    parts.push(name);
                }
                if !content.is_empty() {
                    parts.push(content);
                }
            }
        }
    }
    for entry in &snapshot.timeline {
        if !entry.title.is_empty() {
            parts.push(&entry.title);
        }
        if !entry.body.is_empty() {
            parts.push(&entry.body);
        }
    }
    parts.join("\n")
}

pub(super) fn replace_search_index(
    conn: &Connection,
    session_id: &str,
    snapshot: &HarnessSnapshot,
    messages: &[ChatMessage],
) -> Result<(), String> {
    conn.execute(
        "DELETE FROM sessions_fts WHERE session_id = ?1",
        params![session_id],
    )
    .map_err(|err| format!("failed to clear session search index: {err}"))?;
    let content = collect_search_text(snapshot, messages);
    conn.execute(
        "INSERT INTO sessions_fts (session_id, title, content) VALUES (?1, ?2, ?3)",
        params![session_id, snapshot.title, content],
    )
    .map_err(|err| format!("failed to update session search index: {err}"))?;
    Ok(())
}

pub(super) fn rebuild_indexes(conn: &Connection) -> Result<(), String> {
    conn.execute("DELETE FROM checkpoint_index", [])
        .map_err(|err| format!("failed to reset checkpoint index: {err}"))?;
    conn.execute("DELETE FROM sessions_fts", [])
        .map_err(|err| format!("failed to reset session search index: {err}"))?;
    let rows: Vec<(String, String)> = {
        let mut stmt = conn
            .prepare("SELECT id, snapshot_json FROM sessions")
            .map_err(|err| format!("failed to prepare session index scan: {err}"))?;
        let mapped = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|err| format!("failed to read sessions for indexing: {err}"))?;
        let mut out = Vec::new();
        for row in mapped {
            out.push(row.map_err(|err| format!("failed to read session index row: {err}"))?);
        }
        out
    };
    for (id, snapshot_json) in rows {
        let snapshot = match parse_snapshot(&snapshot_json) {
            Ok(snapshot) => snapshot,
            Err(err) => {
                eprintln!("skipped indexing session '{id}': {err}");
                continue;
            }
        };
        let messages = load_messages_for(conn, &id)?;
        replace_checkpoint_index(conn, &id, &snapshot.checkpoints)?;
        replace_search_index(conn, &id, &snapshot, &messages)?;
    }
    Ok(())
}

fn escape_like(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if matches!(ch, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    format!("%{out}%")
}

fn make_snippet(content: &str, title: &str, query: &str) -> String {
    let needle = query.to_lowercase();
    let line = content
        .lines()
        .find(|line| line.to_lowercase().contains(&needle));
    let source = line
        .or_else(|| {
            if title.to_lowercase().contains(&needle) {
                Some(title)
            } else {
                content.lines().find(|line| !line.trim().is_empty())
            }
        })
        .unwrap_or("")
        .trim();
    let mut snippet: String = source.chars().take(160).collect();
    if source.chars().count() > 160 {
        snippet.push_str("...");
    }
    snippet
}

fn row_to_hit(row: &rusqlite::Row<'_>, query: &str) -> rusqlite::Result<SessionSearchHit> {
    let raw_title: String = row.get(1)?;
    let content: String = row.get(8)?;
    Ok(SessionSearchHit {
        id: row.get(0)?,
        title: clean_title(&raw_title),
        mode: row.get(2)?,
        prompt_count: row.get::<_, i64>(3)? as u32,
        timeline_len: row.get::<_, i64>(4)? as usize,
        message_count: row.get::<_, i64>(5)? as usize,
        updated_ms: row.get::<_, i64>(6)? as u64,
        archived: row.get::<_, Option<i64>>(7)?.is_some(),
        snippet: make_snippet(&content, &raw_title, query),
    })
}

pub fn search_sessions(
    sessions_dir: &Path,
    query: &str,
) -> Result<Vec<SessionSearchHit>, String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let conn = open(sessions_dir)?;
    let mut out = Vec::new();
    if trimmed.chars().count() >= 3 {
        let phrase = format!("\"{}\"", trimmed.replace('"', "\"\""));
        let mut stmt = conn
            .prepare(
                "SELECT s.id, s.title, s.mode, s.prompt_count, s.timeline_len,
                        s.message_count, s.updated_at, s.archived_at, sessions_fts.content
                 FROM sessions_fts
                 JOIN sessions s ON s.id = sessions_fts.session_id
                 WHERE sessions_fts MATCH ?1
                 ORDER BY bm25(sessions_fts), s.updated_at DESC
                 LIMIT 50",
            )
            .map_err(|err| format!("failed to prepare session search: {err}"))?;
        let rows = stmt
            .query_map(params![phrase], |row| row_to_hit(row, trimmed))
            .map_err(|err| format!("failed to run session search: {err}"))?;
        for row in rows {
            out.push(row.map_err(|err| format!("failed to read session search row: {err}"))?);
        }
    } else {
        let pattern = escape_like(trimmed);
        let mut stmt = conn
            .prepare(
                "SELECT s.id, s.title, s.mode, s.prompt_count, s.timeline_len,
                        s.message_count, s.updated_at, s.archived_at,
                        COALESCE(f.content, '')
                 FROM sessions s
                 LEFT JOIN sessions_fts f ON f.session_id = s.id
                 WHERE s.title LIKE ?1 ESCAPE '\\'
                    OR COALESCE(f.content, '') LIKE ?1 ESCAPE '\\'
                 ORDER BY s.updated_at DESC
                 LIMIT 50",
            )
            .map_err(|err| format!("failed to prepare short session search: {err}"))?;
        let rows = stmt
            .query_map(params![pattern], |row| row_to_hit(row, trimmed))
            .map_err(|err| format!("failed to run short session search: {err}"))?;
        for row in rows {
            out.push(row.map_err(|err| format!("failed to read session search row: {err}"))?);
        }
    }
    Ok(out)
}

pub fn list_session_checkpoints(
    sessions_dir: &Path,
    session_id: &str,
) -> Result<Vec<CheckpointRecord>, String> {
    let conn = open(sessions_dir)?;
    let mut stmt = conn
        .prepare(
            "SELECT checkpoint_id, turn, label, timeline_len, history_len,
                    tab_id, document_id, revision_id, status
             FROM checkpoint_index WHERE session_id = ?1
             ORDER BY turn ASC, checkpoint_id ASC",
        )
        .map_err(|err| format!("failed to prepare checkpoint index query: {err}"))?;
    let rows = stmt
        .query_map(params![session_id], |row| {
            Ok(CheckpointRecord {
                id: row.get(0)?,
                turn: row.get::<_, i64>(1)? as u32,
                label: row.get(2)?,
                timeline_len: row.get::<_, i64>(3)? as usize,
                history_len: row.get::<_, i64>(4)? as usize,
                tab_id: row.get(5)?,
                document_id: row.get(6)?,
                revision_id: row.get::<_, i64>(7)? as u64,
                status: row.get(8)?,
            })
        })
        .map_err(|err| format!("failed to read checkpoint index: {err}"))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|err| format!("failed to read checkpoint index row: {err}"))?);
    }
    Ok(out)
}
