//! Tauri host for the agent loop: provider settings, task spawning, and events.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use harness_agent::persistence::save_session;
use harness_agent::session_store;
use harness_agent::{
    reject_plan as reject_plan_loop, rewind_to_checkpoint as rewind_session, AgentMode,
    ApprovalDecision, HarnessSnapshot, TaskState,
};
use harness_ai::{
    probe_openai, CancelToken, ChatMessage, ProviderConfig, ProviderConfigInput, ProviderProbe,
    PublicProviderConfig,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};

use crate::document::SharedDocumentState;
use crate::sandbox::sandbox_root;
use crate::viewport_tools::{ApprovalRegistry, ViewportTools};
use crate::ViewportState;

pub const HARNESS_EVENT: &str = "harness-event";

pub struct AgentState {
    pub snapshot: Arc<Mutex<HarnessSnapshot>>,
    pub messages: Arc<Mutex<Vec<ChatMessage>>>,
    pub config: Arc<Mutex<ProviderConfig>>,
    pub seq: Arc<AtomicU64>,
    pub approvals: Arc<ApprovalRegistry>,
    pub cancel: Arc<Mutex<Option<CancelToken>>>,
}

impl AgentState {
    pub fn new(config: ProviderConfig) -> Self {
        let mut snapshot = HarnessSnapshot::new();
        snapshot.set_planner(&config.provider_label());
        Self {
            snapshot: Arc::new(Mutex::new(snapshot)),
            messages: Arc::new(Mutex::new(Vec::new())),
            config: Arc::new(Mutex::new(config)),
            seq: Arc::new(AtomicU64::new(0)),
            approvals: Arc::new(ApprovalRegistry::new()),
            cancel: Arc::new(Mutex::new(None)),
        }
    }

    pub fn restore(config: ProviderConfig, snapshot: HarnessSnapshot, messages: Vec<ChatMessage>) -> Self {
        Self {
            snapshot: Arc::new(Mutex::new(snapshot)),
            messages: Arc::new(Mutex::new(messages)),
            config: Arc::new(Mutex::new(config)),
            seq: Arc::new(AtomicU64::new(0)),
            approvals: Arc::new(ApprovalRegistry::new()),
            cancel: Arc::new(Mutex::new(None)),
        }
    }
}

pub(crate) fn session_dir(app: &AppHandle) -> PathBuf {
    sandbox_root(app).join("sessions")
}

pub(crate) fn persist_session(app: &AppHandle, snapshot: &HarnessSnapshot, messages: &[ChatMessage]) {
    let _ = save_session(&session_dir(app), snapshot, messages);
}

#[derive(Debug, Deserialize)]
pub struct ApprovalInput {
    pub approval_id: u64,
    pub approved: bool,
    pub reason: Option<String>,
}

#[tauri::command]
pub fn confirm_tool_call(agent: State<'_, AgentState>, input: ApprovalInput) -> Result<bool, String> {
    let decision = if input.approved {
        ApprovalDecision::Approved
    } else {
        let reason = input
            .reason
            .filter(|text| !text.trim().is_empty())
            .unwrap_or_else(|| "rejected by user".to_string());
        ApprovalDecision::deny(reason)
    };
    Ok(agent.approvals.resolve(input.approval_id, decision))
}

#[derive(Clone, Serialize)]
struct AgentEventPayload {
    seq: u64,
    snapshot: HarnessSnapshot,
}

pub(crate) fn publish(
    app: &AppHandle,
    shared: &Arc<Mutex<HarnessSnapshot>>,
    seq: &Arc<AtomicU64>,
    snapshot: &HarnessSnapshot,
) {
    if let Ok(mut guard) = shared.lock() {
        *guard = snapshot.clone();
    }
    let next = seq.fetch_add(1, Ordering::Relaxed) + 1;
    let payload = AgentEventPayload {
        seq: next,
        snapshot: snapshot.clone(),
    };
    let _ = app.emit(HARNESS_EVENT, payload);
}

mod export;
mod jobs;
mod provider;

pub use export::ConversationExport;
pub use provider::load_provider_config;
use jobs::{spawn_agent_job, AgentJob};
use provider::{build_provider, save_provider_config};

#[tauri::command]
pub fn get_harness_state(agent: State<'_, AgentState>) -> Result<HarnessSnapshot, String> {
    let snapshot = agent
        .snapshot
        .lock()
        .map_err(|_| "agent state lock poisoned".to_string())?;
    Ok(snapshot.clone())
}

