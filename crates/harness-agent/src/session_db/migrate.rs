//! One-time import of legacy JSON session files into the SQLite session database.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection};

use super::{
    checkpoint_meta_from_payload, file_ms, meta_get_conn, meta_set_conn,
    normalize_checkpoint_status, now_ms, replace_messages, replace_timeline_entries,
    save_workspace_slot, upsert_checkpoint_row, upsert_session_row, ACTIVE_SCOPE,
    ACTIVE_WORKSPACE_SLOT, META_ACTIVE_SESSION, META_SCHEMA_VERSION, SCHEMA_VERSION,
};

#[derive(Default)]
struct Cleanup {
    files: Vec<PathBuf>,
    dirs: Vec<PathBuf>,
}

impl Cleanup {
    fn run(self, sessions_dir: &Path) {
        for path in self.files {
            let _ = fs::remove_file(path);
        }
        for path in self.dirs {
            let _ = fs::remove_dir_all(path);
        }
        let _ = fs::remove_dir(sessions_dir.join("archive"));
        let _ = fs::remove_dir(sessions_dir.join("checkpoints"));
    }
}

fn mtime_or_now(path: &Path) -> u64 {
    let ms = file_ms(path);
    if ms == 0 {
        now_ms()
    } else {
        ms
    }
}

fn checkpoint_file_id(path: &Path) -> Option<String> {
    if !path.is_file() || path.extension().and_then(|value| value.to_str()) != Some("json") {
        return None;
    }
    let stem = path.file_stem().and_then(|value| value.to_str())?;
    if !crate::session_store::valid_id(stem) || !stem.to_ascii_uppercase().starts_with("CP-") {
        return None;
    }
    Some(stem.to_string())
}

fn import_checkpoint_dir(
    conn: &Connection,
    dir: &Path,
    scope: &str,
    cleanup: &mut Cleanup,
) -> Result<(), String> {
    if !dir.is_dir() {
        return Ok(());
    }
    let entries = fs::read_dir(dir).map_err(|err| {
        format!(
            "failed to read legacy checkpoint directory '{}': {err}",
            dir.display()
        )
    })?;
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(id) = checkpoint_file_id(&path) else {
            continue;
        };
        let Ok(payload) = fs::read_to_string(&path) else {
            eprintln!("skipped unreadable legacy checkpoint '{}'", path.display());
            continue;
        };
        upsert_checkpoint_row(conn, scope, &id, &payload, mtime_or_now(&path))?;
        cleanup.files.push(path);
    }
    Ok(())
}

fn import_active_session(
    conn: &Connection,
    sessions_dir: &Path,
    cleanup: &mut Cleanup,
) -> Result<(), String> {
    let path = sessions_dir.join("session.json");
    if !path.is_file() {
        return Ok(());
    }
    match crate::persistence::read_session_file(&path) {
        Ok((mut snapshot, messages)) => {
            snapshot.busy = false;
            let id = snapshot.session_id.clone();
            let updated = mtime_or_now(&path);
            upsert_session_row(
                conn,
                &id,
                &snapshot,
                &messages,
                None,
                false,
                updated,
                updated,
            )?;
            replace_messages(conn, &id, &messages)?;
            replace_timeline_entries(conn, &id, &snapshot.timeline)?;
            meta_set_conn(conn, META_ACTIVE_SESSION, &id)?;
            cleanup.files.push(path);
        }
        Err(err) => eprintln!("skipped legacy session.json during migration: {err}"),
    }
    Ok(())
}

fn import_active_workspace(
    conn: &Connection,
    sessions_dir: &Path,
    cleanup: &mut Cleanup,
) -> Result<(), String> {
    let path = sessions_dir.join("workspace.json");
    if !path.is_file() {
        return Ok(());
    }
    match fs::read_to_string(&path) {
        Ok(text) => {
            save_workspace_slot(conn, ACTIVE_WORKSPACE_SLOT, &text)?;
            cleanup.files.push(path);
        }
        Err(err) => eprintln!("skipped legacy workspace.json during migration: {err}"),
    }
    Ok(())
}

