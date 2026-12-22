//! Tauri host for the agent loop: provider settings, task spawning, and events.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use harness_agent::persistence::save_session;
use harness_agent::session_store;
use harness_agent::{
    confirm_plan as confirm_plan_loop, reject_plan as reject_plan_loop,
    rewind_to_checkpoint as rewind_session, run_turn, AgentMode, ApprovalDecision,
    HarnessSnapshot, LocalProvider, TimelineEntry,
};
use harness_ai::{
    probe_openai, ChatMessage, ModelProvider, OpenAiProvider, ProviderConfig,
    ProviderConfigInput, ProviderProbe, PublicProviderConfig,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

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
        }
    }

    pub fn restore(config: ProviderConfig, snapshot: HarnessSnapshot, messages: Vec<ChatMessage>) -> Self {
        Self {
            snapshot: Arc::new(Mutex::new(snapshot)),
            messages: Arc::new(Mutex::new(messages)),
            config: Arc::new(Mutex::new(config)),
            seq: Arc::new(AtomicU64::new(0)),
            approvals: Arc::new(ApprovalRegistry::new()),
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

fn config_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join("provider.json"))
}

pub fn load_provider_config(app: &AppHandle) -> ProviderConfig {
    let env_config = ProviderConfig::from_env();
    let mut config = env_config.clone();
    if let Some(path) = config_path(app) {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(saved) = serde_json::from_str::<ProviderConfig>(&text) {
                let saved = saved.normalize_legacy_settings();
                if saved.validate().is_ok() {
                    config = ProviderConfig::apply_env_fallback(saved, &env_config);
                }
            }
        }
    }
    config
}

fn save_provider_config(app: &AppHandle, config: &ProviderConfig) -> Result<(), String> {
    let Some(path) = config_path(app) else {
        return Ok(());
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create config directory: {err}"))?;
    }
    let text = serde_json::to_string_pretty(config)
        .map_err(|err| format!("failed to encode provider config: {err}"))?;
    std::fs::write(&path, text).map_err(|err| format!("failed to save provider config: {err}"))
}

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

#[tauri::command]
pub fn confirm_plan_command(
    app: AppHandle,
    agent: State<'_, AgentState>,
    viewport: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
) -> Result<HarnessSnapshot, String> {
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
        if snapshot.pending_plan.is_none() {
            return Err("there is no pending plan to confirm".to_string());
        }
        snapshot.busy = true;
        snapshot.set_planner(&provider.describe());
        let history = agent
            .messages
            .lock()
            .map_err(|_| "agent messages lock poisoned".to_string())?
            .clone();
        (snapshot.clone(), history)
    };
    spawn_agent_job(
        app.clone(),
        Arc::clone(&agent.snapshot),
        Arc::clone(&agent.messages),
        Arc::clone(&agent.seq),
        Arc::clone(&viewport.host),
        Arc::clone(&agent.approvals),
        Arc::clone(&documents),
        sandbox_root(&app),
        immediate.clone(),
        history,
        config,
        provider,
        AgentJob::ConfirmPlan,
    )?;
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
    rewind_session(
        &mut snapshot,
        &mut history,
        &checkpoint_id,
        &mut executor,
        &mut emit,
    )?;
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

fn build_provider(config: &ProviderConfig) -> Result<Box<dyn ModelProvider>, String> {
    if config.is_openai() {
        Ok(Box::new(OpenAiProvider::new(config.clone())?))
    } else {
        Ok(Box::new(LocalProvider::new()))
    }
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_string()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "unknown panic".to_string()
    }
}

enum AgentJob {
    Turn(String),
    ConfirmPlan,
}

#[allow(clippy::too_many_arguments)]
fn spawn_agent_job(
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

#[tauri::command]
pub fn submit_prompt(
    app: AppHandle,
    agent: State<'_, AgentState>,
    viewport: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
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
        snapshot.busy = true;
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
    spawn_agent_job(
        app.clone(),
        Arc::clone(&agent.snapshot),
        Arc::clone(&agent.messages),
        Arc::clone(&agent.seq),
        Arc::clone(&viewport.host),
        Arc::clone(&agent.approvals),
        Arc::clone(&documents),
        sandbox_root(&app),
        immediate.clone(),
        history,
        config,
        provider,
        AgentJob::Turn(prompt),
    )?;
    Ok(immediate)
}

#[derive(Clone, Serialize)]
pub struct ConversationExport {
    pub file: String,
    pub relative_path: String,
    pub path: String,
    pub bytes: u64,
    pub listing: crate::sandbox::SandboxListing,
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
    let markdown = harness_agent::transcript::render_markdown(&snapshot, &messages);
    let root = crate::sandbox::ensure_dirs(&sandbox_root(&app))?;
    let exports = root.join("exports");
    let file_name = format!(
        "conversation-{}-{}.md",
        harness_agent::transcript::file_stamp(),
        snapshot.prompt_count
    );
    let target = crate::sandbox::unique_target(&exports, &file_name);
    std::fs::write(&target, markdown.as_bytes())
        .map_err(|err| format!("failed to write conversation markdown: {err}"))?;
    let file = target
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("conversation.md")
        .to_string();
    let path_text = target.to_string_lossy().into_owned();
    let display_path = path_text.strip_prefix(r"\\?\").unwrap_or(&path_text).to_string();
    let bytes = std::fs::metadata(&target).map(|meta| meta.len()).unwrap_or(0);
    let listing = crate::sandbox::list(&root)?;
    Ok(ConversationExport {
        relative_path: format!("exports/{file}"),
        file,
        path: display_path,
        bytes,
        listing,
    })
}
