//! Online backup of the SQLite session database into the sandbox.

use std::fs;
use std::path::Path;

use rusqlite::Connection;

use super::{display_path, open};

#[derive(Clone, Debug)]
pub struct BackupSummary {
    pub path: String,
    pub bytes: u64,
    pub sessions: usize,
    pub archived: usize,
    pub checkpoints: usize,
}

fn verify_backup(dest: &Path) -> Result<(usize, usize, usize), String> {
    let conn = Connection::open(dest)
        .map_err(|err| format!("failed to open backup '{}': {err}", dest.display()))?;
    let integrity: String = conn
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(|err| format!("failed to verify backup integrity: {err}"))?;
    if integrity.to_ascii_lowercase() != "ok" {
        return Err(format!("backup integrity check failed: {integrity}"));
    }
    let sessions: i64 = conn
        .query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))
        .map_err(|err| format!("failed to count backup sessions: {err}"))?;
    let archived: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sessions WHERE archived_at IS NOT NULL",
            [],
            |row| row.get(0),
        )
        .map_err(|err| format!("failed to count backup archives: {err}"))?;
    let checkpoints: i64 = conn
        .query_row("SELECT COUNT(*) FROM checkpoints", [], |row| row.get(0))
        .map_err(|err| format!("failed to count backup checkpoints: {err}"))?;
    Ok((sessions as usize, archived as usize, checkpoints as usize))
}

/// Create a consistent snapshot of the session database with VACUUM INTO.
pub fn backup_database(sessions_dir: &Path, dest: &Path) -> Result<BackupSummary, String> {
    if dest.exists() {
        return Err(format!(
            "backup target already exists: {}",
            dest.display()
        ));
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
    let dest_text = dest.to_string_lossy();
    let sqlite_text = dest_text.strip_prefix(r"\\?\").unwrap_or(&dest_text);
    let escaped = sqlite_text.replace('\'', "''");
    conn.execute_batch(&format!("VACUUM INTO '{escaped}'"))
        .map_err(|err| format!("failed to back up session database: {err}"))?;
    match verify_backup(dest) {
        Ok((sessions, archived, checkpoints)) => {
            let bytes = fs::metadata(dest).map(|meta| meta.len()).unwrap_or(0);
            Ok(BackupSummary {
                path: display_path(dest),
                bytes,
                sessions,
                archived,
                checkpoints,
            })
        }
        Err(err) => {
            let _ = fs::remove_file(dest);
            Err(err)
        }
    }
}
