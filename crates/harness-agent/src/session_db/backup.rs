//! Online backup, inspection, restore, and cleanup of the SQLite session database.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::backup::Backup;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde::Serialize;

use super::{
    display_path, file_ms, load_messages_for, open, parse_snapshot, META_ACTIVE_SESSION,
    SCHEMA_SQL, SCHEMA_VERSION,
};
use crate::transcript::file_stamp;

pub const BACKUP_PREFIX: &str = "session-backup-";
pub const SAFETY_PREFIX: &str = "session-pre-restore-";

const REQUIRED_TABLES: [&str; 6] = [
    "meta",
    "sessions",
    "messages",
    "timeline_entries",
    "workspaces",
    "checkpoints",
];

#[derive(Clone, Debug)]
pub struct BackupSummary {
    pub path: String,
    pub bytes: u64,
    pub sessions: usize,
    pub archived: usize,
    pub checkpoints: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct BackupInfo {
    pub file: String,
    pub relative_path: String,
    pub path: String,
    pub bytes: u64,
    pub modified_ms: u64,
    pub schema_version: i64,
    pub sessions: usize,
    pub archived: usize,
    pub checkpoints: usize,
    pub valid: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RestoreOutcome {
    pub backup_file: String,
    pub safety_file: Option<String>,
    pub sessions: usize,
    pub archived: usize,
    pub checkpoints: usize,
    pub schema_version: i64,
}

struct BackupStats {
    schema_version: i64,
    sessions: usize,
    archived: usize,
    checkpoints: usize,
}

fn validate_backup_file_name(file: &str) -> Result<String, String> {
    let name = file.trim();
    if name.is_empty() || name.len() > 120 {
        return Err(format!("invalid backup file name: '{file}'"));
    }
    if name.contains('/') || name.contains('\\') || name.contains("..") || !name.ends_with(".db") {
        return Err(format!("invalid backup file name: '{file}'"));
    }
    if !name
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
    {
        return Err(format!("invalid backup file name: '{file}'"));
    }
    if !name.starts_with(BACKUP_PREFIX) && !name.starts_with(SAFETY_PREFIX) {
        return Err(format!(
            "backup file name must start with '{BACKUP_PREFIX}' or '{SAFETY_PREFIX}': '{file}'"
        ));
    }
    Ok(name.to_string())
}

fn verify_backup_connection(conn: &Connection) -> Result<BackupStats, String> {
    let integrity: String = conn
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(|err| format!("failed to verify database integrity: {err}"))?;
    if integrity.to_ascii_lowercase() != "ok" {
        return Err(format!("integrity check failed: {integrity}"));
    }
    for table in REQUIRED_TABLES {
        let exists: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
                params![table],
                |row| row.get(0),
            )
            .optional()
            .map_err(|err| format!("failed to inspect database tables: {err}"))?;
        if exists.is_none() {
            return Err(format!("file is missing required table '{table}'"));
        }
    }
    let version_text: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'schema_version'",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|err| format!("failed to read schema version: {err}"))?;
    let schema_version = version_text
        .and_then(|value| value.trim().parse::<i64>().ok())
        .ok_or_else(|| "file is missing schema_version metadata".to_string())?;
    if schema_version < 1 {
        return Err(format!("invalid schema version: {schema_version}"));
    }
    if schema_version > SCHEMA_VERSION {
        return Err(format!(
            "schema version {schema_version} is newer than supported version {SCHEMA_VERSION}"
        ));
    }
    let sessions: i64 = conn
        .query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))
        .map_err(|err| format!("failed to count sessions: {err}"))?;
    let archived: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sessions WHERE archived_at IS NOT NULL",
            [],
            |row| row.get(0),
        )
        .map_err(|err| format!("failed to count archived sessions: {err}"))?;
    let checkpoints: i64 = conn
        .query_row("SELECT COUNT(*) FROM checkpoints", [], |row| row.get(0))
        .map_err(|err| format!("failed to count checkpoints: {err}"))?;
    Ok(BackupStats {
        schema_version,
        sessions: sessions as usize,
        archived: archived as usize,
        checkpoints: checkpoints as usize,
    })
}

fn inspect_backup(path: &Path) -> Result<BackupStats, String> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|err| format!("failed to open backup '{}': {err}", path.display()))?;
    verify_backup_connection(&conn)
}

