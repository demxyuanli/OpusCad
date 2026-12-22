//! One-time import of legacy JSON session files into the SQLite session database.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::{
    file_ms, meta_get_conn, meta_set_conn, now_ms, replace_messages, replace_timeline_entries,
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
        if current == 0 {
            import_legacy(sessions_dir, &tx, &mut cleanup)?;
        }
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
