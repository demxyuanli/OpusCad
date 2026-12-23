//! Audit trail listing and reproducible report export commands.

use std::path::PathBuf;

use harness_agent::audit::{self, AuditEvent};
use serde::Serialize;
use tauri::AppHandle;

use crate::sandbox;

#[derive(Clone, Debug, Serialize)]
pub struct AuditExportResult {
    pub path: String,
    pub format: String,
    pub events: usize,
    pub bytes: usize,
}

fn sessions_dir(app: &AppHandle) -> PathBuf {
    sandbox::sandbox_root(app).join("sessions")
}

pub fn record_operator_event(
    app: &AppHandle,
    tool: &str,
    parameters: &str,
    outcome: &str,
    reason: &str,
) {
    let dir = sessions_dir(app);
    let event = AuditEvent {
        id: 0,
        timestamp_ms: harness_agent::session_db::now_ms(),
        ids: harness_agent::logging::CorrelationIds {
            mode: "operator".to_string(),
            actor: "operator".to_string(),
            result: outcome.to_string(),
            ..Default::default()
        },
        model: "desktop-ui".to_string(),
        tool: tool.to_string(),
        kernel_version: "dogs/occt-rust".to_string(),
        parameters: parameters.to_string(),
        outcome: outcome.to_string(),
        reason: reason.to_string(),
        evidence_id: None,
    };
    let _ = audit::append_event(&dir, &event);
}

#[tauri::command]
pub fn list_audit_events(app: AppHandle, limit: Option<usize>) -> Result<Vec<AuditEvent>, String> {
    audit::list_events(&sessions_dir(&app), limit.unwrap_or(100))
}

#[tauri::command]
pub fn export_audit_report(
    app: AppHandle,
    format: Option<String>,
) -> Result<AuditExportResult, String> {
    let requested = format.unwrap_or_else(|| "json".to_string());
    let normalized = requested.trim().to_ascii_lowercase();
    let (fmt, extension) = match normalized.as_str() {
        "" | "json" => ("json", "json"),
        "md" | "markdown" => ("markdown", "md"),
        other => return Err(format!("unsupported audit export format: {other}")),
    };
    let root = sandbox::ensure_dirs(&sandbox::sandbox_root(&app))?;
    let report = audit::export_report(&root.join("sessions"), fmt)?;
    let file_name = format!(
        "audit-{}.{}",
        harness_agent::session_db::now_ms(),
        extension
    );
    let target = sandbox::resolve_export_path(&root, &file_name)?;
    std::fs::write(&target, report.as_bytes())
        .map_err(|err| format!("failed to write audit report: {err}"))?;
    Ok(AuditExportResult {
        path: format!("exports/{file_name}"),
        format: fmt.to_string(),
        events: audit::list_events(&root.join("sessions"), 100_000)?.len(),
        bytes: report.len(),
    })
}