#[tauri::command]
pub fn get_provider_config(agent: State<'_, AgentState>) -> Result<PublicProviderConfig, String> {
    let config = agent
        .config
        .lock()
        .map_err(|_| "provider config lock poisoned".to_string())?;
    Ok(config.to_public())
}

#[tauri::command]
pub fn configure_provider(
    app: AppHandle,
    agent: State<'_, AgentState>,
    input: ProviderConfigInput,
) -> Result<PublicProviderConfig, String> {
    {
        let snapshot = agent
            .snapshot
            .lock()
            .map_err(|_| "agent state lock poisoned".to_string())?;
        if snapshot.busy {
            return Err("cannot change the model provider while the agent is running".to_string());
        }
    }
    let next = {
        let config = agent
            .config
            .lock()
            .map_err(|_| "provider config lock poisoned".to_string())?;
        let next = config.merge_input(&input);
        next.validate()?;
        next
    };
    save_provider_config(&app, &next)?;
    {
        let mut config = agent
            .config
            .lock()
            .map_err(|_| "provider config lock poisoned".to_string())?;
        *config = next.clone();
    }
    let updated_snapshot = {
        let mut snapshot = agent
            .snapshot
            .lock()
            .map_err(|_| "agent state lock poisoned".to_string())?;
        snapshot.set_planner(&next.provider_label());
        snapshot.clone()
    };
    publish(&app, &agent.snapshot, &agent.seq, &updated_snapshot);
    Ok(next.to_public())
}

#[tauri::command]
pub async fn test_provider(
    agent: State<'_, AgentState>,
    input: ProviderConfigInput,
) -> Result<ProviderProbe, String> {
    let next = {
        let config = agent
            .config
            .lock()
            .map_err(|_| "provider config lock poisoned".to_string())?;
        let next = config.merge_input(&input);
        next.validate()?;
        next
    };
    if !next.is_openai() {
        return Ok(ProviderProbe {
            ok: true,
            endpoint: "in-process".to_string(),
            model: "local deterministic fallback".to_string(),
            latency_ms: 0,
            message: "Local planner is ready; no network request is required.".to_string(),
        });
    }
    tauri::async_runtime::spawn_blocking(move || probe_openai(&next))
        .await
        .map_err(|err| format!("provider probe task failed: {err}"))?
}

#[tauri::command]
pub fn new_session(
    app: AppHandle,
    agent: State<'_, AgentState>,
    documents: State<'_, SharedDocumentState>,
) -> Result<HarnessSnapshot, String> {
    let previous_snapshot = {
        let snapshot = agent
            .snapshot
            .lock()
            .map_err(|_| "agent state lock poisoned".to_string())?;
        if snapshot.busy {
            return Err("cannot start a new session while the agent is running".to_string());
        }
        snapshot.clone()
    };
    let previous_messages = agent
        .messages
        .lock()
        .map_err(|_| "agent messages lock poisoned".to_string())?
        .clone();
    if previous_snapshot.prompt_count > 0 {
        let workspace_json = documents.snapshot_workspace_json().ok();
        let _ = session_store::archive_session(
            &session_dir(&app),
            &previous_snapshot,
            &previous_messages,
            workspace_json.as_deref(),
        );
    }
    let planner = {
        agent
            .config
            .lock()
            .map_err(|_| "provider config lock poisoned".to_string())?
            .provider_label()
    };
    let mut fresh = HarnessSnapshot::new();
    fresh.set_planner(&planner);
    {
        let mut messages = agent
            .messages
            .lock()
            .map_err(|_| "agent messages lock poisoned".to_string())?;
        messages.clear();
    }
    persist_session(&app, &fresh, &[]);
    publish(&app, &agent.snapshot, &agent.seq, &fresh);
    Ok(fresh)
}

pub(crate) fn ensure_idle(agent: &State<'_, AgentState>, action: &str) -> Result<HarnessSnapshot, String> {
    let snapshot = agent
        .snapshot
        .lock()
        .map_err(|_| "agent state lock poisoned".to_string())?;
    if snapshot.busy {
        return Err(format!("cannot {action} while the agent is running"));
    }
    Ok(snapshot.clone())
}

