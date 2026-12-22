//! Archived conversation storage under sandbox/sessions/archive.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use harness_ai::ChatMessage;
use serde::Serialize;

use crate::persistence::{read_session_file, write_session_file};
use crate::transcript::file_stamp;
use crate::HarnessSnapshot;

pub const ARCHIVE_DIR_NAME: &str = "archive";
const SESSION_FILE_NAME: &str = "session.json";
const WORKSPACE_FILE_NAME: &str = "workspace.json";
const CHECKPOINT_DIR_NAME: &str = "checkpoints";

pub struct ArchivedSession {
    pub snapshot: HarnessSnapshot,
    pub messages: Vec<ChatMessage>,
    pub workspace: Option<String>,
    pub checkpoint_dir: Option<PathBuf>,
    /// Directory archives own the active checkpoint set; legacy flat archives do not.
    pub authoritative_checkpoints: bool,
}

/// Prepared checkpoint file restore with enough prior state to roll back.
pub struct CheckpointRestore {
    target_dir: PathBuf,
    files: Vec<(String, Vec<u8>)>,
    backups: Vec<(PathBuf, Option<Vec<u8>>)>,
    stale: Vec<PathBuf>,
}

impl CheckpointRestore {
    /// Write archived checkpoint files and remove stale active checkpoint files.
    /// On failure, revert every file touched by this restore so the active
    /// checkpoint set stays unchanged.
    pub fn apply(&mut self) -> Result<(), String> {
        if self.files.is_empty() && self.stale.is_empty() {
            return Ok(());
        }
        if let Err(err) = fs::create_dir_all(&self.target_dir) {
            return Err(format!("failed to create checkpoint directory: {err}"));
        }
        for (id, bytes) in &self.files {
            let target = self.target_dir.join(format!("{id}.json"));
            if let Err(err) = fs::write(&target, bytes) {
                self.rollback();
                return Err(format!("failed to restore checkpoint '{id}': {err}"));
            }
        }
        for path in &self.stale {
            if let Err(err) = fs::remove_file(path) {
                self.rollback();
                let name = path
                    .file_name()
                    .and_then(|value| value.to_str())
                    .unwrap_or("checkpoint");
                return Err(format!("failed to remove stale checkpoint '{name}': {err}"));
            }
        }
        Ok(())
    }

    /// Revert every checkpoint file touched by a previous `apply`.
    pub fn rollback(&self) {
        for (path, prior) in &self.backups {
            match prior {
                Some(bytes) => {
                    let _ = fs::write(path, bytes);
                }
                None => {
                    let _ = fs::remove_file(path);
                }
            }
        }
    }

    /// Consume the restore once the surrounding transaction has committed.
    pub fn commit(mut self) {
        self.backups.clear();
        self.stale.clear();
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

fn archive_dir(sessions_dir: &Path) -> PathBuf {
    sessions_dir.join(ARCHIVE_DIR_NAME)
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 120
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
}

fn modified_ms(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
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
    let title = snapshot.title.trim();
    SessionSummary {
        id,
        title: if title.is_empty() {
            "Untitled session".to_string()
        } else {
            title.to_string()
        },
        mode: snapshot.mode.as_str().to_string(),
        prompt_count: snapshot.prompt_count,
        timeline_len: snapshot.timeline.len(),
        message_count: messages.len(),
        updated_ms,
    }
}

fn copy_checkpoints_into_archive(
    sessions_dir: &Path,
    entry_dir: &Path,
    snapshot: &HarnessSnapshot,
) -> Result<(), String> {
    let source_dir = sessions_dir.join("checkpoints");
    let target_dir = entry_dir.join(CHECKPOINT_DIR_NAME);
    for checkpoint in &snapshot.checkpoints {
        if !valid_id(&checkpoint.id) {
            continue;
        }
        let file_name = format!("{}.json", checkpoint.id);
        let source = source_dir.join(&file_name);
        if !source.is_file() {
            continue;
        }
        fs::create_dir_all(&target_dir)
            .map_err(|err| format!("failed to create archive checkpoint directory: {err}"))?;
        let target = target_dir.join(&file_name);
        fs::copy(&source, &target).map_err(|err| {
            format!(
                "failed to archive checkpoint '{}': {err}",
                checkpoint.id
            )
        })?;
    }
    Ok(())
}

fn checkpoint_file_id(path: &Path) -> Option<String> {
    if !path.is_file() || path.extension().and_then(|value| value.to_str()) != Some("json") {
        return None;
    }
    let stem = path.file_stem().and_then(|value| value.to_str())?;
    if !valid_id(stem) || !stem.to_ascii_uppercase().starts_with("CP-") {
        return None;
    }
    Some(stem.to_string())
}

/// Read archived checkpoint files and snapshot the current target files without
/// modifying the active checkpoint directory yet. When `source_dir` is `None`
/// the archive owns an empty checkpoint set, so all managed active checkpoints
/// become stale. Unrelated files in the checkpoint directory are left untouched.
pub fn prepare_checkpoint_restore(
    sessions_dir: &Path,
    source_dir: Option<&Path>,
) -> Result<CheckpointRestore, String> {
    let target_dir = sessions_dir.join("checkpoints");
    let mut files = Vec::new();
    if let Some(source_dir) = source_dir {
        let entries = fs::read_dir(source_dir)
            .map_err(|err| format!("failed to read archived checkpoints: {err}"))?;
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(id) = checkpoint_file_id(&path) else {
                continue;
            };
            let bytes = fs::read(&path)
                .map_err(|err| format!("failed to read archived checkpoint '{id}': {err}"))?;
            files.push((id, bytes));
        }
    }
    let archived_ids: BTreeSet<String> = files
        .iter()
        .map(|(id, _)| id.to_ascii_lowercase())
        .collect();
    let mut backups = Vec::new();
    for (id, _) in &files {
        let target = target_dir.join(format!("{id}.json"));
        let prior = if target.is_file() {
            Some(
                fs::read(&target)
                    .map_err(|err| format!("failed to back up checkpoint '{id}': {err}"))?,
            )
        } else {
            None
        };
        backups.push((target, prior));
    }
    let mut stale = Vec::new();
    if target_dir.is_dir() {
        let entries = fs::read_dir(&target_dir)
            .map_err(|err| format!("failed to list active checkpoints: {err}"))?;
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(id) = checkpoint_file_id(&path) else {
                continue;
            };
            if archived_ids.contains(&id.to_ascii_lowercase()) {
                continue;
            }
            let prior = fs::read(&path)
                .map_err(|err| format!("failed to back up stale checkpoint '{id}': {err}"))?;
            backups.push((path.clone(), Some(prior)));
            stale.push(path);
        }
    }
    Ok(CheckpointRestore {
        target_dir,
        files,
        backups,
        stale,
    })
}