fn unique_export_path(exports_dir: &Path, prefix: &str) -> PathBuf {
    let stem = format!("{prefix}{}", file_stamp());
    let candidate = exports_dir.join(format!("{stem}.db"));
    if !candidate.exists() {
        return candidate;
    }
    for index in 1..=9999 {
        let next = exports_dir.join(format!("{stem}-{index}.db"));
        if !next.exists() {
            return next;
        }
    }
    exports_dir.join(format!("{stem}-copy.db"))
}

fn sqlite_path_literal(path: &Path) -> String {
    let text = path.to_string_lossy();
    let plain = text.strip_prefix(r"\\?\").unwrap_or(&text);
    plain.replace('\'', "''")
}

/// Create a consistent snapshot of the session database with VACUUM INTO.
pub fn backup_database(sessions_dir: &Path, dest: &Path) -> Result<BackupSummary, String> {
    if dest.exists() {
        return Err(format!("backup target already exists: {}", dest.display()));
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|err| {
            format!(
                "failed to create backup directory '{}': {err}",
                parent.display()
            )
        })?;
    }
    let conn = open(sessions_dir)?;
    let escaped = sqlite_path_literal(dest);
    conn.execute_batch(&format!("VACUUM INTO '{escaped}'"))
        .map_err(|err| format!("failed to back up session database: {err}"))?;
    match inspect_backup(dest) {
        Ok(stats) => {
            let bytes = fs::metadata(dest).map(|meta| meta.len()).unwrap_or(0);
            Ok(BackupSummary {
                path: display_path(dest),
                bytes,
                sessions: stats.sessions,
                archived: stats.archived,
                checkpoints: stats.checkpoints,
            })
        }
        Err(err) => {
            let _ = fs::remove_file(dest);
            Err(format!("backup integrity check failed: {err}"))
        }
    }
}

/// List session backups in the exports directory, newest first, with validation status.
pub fn list_backups(exports_dir: &Path) -> Result<Vec<BackupInfo>, String> {
    if !exports_dir.is_dir() {
        return Ok(Vec::new());
    }
    let entries = fs::read_dir(exports_dir)
        .map_err(|err| format!("failed to read exports directory: {err}"))?;
    let mut backups = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(file) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        if validate_backup_file_name(file).is_err() {
            continue;
        }
        let bytes = fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
        let modified_ms = file_ms(&path);
        match inspect_backup(&path) {
            Ok(stats) => backups.push(BackupInfo {
                file: file.to_string(),
                relative_path: format!("exports/{file}"),
                path: display_path(&path),
                bytes,
                modified_ms,
                schema_version: stats.schema_version,
                sessions: stats.sessions,
                archived: stats.archived,
                checkpoints: stats.checkpoints,
                valid: true,
                error: None,
            }),
            Err(err) => backups.push(BackupInfo {
                file: file.to_string(),
                relative_path: format!("exports/{file}"),
                path: display_path(&path),
                bytes,
                modified_ms,
                schema_version: 0,
                sessions: 0,
                archived: 0,
                checkpoints: 0,
                valid: false,
                error: Some(err),
            }),
        }
    }
    backups.sort_by(|left, right| {
        right
            .modified_ms
            .cmp(&left.modified_ms)
            .then_with(|| right.file.cmp(&left.file))
    });
    Ok(backups)
}

fn copy_backup_into_live(sessions_dir: &Path, src_path: &Path) -> Result<BackupStats, String> {
    let src = Connection::open_with_flags(src_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|err| format!("failed to open backup '{}': {err}", src_path.display()))?;
    let mut conn = open(sessions_dir)?;
    {
        let backup = Backup::new(&src, &mut conn)
            .map_err(|err| format!("failed to start backup restore: {err}"))?;
        backup
            .run_to_completion(5, Duration::from_millis(0), None)
            .map_err(|err| format!("failed to restore session backup: {err}"))?;
    }
    conn.execute_batch(SCHEMA_SQL)
        .map_err(|err| format!("failed to ensure session schema after restore: {err}"))?;
    super::migrate::ensure_migrated(sessions_dir, &mut conn)?;
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
    verify_backup_connection(&conn)
}