fn import_archive_dir(
    conn: &Connection,
    archive_dir: &Path,
    cleanup: &mut Cleanup,
) -> Result<(), String> {
    if !archive_dir.is_dir() {
        return Ok(());
    }
    let entries = fs::read_dir(archive_dir)
        .map_err(|err| format!("failed to read legacy archive directory: {err}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let Some(id) = path
                .file_name()
                .and_then(|value| value.to_str())
                .map(str::to_string)
            else {
                continue;
            };
            if !crate::session_store::valid_id(&id) {
                continue;
            }
            let session_path = path.join("session.json");
            if !session_path.is_file() {
                continue;
            }
            match crate::persistence::read_session_file(&session_path) {
                Ok((mut snapshot, messages)) => {
                    snapshot.busy = false;
                    let updated = mtime_or_now(&session_path);
                    upsert_session_row(
                        conn,
                        &id,
                        &snapshot,
                        &messages,
                        Some(updated),
                        true,
                        updated,
                        updated,
                    )?;
                    replace_messages(conn, &id, &messages)?;
                    replace_timeline_entries(conn, &id, &snapshot.timeline)?;
                    let workspace_path = path.join("workspace.json");
                    if let Ok(text) = fs::read_to_string(&workspace_path) {
                        save_workspace_slot(conn, &id, &text)?;
                        cleanup.files.push(workspace_path);
                    }
                    import_checkpoint_dir(conn, &path.join("checkpoints"), &id, cleanup)?;
                    cleanup.dirs.push(path);
                }
                Err(err) => eprintln!("skipped legacy archive '{id}' during migration: {err}"),
            }
            continue;
        }
        if !path.is_file() || path.extension().and_then(|value| value.to_str()) != Some("json") {
            continue;
        }
        let Some(id) = path
            .file_stem()
            .and_then(|value| value.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        if !crate::session_store::valid_id(&id) {
            continue;
        }
        match crate::persistence::read_session_file(&path) {
            Ok((mut snapshot, messages)) => {
                snapshot.busy = false;
                let updated = mtime_or_now(&path);
                upsert_session_row(
                    conn,
                    &id,
                    &snapshot,
                    &messages,
                    Some(updated),
                    false,
                    updated,
                    updated,
                )?;
                replace_messages(conn, &id, &messages)?;
                replace_timeline_entries(conn, &id, &snapshot.timeline)?;
                cleanup.files.push(path);
            }
            Err(err) => eprintln!(
                "skipped legacy archive file '{}' during migration: {err}",
                path.display()
            ),
        }
    }
    Ok(())
}

fn import_legacy(
    sessions_dir: &Path,
    conn: &Connection,
    cleanup: &mut Cleanup,
) -> Result<(), String> {
    import_active_session(conn, sessions_dir, cleanup)?;
    import_active_workspace(conn, sessions_dir, cleanup)?;
    import_checkpoint_dir(conn, &sessions_dir.join("checkpoints"), ACTIVE_SCOPE, cleanup)?;
    import_archive_dir(conn, &sessions_dir.join("archive"), cleanup)?;
    Ok(())
}

fn column_exists(conn: &Connection, table: &str, column: &str) -> Result<bool, String> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|err| format!("failed to inspect schema for '{table}': {err}"))?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|err| format!("failed to read columns for '{table}': {err}"))?;
    for row in rows {
        let name = row.map_err(|err| format!("failed to read column name for '{table}': {err}"))?;
        if name.eq_ignore_ascii_case(column) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn ensure_column(
    conn: &Connection,
    table: &str,
    column: &str,
    definition: &str,
) -> Result<(), String> {
    if column_exists(conn, table, column)? {
        return Ok(());
    }
    conn.execute_batch(&format!(
        "ALTER TABLE {table} ADD COLUMN {column} {definition}"
    ))
    .map_err(|err| format!("failed to add column '{column}' to '{table}': {err}"))
}

fn ensure_checkpoint_columns(conn: &Connection) -> Result<(), String> {
    for (column, definition) in [
        ("tab_id", "TEXT NOT NULL DEFAULT ''"),
        ("document_id", "TEXT NOT NULL DEFAULT ''"),
        ("revision_id", "INTEGER NOT NULL DEFAULT 0"),
        ("status", "TEXT NOT NULL DEFAULT 'saved'"),
    ] {
        ensure_column(conn, "checkpoints", column, definition)?;
    }
    for (column, definition) in [
        ("tab_id", "TEXT NOT NULL DEFAULT ''"),
        ("document_id", "TEXT NOT NULL DEFAULT ''"),
        ("revision_id", "INTEGER NOT NULL DEFAULT 0"),
        ("status", "TEXT NOT NULL DEFAULT 'saved'"),
    ] {
        ensure_column(conn, "checkpoint_index", column, definition)?;
    }
    Ok(())
}

fn ensure_checkpoint_indexes(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_checkpoints_scope_tab
            ON checkpoints(scope, tab_id);
         CREATE INDEX IF NOT EXISTS idx_checkpoints_scope_document
            ON checkpoints(scope, document_id, revision_id);
         CREATE INDEX IF NOT EXISTS idx_checkpoint_index_scope
            ON checkpoint_index(session_id, tab_id, document_id, revision_id);",
    )
    .map_err(|err| format!("failed to create checkpoint scope indexes: {err}"))
}

