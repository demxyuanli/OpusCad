//! Background agent job thread: turn and plan execution with panic isolation.

use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

use harness_agent::persistence::save_session;
use harness_agent::{
    confirm_plan as confirm_plan_loop, run_turn, HarnessSnapshot, TimelineEntry,
};
use harness_ai::{ChatMessage, ModelProvider, ProviderConfig};
use tauri::AppHandle;

use super::publish;
use crate::document::SharedDocumentState;
use crate::viewport_tools::{ApprovalRegistry, ViewportTools};

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_string()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "unknown panic".to_string()
    }
}

pub(super) enum AgentJob {
    Turn(String),
    ConfirmPlan,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_agent_job(
    app: AppHandle,
    shared_snapshot: Arc<Mutex<HarnessSnapshot>>,
    shared_messages: Arc<Mutex<Vec<ChatMessage>>>,
    shared_seq: Arc<AtomicU64>,
    shared_host: Arc<Mutex<Option<harness_viz::ViewportHost>>>,
    shared_approvals: Arc<ApprovalRegistry>,
    shared_documents: SharedDocumentState,
    sandbox: PathBuf,
    immediate: HarnessSnapshot,
    history: Vec<ChatMessage>,
    config: ProviderConfig,
    provider: Box<dyn ModelProvider>,
    job: AgentJob,
) -> Result<(), String> {
    let fallback_snapshot = Arc::clone(&shared_snapshot);
    let fallback_seq = Arc::clone(&shared_seq);
    let response = immediate.clone();
    publish(&app, &shared_snapshot, &shared_seq, &immediate);
    let session_directory = sandbox.join("sessions");
    let app_handle = app.clone();
    let spawn_result = std::thread::Builder::new()
        .name("harness-agent".to_string())
        .spawn(move || {
            let mut snapshot = immediate;
            let mut history = history;
            let mut executor =
                ViewportTools::new(shared_host, sandbox, shared_approvals, shared_documents);
            let mut emit = |snap: &HarnessSnapshot| {
                publish(&app_handle, &shared_snapshot, &shared_seq, snap);
            };
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match job {
                AgentJob::Turn(prompt) => run_turn(
                    &mut snapshot,
                    &mut history,
                    &config,
                    provider.as_ref(),
                    &prompt,
                    &mut executor,
                    &mut emit,
                ),
                AgentJob::ConfirmPlan => confirm_plan_loop(
                    &mut snapshot,
                    &mut history,
                    &config,
                    provider.as_ref(),
                    &mut executor,
                    &mut emit,
                ),
            }));
            let failure = match result {
                Ok(Ok(())) => None,
                Ok(Err(err)) => Some(format!("Agent loop failed: {err}")),
                Err(payload) => Some(format!(
                    "Agent loop panicked: {}",
                    panic_message(payload.as_ref())
                )),
            };
            if let Some(message) = failure {
                // A panic can escape while a tool or plan entry is still in
                // flight; finalize those entries so nothing stays spinning.
                for entry in snapshot.timeline.iter_mut() {
                    let in_flight = matches!(entry.kind.as_str(), "tool" | "plan")
                        && matches!(entry.status.as_str(), "running" | "pending");
                    if in_flight {
                        entry.status = "error".to_string();
                        entry.meta = "failed".to_string();
                        entry.output = message.clone();
                    }
                }
                snapshot.busy = false;
                snapshot.push_entry(TimelineEntry {
                    kind: "assistant".to_string(),
                    title: "Agent".to_string(),
                    body: message,
                    status: "error".to_string(),
                    meta: "failed".to_string(),
                    ..Default::default()
                });
            }
            snapshot.busy = false;
            let _ = save_session(&session_directory, &snapshot, &history);
            if let Ok(mut messages) = shared_messages.lock() {
                *messages = history;
            }
            emit(&snapshot);
        });
    if let Err(err) = spawn_result {
        let restored = if let Ok(mut snapshot) = fallback_snapshot.lock() {
            snapshot.busy = false;
            snapshot.clone()
        } else {
            response
        };
        publish(&app, &fallback_snapshot, &fallback_seq, &restored);
        return Err(format!("failed to start agent thread: {err}"));
    }
    Ok(())
}