/// Validate a backup and return the active workspace JSON it contains, if any.
pub fn preview_backup_active_workspace(
    exports_dir: &Path,
    file: &str,
) -> Result<Option<String>, String> {
    let name = validate_backup_file_name(file)?;
    let src_path = exports_dir.join(&name);
    if !src_path.is_file() {
        return Err(format!("session backup '{name}' was not found"));
    }
    inspect_backup(&src_path)?;
    let conn = Connection::open_with_flags(&src_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|err| format!("failed to open backup '{name}': {err}"))?;
    let active_id: Option<String> = match super::meta_get_conn(&conn, META_ACTIVE_SESSION)? {
        Some(id) => Some(id),
        None => conn
            .query_row(
                "SELECT id FROM sessions WHERE archived_at IS NULL
                 ORDER BY updated_at DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|err| format!("failed to read active session from backup: {err}"))?,
    };
    if let Some(id) = active_id {
        let snapshot_json: Option<String> = conn
            .query_row(
                "SELECT snapshot_json FROM sessions WHERE id = ?1 AND archived_at IS NULL",
                params![id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|err| format!("failed to read active session snapshot from backup: {err}"))?;
        if let Some(snapshot_json) = snapshot_json {
            parse_snapshot(&snapshot_json)
                .map_err(|err| format!("invalid active session snapshot in backup: {err}"))?;
            load_messages_for(&conn, &id)
                .map_err(|err| format!("invalid active session messages in backup: {err}"))?;
        }
    }
    conn.query_row(
        "SELECT workspace_json FROM workspaces WHERE slot = 'active'",
        [],
        |row| row.get::<_, String>(0),
    )
    .optional()
    .map_err(|err| format!("failed to read workspace snapshot from backup: {err}"))
}

/// Replace the live session database with a validated backup, keeping a safety copy first.
pub fn restore_backup(
    sessions_dir: &Path,
    exports_dir: &Path,
    file: &str,
) -> Result<RestoreOutcome, String> {
    let name = validate_backup_file_name(file)?;
    let src_path = exports_dir.join(&name);
    if !src_path.is_file() {
        return Err(format!("session backup '{name}' was not found"));
    }
    inspect_backup(&src_path)?;
    fs::create_dir_all(exports_dir)
        .map_err(|err| format!("failed to create exports directory: {err}"))?;
    let safety_file = if super::db_path(sessions_dir).is_file() {
        let safety_path = unique_export_path(exports_dir, SAFETY_PREFIX);
        let safety_name = safety_path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("session-pre-restore.db")
            .to_string();
        let conn = open(sessions_dir)?;
        let escaped = sqlite_path_literal(&safety_path);
        conn.execute_batch(&format!("VACUUM INTO '{escaped}'"))
            .map_err(|err| format!("failed to back up current database before restore: {err}"))?;
        if let Err(err) = inspect_backup(&safety_path) {
            let _ = fs::remove_file(&safety_path);
            return Err(format!("pre-restore safety backup failed validation: {err}"));
        }
        Some(safety_name)
    } else {
        None
    };
    match copy_backup_into_live(sessions_dir, &src_path) {
        Ok(stats) => Ok(RestoreOutcome {
            backup_file: name,
            safety_file,
            sessions: stats.sessions,
            archived: stats.archived,
            checkpoints: stats.checkpoints,
            schema_version: stats.schema_version,
        }),
        Err(err) => {
            if let Some(safety) = safety_file.as_deref() {
                let _ = copy_backup_into_live(sessions_dir, &exports_dir.join(safety));
            }
            Err(err)
        }
    }
}

/// Roll the live database back to a pre-restore safety backup.
pub fn rollback_to_safety(
    sessions_dir: &Path,
    exports_dir: &Path,
    safety_file: &str,
) -> Result<(), String> {
    let name = validate_backup_file_name(safety_file)?;
    let src_path = exports_dir.join(&name);
    if !src_path.is_file() {
        return Err(format!("session backup '{name}' was not found"));
    }
    inspect_backup(&src_path)?;
    copy_backup_into_live(sessions_dir, &src_path).map(|_| ())
}

/// Delete a single session backup file from the exports directory.
pub fn delete_backup(exports_dir: &Path, file: &str) -> Result<(), String> {
    let name = validate_backup_file_name(file)?;
    let path = exports_dir.join(&name);
    if !path.is_file() {
        return Err(format!("session backup '{name}' was not found"));
    }
    fs::remove_file(&path)
        .map_err(|err| format!("failed to delete session backup '{name}': {err}"))
}
