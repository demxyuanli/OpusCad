//! Session persistence facade backed by the SQLite session database.

use std::fs;
use std::path::{Path, PathBuf};

use harness_ai::ChatMessage;
use serde::{Deserialize, Serialize};

use crate::session::HarnessSnapshot;
use crate::session_db;

pub const SESSION_FORMAT: &str = "opuscad-harness-session";
pub const LEGACY_SESSION_FORMAT: &str = "3dexplorer-harness-session";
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
    let result = session_db::save_active_session(dir, snapshot, messages);
    crate::logging::log_with_current(
        "session.persisted",
        "session snapshot persisted",
        if result.is_ok() { "succeeded" } else { "failed" },
    );
    result
}

pub fn load_session(dir: &Path) -> Result<Option<(HarnessSnapshot, Vec<ChatMessage>)>, String> {
    session_db::load_active_session(dir)
}

/// Remove the active session conversation while keeping workspace and checkpoints.
pub fn delete_session(dir: &Path) -> Result<bool, String> {
    session_db::delete_active_session(dir)
}

/// Write a session file to an explicit path using the canonical session format.
/// Retained for legacy archive interchange and migration fixtures.
pub fn write_session_file(
    path: &Path,
    snapshot: &HarnessSnapshot,
    messages: &[ChatMessage],
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| {
            format!(
                "failed to create session directory '{}': {err}",
                parent.display()
            )
        })?;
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

/// Read and sanitize a session file from an explicit path.
pub fn read_session_file(path: &Path) -> Result<(HarnessSnapshot, Vec<ChatMessage>), String> {
    let text = fs::read_to_string(path)
        .map_err(|err| format!("failed to read session file '{}': {err}", path.display()))?;
    let mut file: SessionFile = serde_json::from_str(&text)
        .map_err(|err| format!("invalid session file '{}': {err}", path.display()))?;
    if file.format != SESSION_FORMAT && file.format != LEGACY_SESSION_FORMAT {
        return Err(format!("unsupported session format: {}", file.format));
    }
    if file.version > SESSION_VERSION {
        return Err(format!("unsupported session version: {}", file.version));
    }
    file.snapshot.normalize();
    file.snapshot.busy = false;
    let messages = crate::context::sanitize_tool_history(&file.messages);
    Ok((file.snapshot, messages))
}

pub fn session_file_exists(dir: &Path) -> bool {
    session_db::db_path(dir).is_file()
}