#[tauri::command]
pub fn set_agent_mode(
    app: AppHandle,
    agent: State<'_, AgentState>,
    mode: String,
) -> Result<HarnessSnapshot, String> {
    let parsed = AgentMode::parse(&mode)
        .ok_or_else(|| format!("unknown agent mode '{mode}'; use ask, plan, build, or inspect"))?;
    let updated = {
        let mut snapshot = agent
            .snapshot
            .lock()
            .map_err(|_| "agent state lock poisoned".to_string())?;
        if snapshot.busy {
            return Err("cannot change agent mode while the agent is running".to_string());
        }
        snapshot.mode = parsed;
        snapshot.clone()
    };
    let history = agent
        .messages
        .lock()
        .map_err(|_| "agent messages lock poisoned".to_string())?
        .clone();
    persist_session(&app, &updated, &history);
    publish(&app, &agent.snapshot, &agent.seq, &updated);
    Ok(updated)
}

fn plan_conflict_message(
    expected_document: &str,
    expected_revision: u64,
    expected_tab: &str,
    active_identity: Option<&(String, u64)>,
    active_tab: &str,
) -> Option<String> {
    let expected_identity = if expected_document.is_empty() && expected_revision == 0 {
        None
    } else {
        Some((expected_document.to_string(), expected_revision))
    };
    let tab_conflict = !expected_tab.is_empty() && active_tab != expected_tab;
    if active_identity.cloned() == expected_identity && !tab_conflict {
        return None;
    }
    let expected_label = expected_identity
        .as_ref()
        .map(|(id, revision)| format!("{id}@{revision}"))
        .unwrap_or_else(|| "no active document".to_string());
    let active_label = active_identity
        .map(|(id, revision)| format!("{id}@{revision}"))
        .unwrap_or_else(|| "no active document".to_string());
    Some(format!(
        "{}: plan was prepared for {} (tab {}), but the active model is {} (tab {}). Rewind to the plan checkpoint or reject the plan and resend after re-reading the current model.",
        crate::document::STALE_REVISION,
        expected_label,
        if expected_tab.is_empty() { "?" } else { expected_tab },
        active_label,
        if active_tab.is_empty() { "?" } else { active_tab },
    ))
}

#[tauri::command]
pub fn confirm_plan_command(
    app: AppHandle,
    agent: State<'_, AgentState>,
    viewport: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
) -> Result<HarnessSnapshot, String> {
    let (pending_plan_id, pending_tab, pending_document, pending_revision) = {
        let snapshot = agent
            .snapshot
            .lock()
            .map_err(|_| "agent state lock poisoned".to_string())?;
        if snapshot.busy {
            return Err("agent is already running".to_string());
        }
        let pending = snapshot
            .pending_plan
            .as_ref()
            .ok_or_else(|| "there is no pending plan to confirm".to_string())?;
        (
            pending.plan_id,
            pending.tab_id.clone(),
            pending.document_id.clone(),
            pending.expected_revision,
        )
    };
    let active_tab = documents
        .active_tab_id()
        .map(|id| id.to_string())
        .unwrap_or_default();
    let active_identity = documents.active_identity().ok().flatten();
    if let Some(message) = plan_conflict_message(
        &pending_document,
        pending_revision,
        &pending_tab,
        active_identity.as_ref(),
        &active_tab,
    ) {
        let updated = {
            let mut snapshot = agent
                .snapshot
                .lock()
                .map_err(|_| "agent state lock poisoned".to_string())?;
            snapshot.update_entry(pending_plan_id, |entry| {
                entry.body = message.clone();
                entry.status = "pending".to_string();
            });
            snapshot.task_state = TaskState::PendingPlan;
            snapshot.clone()
        };
        publish(&app, &agent.snapshot, &agent.seq, &updated);
        return Err(message);
    }
    let config = {
        agent
            .config
            .lock()
            .map_err(|_| "provider config lock poisoned".to_string())?
            .clone()
    };
    config.validate()?;
    let provider = build_provider(&config)?;
    let (immediate, history) = {
        let mut snapshot = agent
            .snapshot
            .lock()
            .map_err(|_| "agent state lock poisoned".to_string())?;
        if snapshot.busy {
            return Err("agent is already running".to_string());
        }
        let still_pending = snapshot
            .pending_plan
            .as_ref()
            .map(|pending| pending.plan_id == pending_plan_id)
            .unwrap_or(false);
        if !still_pending {
            return Err("the pending plan changed or was cleared".to_string());
        }
        if !snapshot.begin_task(TaskState::Running) {
            return Err("agent is already running".to_string());
        }
        snapshot.set_planner(&provider.describe());
        let history = agent
            .messages
            .lock()
            .map_err(|_| "agent messages lock poisoned".to_string())?
            .clone();
        (snapshot.clone(), history)
    };
    let cancel = CancelToken::new();
    {
        let mut slot = agent
            .cancel
            .lock()
            .map_err(|_| "agent cancel lock poisoned".to_string())?;
        *slot = Some(cancel.clone());
    }
    if let Err(err) = spawn_agent_job(
        app.clone(),
        Arc::clone(&agent.snapshot),
        Arc::clone(&agent.messages),
        Arc::clone(&agent.seq),
        Arc::clone(&viewport.host),
        Arc::clone(&agent.approvals),
        Arc::clone(&agent.cancel),
        Arc::clone(&documents),
        sandbox_root(&app),
        immediate.clone(),
        history,
        config,
        provider,
        cancel,
        AgentJob::ConfirmPlan,
    ) {
        if let Ok(mut slot) = agent.cancel.lock() {
            *slot = None;
        }
        return Err(err);
    }
    Ok(immediate)
}