/// Atomically claim a unique archive entry directory, never reusing an id that
/// already exists as a directory or as a legacy flat `<id>.json` file.
fn claim_archive_entry(dir: &Path, base: &str) -> Result<(String, PathBuf), String> {
    let mut counter: u32 = 1;
    loop {
        let id = if counter == 1 {
            base.to_string()
        } else {
            format!("{base}-{counter}")
        };
        if dir.join(format!("{id}.json")).exists() {
            counter = counter
                .checked_add(1)
                .ok_or_else(|| "archive id counter overflowed".to_string())?;
            continue;
        }
        let entry_dir = dir.join(&id);
        match fs::create_dir(&entry_dir) {
            Ok(()) => return Ok((id, entry_dir)),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                counter = counter
                    .checked_add(1)
                    .ok_or_else(|| "archive id counter overflowed".to_string())?;
            }
            Err(err) => {
                return Err(format!(
                    "failed to create archive entry '{}': {err}",
                    display_path(&entry_dir)
                ));
            }
        }
    }
}

/// Persist a copy of the active conversation, workspace snapshot, and checkpoints.
/// The entry directory is claimed atomically; any write failure removes the
/// partially written entry so no incomplete archive is left behind.
pub fn archive_session(
    sessions_dir: &Path,
    snapshot: &HarnessSnapshot,
    messages: &[ChatMessage],
    workspace_json: Option<&str>,
) -> Result<SessionSummary, String> {
    let dir = archive_dir(sessions_dir);
    fs::create_dir_all(&dir)
        .map_err(|err| format!("failed to create session archive directory: {err}"))?;
    let base = format!("{}-{}", file_stamp(), slug(&snapshot.title));
    let (id, entry_dir) = claim_archive_entry(&dir, &base)?;
    let session_path = entry_dir.join(SESSION_FILE_NAME);
    let result = (|| -> Result<u64, String> {
        write_session_file(&session_path, snapshot, messages)?;
        if let Some(text) = workspace_json {
            let workspace_path = entry_dir.join(WORKSPACE_FILE_NAME);
            fs::write(&workspace_path, text)
                .map_err(|err| format!("failed to write archived workspace: {err}"))?;
        }
        copy_checkpoints_into_archive(sessions_dir, &entry_dir, snapshot)?;
        let meta = fs::metadata(&session_path)
            .map_err(|err| format!("failed to read archived session metadata: {err}"))?;
        Ok(modified_ms(&meta))
    })();
    match result {
        Ok(updated_ms) => Ok(summary_from(id, snapshot, messages, updated_ms)),
        Err(err) => {
            let _ = fs::remove_dir_all(&entry_dir);
            Err(err)
        }
    }
}

