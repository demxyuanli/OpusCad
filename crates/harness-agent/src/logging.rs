//! Structured JSON-line logging with end-to-end correlation ids.

use std::cell::RefCell;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use harness_ai::EgressPolicy;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct CorrelationIds {
    pub session_id: String,
    pub turn_id: String,
    pub tool_call_id: String,
    pub mutation_id: String,
    pub document_id: String,
    pub revision_id: u64,
    pub checkpoint_id: String,
    pub mode: String,
    pub actor: String,
    pub result: String,
}

impl CorrelationIds {
    pub fn with_tool(&self, tool_call_id: &str, mutation_id: &str) -> Self {
        let mut next = self.clone();
        next.tool_call_id = tool_call_id.to_string();
        next.mutation_id = mutation_id.to_string();
        next.result.clear();
        next
    }

    pub fn for_document(&self, document_id: &str, revision_id: u64) -> Self {
        let mut next = self.clone();
        next.document_id = document_id.to_string();
        next.revision_id = revision_id;
        next
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LogEvent {
    pub timestamp_ms: u128,
    pub event: String,
    pub message: String,
    #[serde(flatten)]
    pub ids: CorrelationIds,
}

impl LogEvent {
    pub fn new(event: &str, message: &str, ids: &CorrelationIds) -> Self {
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis())
            .unwrap_or(0);
        Self {
            timestamp_ms,
            event: event.to_string(),
            message: message.to_string(),
            ids: ids.clone(),
        }
    }
}

thread_local! {
    static CURRENT_IDS: RefCell<CorrelationIds> = RefCell::new(CorrelationIds::default());
}

static LOG_FILE: OnceLock<Mutex<Option<File>>> = OnceLock::new();

pub fn current_ids() -> CorrelationIds {
    CURRENT_IDS.with(|slot| slot.borrow().clone())
}

pub fn set_current_ids(ids: CorrelationIds) {
    CURRENT_IDS.with(|slot| *slot.borrow_mut() = ids);
}

pub fn update_current_ids(update: impl FnOnce(&mut CorrelationIds)) {
    CURRENT_IDS.with(|slot| update(&mut slot.borrow_mut()));
}

pub fn clear_current_ids() {
    set_current_ids(CorrelationIds::default());
}

pub fn init_log_file(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create log directory: {err}"))?;
    }
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|err| format!("failed to open structured log '{}': {err}", path.display()))?;
    let slot = LOG_FILE.get_or_init(|| Mutex::new(None));
    let mut guard = slot
        .lock()
        .map_err(|_| "structured log lock poisoned".to_string())?;
    *guard = Some(file);
    Ok(())
}

/// Serialize one redacted JSON-line event. Public for diagnostics and tests.
pub fn format_event_line(event: &LogEvent) -> String {
    let policy = EgressPolicy::default();
    let mut sanitized = event.clone();
    sanitized.message = policy.redact(&event.message);
    sanitized.ids.session_id = policy.redact(&event.ids.session_id);
    sanitized.ids.turn_id = policy.redact(&event.ids.turn_id);
    sanitized.ids.tool_call_id = policy.redact(&event.ids.tool_call_id);
    sanitized.ids.mutation_id = policy.redact(&event.ids.mutation_id);
    sanitized.ids.document_id = policy.redact(&event.ids.document_id);
    sanitized.ids.checkpoint_id = policy.redact(&event.ids.checkpoint_id);
    sanitized.ids.mode = policy.redact(&event.ids.mode);
    sanitized.ids.actor = policy.redact(&event.ids.actor);
    sanitized.ids.result = policy.redact(&event.ids.result);
    serde_json::to_string(&sanitized).unwrap_or_else(|_| "{\"event\":\"log_serialize_error\"}".to_string())
}

pub fn emit_event(event: &str, message: &str, ids: &CorrelationIds) {
    let line = format_event_line(&LogEvent::new(event, message, ids));
    if let Some(slot) = LOG_FILE.get() {
        if let Ok(mut guard) = slot.lock() {
            if let Some(file) = guard.as_mut() {
                let _ = writeln!(file, "{line}");
                let _ = file.flush();
            }
        }
    }
    if std::env::var_os("OPUSCAD_LOG_STDERR").is_some() {
        eprintln!("{line}");
    }
}

pub fn log_with_current(event: &str, message: &str, result: &str) {
    let mut ids = current_ids();
    if !result.is_empty() {
        ids.result = result.to_string();
    }
    emit_event(event, message, &ids);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structured_line_contains_correlation_fields_and_redacts_secrets() {
        let ids = CorrelationIds {
            session_id: "session-1".to_string(),
            turn_id: "turn-2".to_string(),
            tool_call_id: "call-3".to_string(),
            mutation_id: "mut-4".to_string(),
            document_id: "doc-5".to_string(),
            revision_id: 6,
            checkpoint_id: "CP-01".to_string(),
            mode: "build".to_string(),
            actor: "agent".to_string(),
            result: "succeeded".to_string(),
        };
        let line = format_event_line(&LogEvent::new(
            "tool.finished",
            "api_key=sk-secret123456 user@example.com at /home/user/project",
            &ids,
        ));
        let parsed: serde_json::Value = serde_json::from_str(&line).expect("valid json line");
        assert_eq!(parsed["event"], "tool.finished");
        assert_eq!(parsed["session_id"], "session-1");
        assert_eq!(parsed["turn_id"], "turn-2");
        assert_eq!(parsed["tool_call_id"], "call-3");
        assert_eq!(parsed["mutation_id"], "mut-4");
        assert_eq!(parsed["document_id"], "doc-5");
        assert_eq!(parsed["revision_id"], 6);
        assert_eq!(parsed["checkpoint_id"], "CP-01");
        assert_eq!(parsed["mode"], "build");
        assert_eq!(parsed["actor"], "agent");
        assert_eq!(parsed["result"], "succeeded");
        let message = parsed["message"].as_str().unwrap_or("");
        assert!(!message.contains("sk-secret123456"));
        assert!(!message.contains("user@example.com"));
        assert!(message.contains("<email>"));
        assert!(message.contains("<path>"));
    }
}