fn backfill_checkpoint_metadata(conn: &Connection) -> Result<(), String> {
    let rows: Vec<(String, String, String, String, i64, String, String)> = {
        let mut stmt = conn
            .prepare(
                "SELECT scope, checkpoint_id, tab_id, document_id, revision_id, status, payload_json
                 FROM checkpoints",
            )
            .map_err(|err| format!("failed to prepare checkpoint backfill: {err}"))?;
        let mapped = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                ))
            })
            .map_err(|err| format!("failed to read checkpoints for backfill: {err}"))?;
        let mut out = Vec::new();
        for row in mapped {
            out.push(row.map_err(|err| format!("failed to read checkpoint backfill row: {err}"))?);
        }
        out
    };
    for (scope, id, tab_id, document_id, revision_id, status, payload) in rows {
        let parsed = checkpoint_meta_from_payload(&payload);
        let next_tab = if tab_id.trim().is_empty() {
            if parsed.tab_id.trim().is_empty() {
                "1".to_string()
            } else {
                parsed.tab_id
            }
        } else {
            tab_id
        };
        let next_document = if document_id.trim().is_empty() {
            parsed.document_id
        } else {
            document_id
        };
        let next_revision = if revision_id <= 0 {
            parsed.revision_id as i64
        } else {
            revision_id
        };
        let next_status = normalize_checkpoint_status(&status);
        conn.execute(
            "UPDATE checkpoints SET tab_id = ?1, document_id = ?2, revision_id = ?3, status = ?4
             WHERE scope = ?5 AND checkpoint_id = ?6",
            params![
                next_tab,
                next_document,
                next_revision,
                next_status,
                scope,
                id
            ],
        )
        .map_err(|err| format!("failed to backfill checkpoint '{id}': {err}"))?;
    }
    Ok(())
}

