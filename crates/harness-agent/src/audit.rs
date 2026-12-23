//! Persistent reproducible audit trail for agent/operator tool actions.
//!
//! Events carry correlation ids (session, turn, tool call, mutation, document,
//! revision, checkpoint, mode, actor), model and tool identity, kernel version,
//! redacted parameters, outcome, reason, and evidence bundle id.

use std::path::Path;

use harness_ai::EgressPolicy;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::logging::{CorrelationIds, LogEvent};

pub const AUDIT_FORMAT_VERSION: u32 = 1;
const MAX_AUDIT_TEXT: usize = 8192;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuditEvent {
    #[serde(default)]
    pub id: i64,
    pub timestamp_ms: u64,
    #[serde(flatten)]
    pub ids: CorrelationIds,
    pub model: String,
    pub tool: String,
    pub kernel_version: String,
    pub parameters: String,
    pub outcome: String,
    pub reason: String,
    #[serde(default)]
    pub evidence_id: Option<String>,
}

impl AuditEvent {
    pub fn redacted(mut self) -> Self {
        let policy = EgressPolicy::default();
        self.ids = redact_ids(&policy, self.ids);
        self.model = policy.redact(&self.model);
        self.tool = policy.redact(&self.tool);
        self.kernel_version = policy.redact(&self.kernel_version);
        self.parameters = truncate_text(&policy.redact(&self.parameters));
        self.outcome = policy.redact(&self.outcome);
        self.reason = truncate_text(&policy.redact(&self.reason));
        self.evidence_id = self.evidence_id.map(|value| policy.redact(&value));
        self
    }
}

fn redact_ids(policy: &EgressPolicy, ids: CorrelationIds) -> CorrelationIds {
    CorrelationIds {
        session_id: policy.redact(&ids.session_id),
        turn_id: policy.redact(&ids.turn_id),
        tool_call_id: policy.redact(&ids.tool_call_id),
        mutation_id: policy.redact(&ids.mutation_id),
        document_id: policy.redact(&ids.document_id),
        revision_id: ids.revision_id,
        checkpoint_id: policy.redact(&ids.checkpoint_id),
        mode: policy.redact(&ids.mode),
        actor: policy.redact(&ids.actor),
        result: policy.redact(&ids.result),
    }
}

fn truncate_text(text: &str) -> String {
    if text.len() <= MAX_AUDIT_TEXT {
        return text.to_string();
    }
    let mut end = MAX_AUDIT_TEXT;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}... [truncated]", &text[..end])
}

pub fn append_event(sessions_dir: &Path, event: &AuditEvent) -> Result<i64, String> {
    let event = event.clone().redacted();
    let conn = crate::session_db::open(sessions_dir)?;
    let json = serde_json::to_string(&event)
        .map_err(|err| format!("failed to encode audit event: {err}"))?;
    insert_with_conn(&conn, &event, &json)
}

fn insert_with_conn(conn: &Connection, event: &AuditEvent, json: &str) -> Result<i64, String> {
    conn.execute(
        "INSERT INTO audit_events (
            timestamp_ms, session_id, turn_id, tool_call_id, mutation_id,
            document_id, revision_id, checkpoint_id, mode, actor,
            model, tool, kernel_version, parameters, outcome, reason,
            evidence_id, event_json
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
        params![
            event.timestamp_ms as i64,
            event.ids.session_id,
            event.ids.turn_id,
            event.ids.tool_call_id,
            event.ids.mutation_id,
            event.ids.document_id,
            event.ids.revision_id as i64,
            event.ids.checkpoint_id,
            event.ids.mode,
            event.ids.actor,
            event.model,
            event.tool,
            event.kernel_version,
            event.parameters,
            event.outcome,
            event.reason,
            event.evidence_id,
            json,
        ],
    )
    .map_err(|err| format!("failed to append audit event: {err}"))?;
    Ok(conn.last_insert_rowid())
}

pub fn list_events(sessions_dir: &Path, limit: usize) -> Result<Vec<AuditEvent>, String> {
    let conn = crate::session_db::open(sessions_dir)?;
    let mut stmt = conn
        .prepare("SELECT id, event_json FROM audit_events ORDER BY id DESC LIMIT ?1")
        .map_err(|err| format!("failed to prepare audit query: {err}"))?;
    let rows = stmt
        .query_map(params![limit.clamp(1, 100_000) as i64], |row| {
            let id: i64 = row.get(0)?;
            let json: String = row.get(1)?;
            Ok((id, json))
        })
        .map_err(|err| format!("failed to query audit events: {err}"))?;
    let mut events = Vec::new();
    for row in rows {
        let (id, json) = row.map_err(|err| format!("failed to read audit row: {err}"))?;
        let mut event: AuditEvent = serde_json::from_str(&json)
            .map_err(|err| format!("failed to decode audit event {id}: {err}"))?;
        event.id = id;
        events.push(event);
    }
    events.reverse();
    Ok(events)
}

pub fn record_log_event(sessions_dir: &Path, event: &AuditEvent) {
    if let Err(err) = append_event(sessions_dir, event) {
        let _ = err;
    }
}

pub fn build_log_event(event: &AuditEvent) -> LogEvent {
    LogEvent {
        timestamp_ms: event.timestamp_ms as u128,
        event: "audit.record".to_string(),
        message: format!(
            "{} {} ({})",
            event.tool, event.outcome, event.ids.tool_call_id
        ),
        ids: event.ids.clone(),
    }
}

/// Render an audit report for export in JSON or Markdown form.
pub fn export_report(sessions_dir: &Path, format: &str) -> Result<String, String> {
    let events = list_events(sessions_dir, 100_000)?;
    let normalized = format.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "" | "json" => {
            let payload = serde_json::json!({
                "format": "opuscad-audit-report",
                "format_version": AUDIT_FORMAT_VERSION,
                "exported_at_ms": crate::session_db::now_ms(),
                "event_count": events.len(),
                "events": events,
            });
            serde_json::to_string_pretty(&payload)
                .map_err(|err| format!("failed to encode audit report: {err}"))
        }
        "md" | "markdown" => {
            let mut report = String::new();
            report.push_str("# OpusCAD Audit Report\n\n");
            report.push_str(&format!("- events: {}\n", events.len()));
            report.push_str(&format!(
                "- exported_at_ms: {}\n\n",
                crate::session_db::now_ms()
            ));
            report.push_str("| time_ms | session | turn | tool_call | mode | actor | tool | model | outcome | reason | evidence |\n");
            report.push_str("| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n");
            for event in &events {
                report.push_str(&format!(
                    "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
                    event.timestamp_ms,
                    escape_md(&event.ids.session_id),
                    escape_md(&event.ids.turn_id),
                    escape_md(&event.ids.tool_call_id),
                    escape_md(&event.ids.mode),
                    escape_md(&event.ids.actor),
                    escape_md(&event.tool),
                    escape_md(&event.model),
                    escape_md(&event.outcome),
                    escape_md(&event.reason),
                    escape_md(event.evidence_id.as_deref().unwrap_or("")),
                ));
            }
            Ok(report)
        }
        other => Err(format!("unsupported audit export format: {other}")),
    }
}

fn escape_md(text: &str) -> String {
    text.replace('|', "\\|").replace(['\r', '\n'], " ")
}
