//! Background agent job thread: turn and plan execution with panic isolation.

use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use harness_agent::persistence::save_session;
use harness_agent::{
    confirm_plan_with_cancel as confirm_plan_loop, run_turn_with_cancel, HarnessSnapshot,
    TaskState, TimelineEntry,
};
use harness_ai::{
    cancel_reason_from_message, is_cancelled_message, CancelToken, ChatMessage, ModelProvider,
    ProviderConfig,
};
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

const AGENT_JOB_WATCHDOG_TIMEOUT: Duration = Duration::from_secs(960);

#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_agent_job(
    app: AppHandle,
    shared_snapshot: Arc<Mutex<HarnessSnapshot>>,
    shared_messages: Arc<Mutex<Vec<ChatMessage>>>,
    shared_seq: Arc<AtomicU64>,
    shared_host: Arc<Mutex<Option<harness_viz::ViewportHost>>>,
    shared_approvals: Arc<ApprovalRegistry>,
    cancel_slot: Arc<Mutex<Option<CancelToken>>>,
    shared_documents: SharedDocumentState,
    sandbox: PathBuf,
    immediate: HarnessSnapshot,
    history: Vec<ChatMessage>,
    config: ProviderConfig,
    provider: Box<dyn ModelProvider>,
    cancel: CancelToken,
    job: AgentJob,
) -> Result<(), String> {
    let fallback_snapshot = Arc::clone(&shared_snapshot);
    let fallback_seq = Arc::clone(&shared_seq);
    let response = immediate.clone();
    publish(&app, &shared_snapshot, &shared_seq, &immediate);
    let session_directory = sandbox.join("sessions");
    let app_handle = app.clone();
    let job_done = Arc::new((Mutex::new(false), Condvar::new()));
    let job_done_thread = Arc::clone(&job_done);
    let watchdog_app = app.clone();
    let watchdog_shared = Arc::clone(&shared_snapshot);
    let watchdog_seq = Arc::clone(&shared_seq);
    let watchdog_messages = Arc::clone(&shared_messages);
    let watchdog_cancel = cancel.clone();
    let watchdog_session_dir = session_directory.clone();
    let spawn_result = std::thread::Builder::new()
        .name("harness-agent".to_string())
        .spawn(move || {
            let mut snapshot = immediate;
            let mut history = history;
            let mut executor =
                ViewportTools::new(shared_host, sandbox, shared_approvals, shared_documents);
            executor.set_egress(config.egress.clone());
            // The operation lock is acquired only inside each mutation
            // transaction (prepare -> verify -> present -> commit), never
            // across model streaming or approval waits.
            let mut emit = |snap: &HarnessSnapshot| {
                publish(&app_handle, &shared_snapshot, &shared_seq, snap);
            };
            let job_cancel = cancel.clone();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match job {
                AgentJob::Turn(prompt) => run_turn_with_cancel(
                    &mut snapshot,
                    &mut history,
                    &config,
                    provider.as_ref(),
                    &prompt,
                    &mut executor,
                    &job_cancel,
                    &mut emit,
                ),
                AgentJob::ConfirmPlan => confirm_plan_loop(
                    &mut snapshot,
                    &mut history,
                    &config,
                    provider.as_ref(),
                    &mut executor,
                    &job_cancel,
                    &mut emit,
                ),
            }));
            let mut cancelled_race: Option<String> = None;
            let failure = match result {
                Ok(Ok(())) => None,
                Ok(Err(err)) if is_cancelled_message(&err) => {
                    cancelled_race = Some(cancel_reason_from_message(&err));
                    None
                }
                Ok(Err(err)) => Some(format!("Agent loop failed: {err}")),
                Err(payload) => Some(format!(
                    "Agent loop panicked: {}",
                    panic_message(payload.as_ref())
                )),
            };
            if let Some(reason) = cancelled_race {
                for entry in snapshot.timeline.iter_mut() {
                    if entry.kind == "tool"
                        && matches!(entry.status.as_str(), "running" | "pending")
                    {
                        entry.status = "cancelled".to_string();
                        entry.meta = "cancelled".to_string();
                        entry.output = "Cancelled before completion.".to_string();
                    } else if entry.kind == "plan"
                        && matches!(entry.status.as_str(), "running" | "pending")
                    {
                        entry.status = "cancelled".to_string();
                    }
                }
                snapshot.finish_task(TaskState::Cancelled);
                snapshot.push_entry(TimelineEntry {
                    kind: "assistant".to_string(),
                    title: "Agent".to_string(),
                    body: format!(
                        "Turn cancelled ({reason}). Earlier successful operations are preserved; send a follow-up message to continue."
                    ),
                    status: "cancelled".to_string(),
                    meta: "cancelled".to_string(),
                    ..Default::default()
                });
            }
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
                snapshot.finish_task(TaskState::Failed);
                snapshot.push_entry(TimelineEntry {
                    kind: "assistant".to_string(),
                    title: "Agent".to_string(),
                    body: message,
                    status: "error".to_string(),
                    meta: "failed".to_string(),
                    ..Default::default()
                });
            }
            if snapshot.task_state.is_active() {
                snapshot.finish_task(TaskState::Failed);
            } else {
                snapshot.busy = false;
            }
            if let Ok(mut slot) = cancel_slot.lock() {
                *slot = None;
            }
            let _ = save_session(&session_directory, &snapshot, &history);
            if let Ok(mut messages) = shared_messages.lock() {
                *messages = history;
            }
            emit(&snapshot);
            if let Ok(mut done) = job_done_thread.0.lock() {
                *done = true;
            }
            job_done_thread.1.notify_all();
        });
    if let Err(err) = spawn_result {
        let restored = if let Ok(mut snapshot) = fallback_snapshot.lock() {
            snapshot.finish_task(TaskState::Failed);
            snapshot.clone()
        } else {
            response
        };
        publish(&app, &fallback_snapshot, &fallback_seq, &restored);
        return Err(format!("failed to start agent thread: {err}"));
    }
    let _ = std::thread::Builder::new()
        .name("harness-agent-watchdog".to_string())
        .spawn(move || {
            let (lock, wake) = &*job_done;
            let timed_out = match lock.lock() {
                Ok(guard) => {
                    let (guard, _) = wake
                        .wait_timeout_while(guard, AGENT_JOB_WATCHDOG_TIMEOUT, |done| !*done)
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    !*guard
                }
                Err(_) => false,
            };
            if !timed_out {
                return;
            }
            watchdog_cancel.cancel("task watchdog timed out");
            let finalized = if let Ok(mut shared) = watchdog_shared.lock() {
                if shared.task_state.is_active() {
                    shared.settle_in_flight(
                        "error",
                        "Stopped by the task watchdog after exceeding the turn deadline.",
                    );
                    shared.finish_task(TaskState::Failed);
                    shared.push_entry(TimelineEntry {
                        kind: "assistant".to_string(),
                        title: "Agent".to_string(),
                        body: "Task watchdog finalized this turn as failed after it exceeded the deadline."
                            .to_string(),
                        status: "error".to_string(),
                        meta: "watchdog".to_string(),
                        ..Default::default()
                    });
                    Some(shared.clone())
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(snapshot) = finalized {
                let messages = watchdog_messages
                    .lock()
                    .map(|value| value.clone())
                    .unwrap_or_default();
                let _ = save_session(&watchdog_session_dir, &snapshot, &messages);
                publish(&watchdog_app, &watchdog_shared, &watchdog_seq, &snapshot);
            }
        });
    Ok(())
}
