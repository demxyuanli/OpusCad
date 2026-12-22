//! Session and checkpoint persistence on disk.

use std::fs;
use std::path::{Path, PathBuf};

use harness_ai::ChatMessage;
use serde::{Deserialize, Serialize};

use crate::session::HarnessSnapshot;

pub const SESSION_FORMAT: &str = "3dexplorer-harness-session";
pub const SESSION_VERSION: u32 = 1;
pub const SESSION_FILE_NAME: &str = "session.json";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionFile {
    pub format: String,
    pub version: u32,
    pub snapshot: HarnessSnapshot,
    pub messages: Vec<ChatMessage>,
}

pub fn session_file_path(dir: &Path) -> PathBuf {
    dir.join(SESSION_FILE_NAME)
}

pub fn save_session(
    dir: &Path,
    snapshot: &HarnessSnapshot,
    messages: &[ChatMessage],
) -> Result<String, String> {
    fs::create_dir_all(dir)
        .map_err(|err| format!("failed to create session directory '{}': {err}", dir.display()))?;
    let path = session_file_path(dir);
    write_session_file(&path, snapshot, messages)?;
    Ok(path.to_string_lossy().into_owned())
}

/// Write a session file to an explicit path using the canonical session format.
pub fn write_session_file(
    path: &Path,
    snapshot: &HarnessSnapshot,
    messages: &[ChatMessage],
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create session directory '{}': {err}", parent.display()))?;
    }
    let file = SessionFile {
        format: SESSION_FORMAT.to_string(),
        version: SESSION_VERSION,
        snapshot: snapshot.clone(),
        messages: messages.to_vec(),
    };
    let mut text = serde_json::to_string_pretty(&file)
        .map_err(|err| format!("failed to encode session file: {err}"))?;
    text.push('\n');
    fs::write(path, text)
        .map_err(|err| format!("failed to write session file '{}': {err}", path.display()))
}

pub fn load_session(dir: &Path) -> Result<Option<(HarnessSnapshot, Vec<ChatMessage>)>, String> {
    let path = session_file_path(dir);
    if !path.is_file() {
        return Ok(None);
    }
    read_session_file(&path).map(Some)
}

/// Read and sanitize a session file from an explicit path.
pub fn read_session_file(path: &Path) -> Result<(HarnessSnapshot, Vec<ChatMessage>), String> {
    let text = fs::read_to_string(path)
        .map_err(|err| format!("failed to read session file '{}': {err}", path.display()))?;
    let mut file: SessionFile = serde_json::from_str(&text)
        .map_err(|err| format!("invalid session file '{}': {err}", path.display()))?;
    if file.format != SESSION_FORMAT {
        return Err(format!("unsupported session format: {}", file.format));
    }
    if file.version > SESSION_VERSION {
        return Err(format!("unsupported session version: {}", file.version));
    }
    file.snapshot.normalize();
    file.snapshot.busy = false;
    if file.snapshot.pending_plan.take().is_some() {
        if let Some(entry) = file
            .snapshot
            .timeline
            .iter_mut()
            .rev()
            .find(|entry| entry.kind == "plan" && entry.status == "pending")
        {
            entry.status = "error".to_string();
            entry.body = "Plan was pending when the session was saved; resend the request.".to_string();
        }
    }
    let messages = crate::context::sanitize_tool_history(&file.messages);
    Ok((file.snapshot, messages))
}

pub fn session_file_exists(dir: &Path) -> bool {
    session_file_path(dir).is_file()
}

/// Remove the active session file if present.
pub fn delete_session(dir: &Path) -> Result<bool, String> {
    let path = session_file_path(dir);
    if !path.is_file() {
        return Ok(false);
    }
    fs::remove_file(&path)
        .map_err(|err| format!("failed to delete session file '{}': {err}", path.display()))?;
    Ok(true)
}
