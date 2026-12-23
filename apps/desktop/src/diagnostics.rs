//! Diagnostic export of redacted structured logs.

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::AppHandle;

use crate::sandbox;

#[derive(Debug, Serialize)]
pub struct DiagnosticExport {
    pub relative_path: String,
    pub bytes: u64,
    pub lines: u64,
}

#[tauri::command]
pub fn export_diagnostics(app: AppHandle) -> Result<DiagnosticExport, String> {
    let root = sandbox::ensure_dirs(&sandbox::sandbox_root(&app))?;
    let source = root.join("logs").join("events.jsonl");
    let raw = fs::read_to_string(&source).unwrap_or_default();
    let policy = harness_ai::EgressPolicy::default();
    let mut redacted = String::new();
    let mut lines = 0u64;
    for line in raw.lines() {
        if line.trim().is_empty() {
            continue;
        }
        redacted.push_str(&policy.redact(line));
        redacted.push('\n');
        lines += 1;
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    let exports = root.join("exports");
    let target = sandbox::unique_target(
        &exports,
        &format!("diagnostics-{stamp}.jsonl"),
    );
    fs::write(&target, redacted.as_bytes())
        .map_err(|err| format!("failed to write diagnostic export: {err}"))?;
    let file_name = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("diagnostics.jsonl")
        .to_string();
    Ok(DiagnosticExport {
        relative_path: format!("exports/{file_name}"),
        bytes: redacted.len() as u64,
        lines,
    })
}