pub(super) fn ensure_migrated(sessions_dir: &Path, conn: &mut Connection) -> Result<(), String> {
    let current = meta_get_conn(conn, META_SCHEMA_VERSION)?
        .and_then(|value| value.trim().parse::<i64>().ok())
        .unwrap_or(0);
    if current >= SCHEMA_VERSION {
        return Ok(());
    }
    let mut cleanup = Cleanup::default();
    {
        let tx = conn
            .transaction()
            .map_err(|err| format!("failed to start session migration: {err}"))?;
        ensure_checkpoint_columns(&tx)?;
        ensure_column(&tx, "evidence_bundles", "target_json", "TEXT")?;
        if current == 0 {
            import_legacy(sessions_dir, &tx, &mut cleanup)?;
        }
        backfill_checkpoint_metadata(&tx)?;
        ensure_checkpoint_indexes(&tx)?;
        super::index::rebuild_indexes(&tx)?;
        meta_set_conn(&tx, META_SCHEMA_VERSION, &SCHEMA_VERSION.to_string())?;
        tx.commit()
            .map_err(|err| format!("failed to commit session migration: {err}"))?;
    }
    if current == 0 {
        cleanup.run(sessions_dir);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session_db::{
        load_checkpoint_meta, recover_interrupted_checkpoints, save_checkpoint_scoped,
        CheckpointMeta, CHECKPOINT_STATUS_FAILED, CHECKPOINT_STATUS_RESTORING,
        CHECKPOINT_STATUS_SAVED,
    };

    fn temp_sessions_dir(label: &str) -> PathBuf {
        let stamp = now_ms();
        std::env::temp_dir().join(format!("opuscad-test-{label}-{}-{stamp}", std::process::id()))
    }

    #[test]
    fn migrates_v2_checkpoint_schema_and_backfills_scope() {
        let dir = temp_sessions_dir("migrate-v2");
        fs::create_dir_all(&dir).expect("create temp dir");
        {
            let conn = Connection::open(super::super::db_path(&dir)).expect("open legacy db");
            conn.execute_batch(
                "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 CREATE TABLE checkpoints (
                    scope TEXT NOT NULL,
                    checkpoint_id TEXT NOT NULL,
                    payload_json TEXT NOT NULL,
                    updated_at INTEGER NOT NULL,
                    PRIMARY KEY (scope, checkpoint_id)
                 );
                 CREATE TABLE checkpoint_index (
                    session_id TEXT NOT NULL,
                    checkpoint_id TEXT NOT NULL,
                    turn INTEGER NOT NULL,
                    label TEXT NOT NULL,
                    timeline_len INTEGER NOT NULL,
                    history_len INTEGER NOT NULL,
                    PRIMARY KEY (session_id, checkpoint_id)
                 );
                 INSERT INTO meta (key, value) VALUES ('schema_version', '2');
                 INSERT INTO checkpoints (scope, checkpoint_id, payload_json, updated_at)
                 VALUES ('active', 'CP-01', '{\"document_id\":\"doc-a\",\"revision_id\":7}', 1);",
            )
            .expect("seed legacy schema");
        }
        let opened = super::super::open(&dir).expect("open migrated db");
        drop(opened);
        let meta = load_checkpoint_meta(&dir, ACTIVE_SCOPE, "CP-01")
            .expect("load meta")
            .expect("checkpoint exists");
        assert_eq!(meta.tab_id, "1");
        assert_eq!(meta.document_id, "doc-a");
        assert_eq!(meta.revision_id, 7);
        assert_eq!(meta.status, CHECKPOINT_STATUS_SAVED);
        let conn = super::super::open(&dir).expect("reopen migrated db");
        let version = meta_get_conn(&conn, META_SCHEMA_VERSION)
            .expect("read schema version")
            .expect("schema version exists");
        assert_eq!(version, SCHEMA_VERSION.to_string());
        let tab_column: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('checkpoint_index') WHERE name = 'tab_id'",
                [],
                |row| row.get(0),
            )
            .expect("inspect checkpoint_index columns");
        assert_eq!(tab_column, 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn recovers_interrupted_checkpoint_restore_status() {
        let dir = temp_sessions_dir("recover-status");
        fs::create_dir_all(&dir).expect("create temp dir");
        let meta = CheckpointMeta {
            tab_id: "2".to_string(),
            document_id: "doc-b".to_string(),
            revision_id: 3,
            status: CHECKPOINT_STATUS_RESTORING.to_string(),
        };
        save_checkpoint_scoped(&dir, ACTIVE_SCOPE, "CP-03", &meta, "{}")
            .expect("save restoring checkpoint");
        let recovered = recover_interrupted_checkpoints(&dir).expect("recover statuses");
        assert_eq!(recovered, 1);
        let stored = load_checkpoint_meta(&dir, ACTIVE_SCOPE, "CP-03")
            .expect("load meta")
            .expect("checkpoint exists");
        assert_eq!(stored.status, CHECKPOINT_STATUS_FAILED);
        let _ = fs::remove_dir_all(&dir);
    }
}