#[tauri::command]
pub fn reject_plan_command(
    app: AppHandle,
    agent: State<'_, AgentState>,
) -> Result<HarnessSnapshot, String> {
    let mut snapshot = agent
        .snapshot
        .lock()
        .map_err(|_| "agent state lock poisoned".to_string())?
        .clone();
    if snapshot.busy {
        return Err("cannot reject a plan while the agent is running".to_string());
    }
    let mut history = agent
        .messages
        .lock()
        .map_err(|_| "agent messages lock poisoned".to_string())?
        .clone();
    let mut emit = |_snap: &HarnessSnapshot| {};
    reject_plan_loop(&mut snapshot, &mut history, &mut emit)?;
    {
        let mut guard = agent
            .snapshot
            .lock()
            .map_err(|_| "agent state lock poisoned".to_string())?;
        *guard = snapshot.clone();
    }
    if let Ok(mut guard) = agent.messages.lock() {
        *guard = history.clone();
    }
    persist_session(&app, &snapshot, &history);
    publish(&app, &agent.snapshot, &agent.seq, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub fn rewind_checkpoint(
    app: AppHandle,
    agent: State<'_, AgentState>,
    viewport: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
    checkpoint_id: String,
) -> Result<HarnessSnapshot, String> {
    let mut snapshot = agent
        .snapshot
        .lock()
        .map_err(|_| "agent state lock poisoned".to_string())?
        .clone();
    if snapshot.busy {
        return Err("cannot rewind while the agent is busy".to_string());
    }
    let mut history = agent
        .messages
        .lock()
        .map_err(|_| "agent messages lock poisoned".to_string())?
        .clone();
    let mut executor = ViewportTools::new(
        Arc::clone(&viewport.host),
        sandbox_root(&app),
        Arc::clone(&agent.approvals),
        Arc::clone(&documents),
    );
    let mut emit = |_snap: &HarnessSnapshot| {};
    if let Err(err) = rewind_session(
        &mut snapshot,
        &mut history,
        &checkpoint_id,
        &mut executor,
        &mut emit,
    ) {
        if let Ok(mut guard) = agent.snapshot.lock() {
            *guard = snapshot.clone();
        }
        persist_session(&app, &snapshot, &history);
        publish(&app, &agent.snapshot, &agent.seq, &snapshot);
        return Err(err);
    }
    {
        let mut guard = agent
            .snapshot
            .lock()
            .map_err(|_| "agent state lock poisoned".to_string())?;
        *guard = snapshot.clone();
    }
    if let Ok(mut guard) = agent.messages.lock() {
        *guard = history.clone();
    }
    persist_session(&app, &snapshot, &history);
    publish(&app, &agent.snapshot, &agent.seq, &snapshot);
    Ok(snapshot)
}
fn launch_prompt_turn(
    app: AppHandle,
    agent: &AgentState,
    viewport: &ViewportState,
    documents: &SharedDocumentState,
    prompt: String,
) -> Result<HarnessSnapshot, String> {
    let prompt = prompt.trim().to_string();
    if prompt.is_empty() {
        return Err("prompt is empty".to_string());
    }
    let config = {
        agent
            .config
            .lock()
            .map_err(|_| "provider config lock poisoned".to_string())?
            .clone()
    };
    config.validate()?;
    let provider = build_provider(&config)?;
    let immediate = {
        let mut snapshot = agent
            .snapshot
            .lock()
            .map_err(|_| "agent state lock poisoned".to_string())?;
        if snapshot.busy {
            return Err("agent is already running".to_string());
        }
        if snapshot.pending_plan.is_some() {
            return Err("confirm or reject the pending plan before starting another turn".to_string());
        }
        if !snapshot.begin_task(TaskState::Running) {
            return Err("agent is already running".to_string());
        }
        snapshot.set_planner(&provider.describe());
        snapshot.clone()
    };
    let history = {
        agent
            .messages
            .lock()
            .map_err(|_| "agent messages lock poisoned".to_string())?
            .clone()
    };
    let cancel = CancelToken::new();
    {
        let mut slot = agent
            .cancel
            .lock()
            .map_err(|_| "agent cancel lock poisoned".to_string())?;
        *slot = Some(cancel.clone());
    }
    if let Err(err) = spawn_agent_job(
        app.clone(),
        Arc::clone(&agent.snapshot),
        Arc::clone(&agent.messages),
        Arc::clone(&agent.seq),
        Arc::clone(&viewport.host),
        Arc::clone(&agent.approvals),
        Arc::clone(&agent.cancel),
        Arc::clone(documents),
        sandbox_root(&app),
        immediate.clone(),
        history,
        config,
        provider,
        cancel,
        AgentJob::Turn(prompt),
    ) {
        if let Ok(mut slot) = agent.cancel.lock() {
            *slot = None;
        }
        return Err(err);
    }
    Ok(immediate)
}

#[tauri::command]
pub fn submit_prompt(
    app: AppHandle,
    agent: State<'_, AgentState>,
    viewport: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
    prompt: String,
) -> Result<HarnessSnapshot, String> {
    launch_prompt_turn(app, agent.inner(), viewport.inner(), documents.inner(), prompt)
}

/// Retry the last user request as a fresh turn against the current revision.
#[tauri::command]
pub fn retry_last_turn(
    app: AppHandle,
    agent: State<'_, AgentState>,
    viewport: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
) -> Result<HarnessSnapshot, String> {
    let prompt = {
        let snapshot = agent
            .snapshot
            .lock()
            .map_err(|_| "agent state lock poisoned".to_string())?;
        if snapshot.busy {
            return Err("agent is already running".to_string());
        }
        if snapshot.pending_plan.is_some() {
            return Err(
                "confirm or reject the pending plan before retrying the turn".to_string(),
            );
        }
        snapshot
            .timeline
            .iter()
            .rev()
            .find(|entry| entry.kind == "user" && !entry.body.trim().is_empty())
            .map(|entry| entry.body.clone())
            .ok_or_else(|| "there is no previous user request to retry".to_string())?
    };
    launch_prompt_turn(app, agent.inner(), viewport.inner(), documents.inner(), prompt)
}

#[tauri::command]
pub fn cancel_agent_turn(
    agent: State<'_, AgentState>,
) -> Result<HarnessSnapshot, String> {
    let token = agent
        .cancel
        .lock()
        .map_err(|_| "agent cancel lock poisoned".to_string())?
        .clone();
    let Some(token) = token else {
        return Err("no agent turn is running".to_string());
    };
    token.cancel("cancelled by user");
    let snapshot = agent
        .snapshot
        .lock()
        .map_err(|_| "agent state lock poisoned".to_string())?
        .clone();
    Ok(snapshot)
}

#[tauri::command]
pub fn export_conversation_markdown(
    app: AppHandle,
    agent: State<'_, AgentState>,
) -> Result<ConversationExport, String> {
    let snapshot = agent
        .snapshot
        .lock()
        .map_err(|_| "agent state lock poisoned".to_string())?
        .clone();
    let messages = agent
        .messages
        .lock()
        .map_err(|_| "agent messages lock poisoned".to_string())?
        .clone();
    let export = export::write_export(&app, &snapshot, &messages)?;
    Ok(export)
}

#[cfg(test)]
mod tests {
    use super::plan_conflict_message;

    #[test]
    fn plan_conflict_detects_revision_and_tab_changes() {
        let active = ("doc-1".to_string(), 4_u64);
        assert!(plan_conflict_message("doc-1", 4, "tab-1", Some(&active), "tab-1").is_none());
        let stale = plan_conflict_message("doc-1", 3, "tab-1", Some(&active), "tab-1")
            .expect("revision mismatch must conflict");
        assert!(stale.contains("stale_revision"));
        assert!(stale.contains("doc-1@3"));
        assert!(stale.contains("doc-1@4"));
        assert!(stale.contains("Rewind to the plan checkpoint"));
        let switched = plan_conflict_message("doc-2", 4, "tab-1", Some(&("doc-2".to_string(), 4)), "tab-2")
            .expect("tab mismatch must conflict");
        assert!(switched.contains("tab-1"));
        assert!(switched.contains("tab-2"));
    }
}