/// Load an archived conversation by id without modifying the active session.
/// Checkpoint files are restored separately through `prepare_checkpoint_restore`.
pub fn restore_archived(sessions_dir: &Path, id: &str) -> Result<ArchivedSession, String> {
    if !valid_id(id) {
        return Err(format!("invalid archived session id: '{id}'"));
    }
    let root = archive_dir(sessions_dir);
    let entry_dir = root.join(id);
    let session_path = entry_dir.join(SESSION_FILE_NAME);
    let legacy_path = root.join(format!("{id}.json"));
    if session_path.is_file() {
        let (snapshot, messages) = read_session_file(&session_path)?;
        let workspace_path = entry_dir.join(WORKSPACE_FILE_NAME);
        let workspace = if workspace_path.is_file() {
            Some(
                fs::read_to_string(&workspace_path)
                    .map_err(|err| format!("failed to read archived workspace: {err}"))?,
            )
        } else {
            None
        };
        let checkpoint_dir = entry_dir.join(CHECKPOINT_DIR_NAME);
        Ok(ArchivedSession {
            snapshot,
            messages,
            workspace,
            checkpoint_dir: if checkpoint_dir.is_dir() {
                Some(checkpoint_dir)
            } else {
                None
            },
            authoritative_checkpoints: true,
        })
    } else if legacy_path.is_file() {
        let (snapshot, messages) = read_session_file(&legacy_path)?;
        Ok(ArchivedSession {
            snapshot,
            messages,
            workspace: None,
            checkpoint_dir: None,
            authoritative_checkpoints: false,
        })
    } else {
        Err(format!("archived session '{id}' was not found"))
    }
}

/// List archived sessions, newest first, together with active session metadata.
pub fn list_history(
    sessions_dir: &Path,
    active: &HarnessSnapshot,
) -> Result<SessionHistory, String> {
    let dir = archive_dir(sessions_dir);
    fs::create_dir_all(&dir)
        .map_err(|err| format!("failed to create session archive directory: {err}"))?;
    let mut archived = Vec::new();
    let entries = fs::read_dir(&dir)
        .map_err(|err| format!("failed to list session archive directory: {err}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let Some(id) = path.file_name().and_then(|value| value.to_str()).map(str::to_string)
            else {
                continue;
            };
            if !valid_id(&id) {
                continue;
            }
            let session_path = path.join(SESSION_FILE_NAME);
            if !session_path.is_file() {
                continue;
            }
            let Ok((snapshot, messages)) = read_session_file(&session_path) else {
                continue;
            };
            let updated = fs::metadata(&session_path)
                .map(|meta| modified_ms(&meta))
                .unwrap_or(0);
            archived.push(summary_from(id, &snapshot, &messages, updated));
            continue;
        }
        if !path.is_file() || path.extension().and_then(|value| value.to_str()) != Some("json") {
            continue;
        }
        let Some(id) = path.file_stem().and_then(|value| value.to_str()).map(str::to_string)
        else {
            continue;
        };
        if !valid_id(&id) {
            continue;
        }
        let Ok((snapshot, messages)) = read_session_file(&path) else {
            continue;
        };
        let updated = entry
            .metadata()
            .map(|meta| modified_ms(&meta))
            .unwrap_or(0);
        archived.push(summary_from(id, &snapshot, &messages, updated));
    }
    archived.sort_by(|a, b| b.updated_ms.cmp(&a.updated_ms).then_with(|| b.id.cmp(&a.id)));
    let title = active.title.trim();
    Ok(SessionHistory {
        active_title: if title.is_empty() {
            "Untitled session".to_string()
        } else {
            title.to_string()
        },
        active_mode: active.mode.as_str().to_string(),
        active_prompt_count: active.prompt_count,
        active_timeline_len: active.timeline.len(),
        archived,
        directory: display_path(&dir),
    })
}

/// Delete a single archived session directory (or legacy archive file).
pub fn delete_archived(sessions_dir: &Path, id: &str) -> Result<(), String> {
    if !valid_id(id) {
        return Err(format!("invalid archived session id: '{id}'"));
    }
    let root = archive_dir(sessions_dir);
    let entry_dir = root.join(id);
    if entry_dir.is_dir() && entry_dir.join(SESSION_FILE_NAME).is_file() {
        fs::remove_dir_all(&entry_dir)
            .map_err(|err| format!("failed to delete archived session '{id}': {err}"))?;
        return Ok(());
    }
    let legacy = root.join(format!("{id}.json"));
    if legacy.is_file() {
        fs::remove_file(&legacy)
            .map_err(|err| format!("failed to delete archived session '{id}': {err}"))?;
        return Ok(());
    }
    Err(format!("archived session '{id}' was not found"))
}

/// Delete every archived session and return how many were removed.
pub fn clear_archived(sessions_dir: &Path) -> Result<usize, String> {
    let dir = archive_dir(sessions_dir);
    if !dir.is_dir() {
        return Ok(0);
    }
    let entries = fs::read_dir(&dir)
        .map_err(|err| format!("failed to list session archive directory: {err}"))?;
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let Some(id) = path.file_name().and_then(|value| value.to_str()) else {
                continue;
            };
            if !valid_id(id) || !path.join(SESSION_FILE_NAME).is_file() {
                continue;
            }
            if fs::remove_dir_all(&path).is_ok() {
                removed += 1;
            }
            continue;
        }
        if !path.is_file() {
            continue;
        }
        let Some(id) = path.file_stem().and_then(|value| value.to_str()) else {
            continue;
        };
        if path.extension().and_then(|value| value.to_str()) != Some("json") || !valid_id(id) {
            continue;
        }
        if fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}
