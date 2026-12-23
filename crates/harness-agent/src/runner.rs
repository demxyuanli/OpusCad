//! Configurable agent loop driven by a model provider with streaming events.

use std::time::{Duration, Instant};

use harness_ai::{
    cancel_reason_from_message, cancelled_message, is_cancelled_message, CancelToken, ChatMessage,
    ChatRequest, ModelProvider, ProviderConfig, ToolCall, ToolDefinition,
};
use harness_plugin::PluginRegistry;

use crate::context::build_messages;
use crate::logging::{self, CorrelationIds};
use crate::mode::{requires_plan_confirmation, AgentMode};
use crate::plan_preview::describe_plan_step;
use crate::policy::tool_risk_with_plugins;
use crate::session::{CheckpointInfo, HarnessSnapshot, PendingPlan, PlanStep, TimelineEntry};
use crate::task_state::TaskState;
use crate::text_tool_calls::extract_text_tool_calls;
use crate::tools::{
    display_tool_name, normalize_tool_name, parse_tool_args, tool_definitions_with_plugins,
    tool_step_label, ToolExecutor,
};

mod execution;
mod stream;

use stream::StreamState;

const APPROVAL_TIMEOUT_SECS: u64 = 300;
const MAX_SELF_CORRECTION_RETRIES: u32 = 2;
const DEFAULT_TURN_TIMEOUT_SECS: u64 = 900;
const DEFAULT_STEP_TIMEOUT_SECS: u64 = 120;

/// Wall-clock budgets enforced by the agent loop alongside the cancellation token.
#[derive(Clone, Copy, Debug)]
pub struct TurnBudget {
    pub turn_timeout: Duration,
    pub step_timeout: Duration,
}

impl Default for TurnBudget {
    fn default() -> Self {
        Self {
            turn_timeout: Duration::from_secs(DEFAULT_TURN_TIMEOUT_SECS),
            step_timeout: Duration::from_secs(DEFAULT_STEP_TIMEOUT_SECS),
        }
    }
}

pub fn run_turn(
    snapshot: &mut HarnessSnapshot,
    history: &mut Vec<ChatMessage>,
    config: &ProviderConfig,
    provider: &dyn ModelProvider,
    prompt: &str,
    executor: &mut dyn ToolExecutor,
    on_snapshot: &mut dyn FnMut(&HarnessSnapshot),
) -> Result<(), String> {
    let cancel = CancelToken::new();
    run_turn_with_cancel(
        snapshot,
        history,
        config,
        provider,
        prompt,
        executor,
        &cancel,
        on_snapshot,
    )
}

pub fn run_turn_with_cancel(
    snapshot: &mut HarnessSnapshot,
    history: &mut Vec<ChatMessage>,
    config: &ProviderConfig,
    provider: &dyn ModelProvider,
    prompt: &str,
    executor: &mut dyn ToolExecutor,
    cancel: &CancelToken,
    on_snapshot: &mut dyn FnMut(&HarnessSnapshot),
) -> Result<(), String> {
    run_turn_with_budget(
        snapshot,
        history,
        config,
        provider,
        prompt,
        executor,
        cancel,
        TurnBudget::default(),
        on_snapshot,
    )
}

pub fn run_turn_with_budget(
    snapshot: &mut HarnessSnapshot,
    history: &mut Vec<ChatMessage>,
    config: &ProviderConfig,
    provider: &dyn ModelProvider,
    prompt: &str,
    executor: &mut dyn ToolExecutor,
    cancel: &CancelToken,
    budget: TurnBudget,
    on_snapshot: &mut dyn FnMut(&HarnessSnapshot),
) -> Result<(), String> {
    cancel.check()?;
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return Err("prompt is empty".to_string());
    }
    let mode_hint = crate::mode::read_only_mode_switch_hint(snapshot.mode, prompt);
    if let Some(pending) = snapshot.pending_plan.take() {
        for call in &pending.calls {
            history.push(ChatMessage::tool(
                call.id.clone(),
                call.name.clone(),
                "error: tool call denied: a new request superseded the pending plan".to_string(),
            ));
        }
        let mut steps = snapshot
            .timeline
            .iter()
            .find(|entry| entry.id == pending.plan_id)
            .map(|entry| entry.steps.clone())
            .unwrap_or_default();
        for step in &mut steps {
            if step.status == "pending" {
                step.status = "error".to_string();
                step.label = format!("Superseded: {}", step.label);
            }
        }
        snapshot.update_plan(pending.plan_id, steps);
        snapshot.update_entry(pending.plan_id, |entry| {
            entry.status = "error".to_string();
            entry.body = "Plan superseded by a new request.".to_string();
        });
    }
    let checkpoint = format!("CP-{:02}", snapshot.prompt_count + 1);
    let turn_id = format!("turn-{}", snapshot.prompt_count + 1);
    let mut log_ids = CorrelationIds {
        session_id: snapshot.session_id.clone(),
        turn_id: turn_id.clone(),
        checkpoint_id: checkpoint.clone(),
        mode: snapshot.mode.as_str().to_string(),
        actor: "agent".to_string(),
        result: "running".to_string(),
        ..Default::default()
    };
    logging::set_current_ids(log_ids.clone());
    executor.save_checkpoint(&checkpoint).map_err(|err| {
        logging::log_with_current(
            "checkpoint.save_failed",
            &format!("checkpoint '{checkpoint}' could not be saved"),
            "failed",
        );
        format!("checkpoint '{checkpoint}' could not be saved; turn not started: {err}")
    })?;
    logging::emit_event(
        "checkpoint.saved",
        &format!("checkpoint '{checkpoint}' saved"),
        &{
            let mut ids = logging::current_ids();
            ids.result = "succeeded".to_string();
            ids
        },
    );
    let checkpoint_scope = executor.checkpoint_scope();
    if let Some((_tab_id, document_id, revision_id)) = checkpoint_scope.as_ref() {
        log_ids.document_id = document_id.clone();
        log_ids.revision_id = *revision_id;
        logging::set_current_ids(log_ids.clone());
    }
    logging::emit_event(
        "turn.started",
        &format!("turn {turn_id} started in mode {}", snapshot.mode.as_str()),
        &log_ids,
    );
    let provider_label = provider.describe();
    executor.set_cancel_token(cancel.clone());
    if !snapshot.begin_task(TaskState::Running) {
        return Err("an agent task is already running".to_string());
    }
    snapshot.set_planner(&provider_label);
    snapshot.prompt_count += 1;
    snapshot.set_title_from_prompt(prompt);
    let compact = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
    let label: String = compact.chars().take(32).collect();
    let timeline_len = snapshot.timeline.len();
    let history_len = history.len();
    let (tab_id, document_id, revision_id) = match checkpoint_scope {
        Some((tab_id, document_id, revision_id)) => (tab_id, document_id, revision_id),
        None => (String::new(), String::new(), 0),
    };
    snapshot.upsert_checkpoint(CheckpointInfo {
        id: checkpoint.clone(),
        turn: snapshot.prompt_count,
        label: if label.is_empty() {
            "Turn start".to_string()
        } else {
            label
        },
        timeline_len,
        history_len,
        tab_id: tab_id.clone(),
        document_id: document_id.clone(),
        revision_id,
        status: "saved".to_string(),
    });
    snapshot.push_entry(TimelineEntry {
        kind: "checkpoint".to_string(),
        title: "Checkpoint".to_string(),
        body: "Turn start".to_string(),
        status: "done".to_string(),
        meta: checkpoint.clone(),
        checkpoint: checkpoint.clone(),
        ..Default::default()
    });
    snapshot.push_entry(TimelineEntry {
        kind: "user".to_string(),
        title: "You".to_string(),
        body: prompt.to_string(),
        status: "done".to_string(),
        meta: format!("#{}", snapshot.prompt_count),
        ..Default::default()
    });
    history.push(ChatMessage::user(prompt));
    if let Some(hint) = mode_hint {
        snapshot.push_entry(TimelineEntry {
            kind: "assistant".to_string(),
            title: "Work mode".to_string(),
            body: hint,
            status: "info".to_string(),
            meta: "mode unchanged".to_string(),
            checkpoint: checkpoint.clone(),
            ..Default::default()
        });
    }
    on_snapshot(snapshot);

    let plugins = executor.plugins();
    let tools = tool_definitions_with_plugins(&plugins);
    let mut steps: Vec<PlanStep> = Vec::new();
    push_step(
        &mut steps,
        &format!("Route prompt to {provider_label}"),
        "done",
    );
    let plan_id = snapshot.push_entry(TimelineEntry {
        kind: "plan".to_string(),
        title: "Execution plan".to_string(),
        status: "running".to_string(),
        steps: steps.clone(),
        checkpoint: checkpoint.clone(),
        document_id: document_id.clone(),
        revision_id,
        ..Default::default()
    });
    on_snapshot(snapshot);

    let mode = snapshot.mode;
    let mut runner = Runner {
        snapshot,
        history,
        config,
        provider,
        executor,
        on_snapshot,
        checkpoint,
        plan_id,
        steps,
        mode,
        plugins,
        tools,
        cancel,
        budget,
        turn_deadline: Instant::now() + budget.turn_timeout,
        step_deadline: Instant::now() + budget.step_timeout,
        tab_id,
        document_id,
        revision_id,
    };
    runner.drive_loop(0)
}

/// Execute a previously proposed Plan-mode tool plan after the user confirmed it.
pub fn confirm_plan(
    snapshot: &mut HarnessSnapshot,
    history: &mut Vec<ChatMessage>,
    config: &ProviderConfig,
    provider: &dyn ModelProvider,
    executor: &mut dyn ToolExecutor,
    on_snapshot: &mut dyn FnMut(&HarnessSnapshot),
) -> Result<(), String> {
    let cancel = CancelToken::new();
    confirm_plan_with_cancel(
        snapshot,
        history,
        config,
        provider,
        executor,
        &cancel,
        on_snapshot,
    )
}

pub fn confirm_plan_with_cancel(
    snapshot: &mut HarnessSnapshot,
    history: &mut Vec<ChatMessage>,
    config: &ProviderConfig,
    provider: &dyn ModelProvider,
    executor: &mut dyn ToolExecutor,
    cancel: &CancelToken,
    on_snapshot: &mut dyn FnMut(&HarnessSnapshot),
) -> Result<(), String> {
    cancel.check()?;
    let pending = snapshot
        .pending_plan
        .take()
        .ok_or_else(|| "there is no pending plan to confirm".to_string())?;
    executor.set_cancel_token(cancel.clone());
    if !snapshot.begin_task(TaskState::Running) {
        return Err("an agent task is already running".to_string());
    }
    let checkpoint = pending.checkpoint.clone();
    let plan_id = pending.plan_id;
    let plan_tab_id = pending.tab_id.clone();
    let plan_document_id = pending.document_id.clone();
    let plan_revision_id = pending.expected_revision;
    let mut steps = snapshot
        .timeline
        .iter()
        .find(|entry| entry.id == plan_id)
        .map(|entry| entry.steps.clone())
        .unwrap_or_default();
    push_step(&mut steps, "Plan confirmed by user", "done");
    snapshot.update_plan(plan_id, steps.clone());
    snapshot.update_entry(plan_id, |entry| {
        entry.status = "running".to_string();
        entry.body.clear();
    });
    on_snapshot(snapshot);

    let mode = snapshot.mode;
    let plugins = executor.plugins();
    let tools = tool_definitions_with_plugins(&plugins);
    let checkpoint_for_calls = checkpoint.clone();
    executor.begin_iteration();
    let budget = TurnBudget::default();
    let mut runner = Runner {
        snapshot,
        history,
        config,
        provider,
        executor,
        on_snapshot,
        checkpoint: checkpoint_for_calls,
        plan_id,
        steps,
        mode,
        plugins,
        tools,
        cancel,
        budget,
        turn_deadline: Instant::now() + budget.turn_timeout,
        step_deadline: Instant::now() + budget.step_timeout,
        tab_id: plan_tab_id,
        document_id: plan_document_id,
        revision_id: plan_revision_id,
    };
    let failed = runner.execute_calls(&pending.calls);
    if runner.is_cancelled() {
        runner.stop_cancelled();
        return Ok(());
    }
    runner.drive_loop(if failed { 1 } else { 0 })
}

/// Reject a pending Plan-mode proposal and record the denial in chat history.
pub fn reject_plan(
    snapshot: &mut HarnessSnapshot,
    history: &mut Vec<ChatMessage>,
    on_snapshot: &mut dyn FnMut(&HarnessSnapshot),
) -> Result<(), String> {
    let pending = snapshot
        .pending_plan
        .take()
        .ok_or_else(|| "there is no pending plan to reject".to_string())?;
    let mut steps = snapshot
        .timeline
        .iter()
        .find(|entry| entry.id == pending.plan_id)
        .map(|entry| entry.steps.clone())
        .unwrap_or_default();
    for step in &mut steps {
        if step.status == "pending" {
            step.status = "error".to_string();
            step.label = format!("Rejected: {}", step.label);
        }
    }
    snapshot.update_plan(pending.plan_id, steps);
    snapshot.update_entry(pending.plan_id, |entry| {
        entry.status = "error".to_string();
        entry.body = "Plan rejected by user.".to_string();
    });
    for call in &pending.calls {
        history.push(ChatMessage::tool(
            call.id.clone(),
            call.name.clone(),
            "error: tool call denied: user rejected the plan".to_string(),
        ));
    }
    snapshot.push_entry(TimelineEntry {
        kind: "assistant".to_string(),
        title: "Agent".to_string(),
        body: "Plan rejected. No geometry was modified.".to_string(),
        status: "done".to_string(),
        meta: "plan rejected".to_string(),
        checkpoint: pending.checkpoint.clone(),
        ..Default::default()
    });
    snapshot.busy = false;
    snapshot.task_state = TaskState::Idle;
    on_snapshot(snapshot);
    Ok(())
}

/// Roll back timeline, chat history, and active document to a named checkpoint.
pub fn rewind_to_checkpoint(
    snapshot: &mut HarnessSnapshot,
    history: &mut Vec<ChatMessage>,
    checkpoint_id: &str,
    executor: &mut dyn ToolExecutor,
    on_snapshot: &mut dyn FnMut(&HarnessSnapshot),
) -> Result<(), String> {
    if !snapshot.begin_task(TaskState::Running) {
        return Err("cannot rewind while the agent is busy".to_string());
    }
    let mut restore_ids = logging::current_ids();
    restore_ids.session_id = snapshot.session_id.clone();
    restore_ids.checkpoint_id = checkpoint_id.to_string();
    restore_ids.mode = snapshot.mode.as_str().to_string();
    restore_ids.actor = "agent".to_string();
    restore_ids.result = "running".to_string();
    logging::set_current_ids(restore_ids.clone());
    logging::emit_event(
        "checkpoint.restore_started",
        &format!("checkpoint '{checkpoint_id}' restore started"),
        &restore_ids,
    );
    let result = (|| -> Result<(), String> {
        let checkpoint = snapshot
            .find_checkpoint(checkpoint_id)
            .ok_or_else(|| format!("checkpoint '{checkpoint_id}' was not found"))?;
        executor.rewind_checkpoint(&checkpoint.id)?;
        snapshot.rewind_to_checkpoint(&checkpoint.id)?;
        if history.len() > checkpoint.history_len {
            history.truncate(checkpoint.history_len);
        }
        snapshot.push_entry(TimelineEntry {
            kind: "assistant".to_string(),
            title: "Checkpoint restored".to_string(),
            body: format!(
                "Rewound session and active document to {} ({}).",
                checkpoint.id, checkpoint.label
            ),
            status: "info".to_string(),
            meta: checkpoint.id.clone(),
            checkpoint: checkpoint.id,
            ..Default::default()
        });
        Ok(())
    })();
    match result {
        Ok(()) => {
            snapshot.finish_task(TaskState::Succeeded);
            restore_ids.result = "succeeded".to_string();
            logging::emit_event(
                "checkpoint.restored",
                &format!("checkpoint '{checkpoint_id}' restored"),
                &restore_ids,
            );
            logging::set_current_ids(restore_ids);
            on_snapshot(snapshot);
            Ok(())
        }
        Err(err) => {
            snapshot.finish_task(TaskState::Failed);
            restore_ids.result = "failed".to_string();
            logging::emit_event(
                "checkpoint.restore_failed",
                &format!("checkpoint '{checkpoint_id}' restore failed: {err}"),
                &restore_ids,
            );
            logging::set_current_ids(restore_ids);
            on_snapshot(snapshot);
            Err(err)
        }
    }
}

struct Runner<'a> {
    snapshot: &'a mut HarnessSnapshot,
    history: &'a mut Vec<ChatMessage>,
    config: &'a ProviderConfig,
    provider: &'a dyn ModelProvider,
    executor: &'a mut dyn ToolExecutor,
    on_snapshot: &'a mut dyn FnMut(&HarnessSnapshot),
    checkpoint: String,
    plan_id: u64,
    steps: Vec<PlanStep>,
    mode: AgentMode,
    plugins: PluginRegistry,
    tools: Vec<ToolDefinition>,
    cancel: &'a CancelToken,
    budget: TurnBudget,
    turn_deadline: Instant,
    step_deadline: Instant,
    tab_id: String,
    document_id: String,
    revision_id: u64,
}

impl Runner<'_> {
    fn notify(&mut self) {
        (self.on_snapshot)(self.snapshot);
    }

    fn log_terminal(&self, event: &str, message: &str, result: &str) {
        let mut ids = logging::current_ids();
        ids.session_id = self.snapshot.session_id.clone();
        ids.checkpoint_id = self.checkpoint.clone();
        ids.mode = self.snapshot.mode.as_str().to_string();
        ids.actor = "agent".to_string();
        ids.result = result.to_string();
        logging::emit_event(event, message, &ids);
        logging::set_current_ids(ids);
    }

    fn audit_tool(
        &self,
        tool: &str,
        arguments: &str,
        outcome: &str,
        reason: &str,
        evidence_id: Option<String>,
    ) {
        let Some(dir) = self.executor.session_root() else {
            return;
        };
        let mut ids = logging::current_ids();
        if ids.session_id.is_empty() {
            ids.session_id = self.snapshot.session_id.clone();
        }
        if ids.turn_id.is_empty() {
            ids.turn_id = self.checkpoint.clone();
        }
        if ids.checkpoint_id.is_empty() {
            ids.checkpoint_id = self.checkpoint.clone();
        }
        if ids.mode.is_empty() {
            ids.mode = self.mode.as_str().to_string();
        }
        if ids.actor.is_empty() {
            ids.actor = "agent".to_string();
        }
        if ids.document_id.is_empty() {
            ids.document_id = self.document_id.clone();
        }
        if ids.revision_id == 0 {
            ids.revision_id = self.revision_id;
        }
        ids.result = outcome.to_string();
        let model = self.config.model.trim();
        let event = crate::audit::AuditEvent {
            id: 0,
            timestamp_ms: crate::session_db::now_ms(),
            ids,
            model: if model.is_empty() {
                "local".to_string()
            } else {
                model.to_string()
            },
            tool: tool.to_string(),
            kernel_version: "dogs/occt-rust".to_string(),
            parameters: arguments.to_string(),
            outcome: outcome.to_string(),
            reason: reason.to_string(),
            evidence_id,
        }
        .redacted();
        crate::audit::record_log_event(&dir, &event);
        let log_event = crate::audit::build_log_event(&event);
        crate::logging::emit_event(&log_event.event, &log_event.message, &log_event.ids);
    }

    fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled() || Instant::now() >= self.turn_deadline
    }

    fn cancel_reason(&self) -> String {
        if self.cancel.is_cancelled() {
            self.cancel.reason()
        } else {
            "turn timeout budget exceeded".to_string()
        }
    }

    fn sync_plan(&mut self) {
        self.snapshot.update_plan(self.plan_id, self.steps.clone());
    }

    fn add_step(&mut self, label: &str, status: &str) {
        push_step(&mut self.steps, label, status);
    }

    fn push_result_entry(&mut self, status: &str, message: &str) {
        let evidence = self.executor.active_evidence();
        let scope = self.executor.checkpoint_scope();
        let (document_id, revision_id) = evidence
            .as_ref()
            .map(|bundle| (bundle.document_id.clone(), bundle.revision_id))
            .or_else(|| scope.map(|(_, document_id, revision_id)| (document_id, revision_id)))
            .unwrap_or_else(|| (self.document_id.clone(), self.revision_id));
        self.snapshot.push_entry(TimelineEntry {
            kind: "result".to_string(),
            title: "Turn result".to_string(),
            body: message.to_string(),
            status: status.to_string(),
            meta: self.checkpoint.clone(),
            checkpoint: self.checkpoint.clone(),
            document_id,
            revision_id,
            evidence,
            ..Default::default()
        });
    }

    fn drive_loop(&mut self, mut failure_count: u32) -> Result<(), String> {
        let mut finished = false;
        for iteration in 0..self.config.max_iterations {
            if failure_count > MAX_SELF_CORRECTION_RETRIES {
                if self.is_cancelled() {
                    self.stop_cancelled();
                    return Ok(());
                }
                self.stop_after_retry_limit();
                return Ok(());
            }
            if self.is_cancelled() {
                self.stop_cancelled();
                return Ok(());
            }
            self.step_deadline = Instant::now() + self.budget.step_timeout;

            let stream_label = if iteration == 0 {
                "Stream model response".to_string()
            } else {
                "Reason over tool results and stream response".to_string()
            };
            self.add_step(&stream_label, "running");
            let stream_step = self.steps.len() - 1;
            self.sync_plan();
            self.notify();

            // Capture the expected document revision before the model streams
            // or waits for approval; a concurrent user edit advances the
            // revision and makes the next write fail with stale_revision.
            self.executor.begin_iteration();
            let expected_scope = self.executor.checkpoint_scope();
            let mut state = self.executor.state_summary();
            let selection = self.executor.selection_summary();
            if self.config.egress.include_selection && !selection.trim().is_empty() {
                if !state.trim().is_empty() {
                    state.push_str("\n\n");
                }
                state.push_str("Selected entity:\n");
                state.push_str(selection.trim());
            }
            let plan_summary = self.snapshot.last_plan_summary();
            let capture = if self.config.egress.include_screenshots {
                self.snapshot.last_capture.as_deref()
            } else {
                None
            };
            let mut messages = build_messages(
                self.history,
                &state,
                self.mode,
                &self.checkpoint,
                &plan_summary,
                capture,
            );
            self.config.egress.apply_to_messages(&mut messages);
            let request = ChatRequest {
                model: self.config.model.trim().to_string(),
                messages,
                tools: self.tools.clone(),
                temperature: Some(self.config.temperature),
                max_tokens: Some(self.config.max_tokens),
            };

            let provider = self.provider;
            let cancel_token = self.cancel.clone();
            let turn_deadline = self.turn_deadline;
            let step_deadline = self.step_deadline;
            let mut stream = StreamState {
                checkpoint: self.checkpoint.clone(),
                ..Default::default()
            };
            let stream_result = {
                let snapshot = &mut *self.snapshot;
                let on_snapshot = &mut *self.on_snapshot;
                provider.chat_stream_cancellable(&request, &cancel_token, &mut |delta| {
                    if cancel_token.is_cancelled() {
                        return Err(cancelled_message(&cancel_token.reason()));
                    }
                    if Instant::now() >= turn_deadline {
                        return Err(cancelled_message("turn timeout budget exceeded"));
                    }
                    if Instant::now() >= step_deadline {
                        return Err(cancelled_message("step timeout budget exceeded"));
                    }
                    stream.apply(snapshot, on_snapshot, delta);
                    Ok(())
                })
            };

            let response = match stream_result {
                Ok(response) => {
                    if self.is_cancelled() {
                        let reason = self.cancel_reason();
                        stream.cancel(self.snapshot, &reason);
                        self.steps[stream_step].status = "cancelled".to_string();
                        self.sync_plan();
                        self.stop_cancelled_with_reason(&reason);
                        return Ok(());
                    }
                    response
                }
                Err(err) => {
                    if is_cancelled_message(&err) || self.is_cancelled() {
                        let reason = if is_cancelled_message(&err) {
                            cancel_reason_from_message(&err)
                        } else {
                            self.cancel_reason()
                        };
                        stream.cancel(self.snapshot, &reason);
                        self.steps[stream_step].status = "cancelled".to_string();
                        self.sync_plan();
                        self.stop_cancelled_with_reason(&reason);
                        return Ok(());
                    }
                    stream.fail(self.snapshot);
                    self.steps[stream_step].status = "error".to_string();
                    self.sync_plan();
                    self.snapshot.push_entry(TimelineEntry {
                        kind: "assistant".to_string(),
                        title: "Agent".to_string(),
                        body: format!("Model request failed: {err}"),
                        status: "error".to_string(),
                        meta: "failed".to_string(),
                        checkpoint: self.checkpoint.clone(),
                        ..Default::default()
                    });
                    self.push_result_entry("error", "Turn failed during model request.");
                    self.snapshot.finish_task(TaskState::Failed);
                    self.log_terminal("turn.failed", "model request failed", "failed");
                    self.notify();
                    return Ok(());
                }
            };

            let mut response = response;
            if response.tool_calls.is_empty() {
                if let Some(parsed) = extract_text_tool_calls(&response.content) {
                    response.content = parsed.remaining;
                    response.tool_calls = parsed.calls;
                }
            }
            let has_tools = !response.tool_calls.is_empty();
            let truncated = response
                .finish_reason
                .as_deref()
                .map(|reason| reason.eq_ignore_ascii_case("length"))
                .unwrap_or(false);
            let had_text = stream.text_entry.is_some() || !response.content.trim().is_empty();
            stream.finish(
                self.snapshot,
                &response,
                has_tools,
                (failure_count > 0 || truncated) && !has_tools,
            );
            self.steps[stream_step].status = "done".to_string();
            self.sync_plan();
            self.notify();

            if !has_tools {
                if !response.content.trim().is_empty() || !response.reasoning.trim().is_empty() {
                    self.history.push(ChatMessage::assistant_with_reasoning(
                        response.content.clone(),
                        response.reasoning.clone(),
                        Vec::new(),
                    ));
                }
                let empty_response = response.content.trim().is_empty() && !had_text;
                if truncated {
                    self.snapshot.push_entry(TimelineEntry {
                        kind: "assistant".to_string(),
                        title: "Agent".to_string(),
                        body: "The model response stopped at the max_tokens limit before finishing. Increase Max tokens in Provider settings (for thinking models such as deepseek-flash, use 8192 or more).".to_string(),
                        status: "error".to_string(),
                        meta: "truncated".to_string(),
                        checkpoint: self.checkpoint.clone(),
                        ..Default::default()
                    });
                } else if empty_response {
                    self.snapshot.push_entry(TimelineEntry {
                        kind: "assistant".to_string(),
                        title: "Agent".to_string(),
                        body: "The model returned an empty response.".to_string(),
                        status: "error".to_string(),
                        meta: "failed".to_string(),
                        checkpoint: self.checkpoint.clone(),
                        ..Default::default()
                    });
                }
                self.add_step("Complete turn", "done");
                self.sync_plan();
                let terminal = if truncated || empty_response {
                    TaskState::Failed
                } else {
                    TaskState::Succeeded
                };
                let result_status = if terminal == TaskState::Failed {
                    "error"
                } else {
                    "done"
                };
                let result_message = if terminal == TaskState::Failed {
                    "Turn failed before completion."
                } else {
                    "Turn completed with geometry, intent, and checkpoint binding."
                };
                self.push_result_entry(result_status, result_message);
                self.snapshot.finish_task(terminal);
                self.log_terminal(
                    "turn.finished",
                    "turn completed",
                    terminal.as_str(),
                );
                self.notify();
                finished = true;
                break;
            }

            let placeholders: Vec<u64> = stream.tool_entries.values().copied().collect();
            stream.tool_entries.clear();
            for id in placeholders {
                self.snapshot.remove_entry(id);
            }
            let history_calls: Vec<ToolCall> = response
                .tool_calls
                .iter()
                .map(|call| ToolCall {
                    id: call.id.clone(),
                    name: normalize_tool_name(&call.name),
                    arguments: if call.arguments.trim().is_empty() {
                        "{}".to_string()
                    } else {
                        call.arguments.clone()
                    },
                    index: call.index,
                })
                .collect();
            self.history.push(ChatMessage::assistant_with_reasoning(
                response.content.clone(),
                response.reasoning.clone(),
                history_calls.clone(),
            ));

            if self.mode == AgentMode::Plan
                && history_calls
                    .iter()
                    .any(|call| requires_plan_confirmation(self.mode, &call.name))
            {
                for call in &history_calls {
                    let parsed = parse_tool_args(&call.arguments);
                    let label = match &parsed {
                        Ok(args) => tool_step_label(&call.name, args),
                        Err(_) => format!("Run {}", display_tool_name(&call.name)),
                    };
                    let risk = tool_risk_with_plugins(&call.name, &self.plugins);
                    let preview =
                        describe_plan_step(&call.name, &parsed, &call.arguments, risk.as_str());
                    push_preview_step(
                        &mut self.steps,
                        &format!("Awaiting confirmation: {label}"),
                        "pending",
                        &preview,
                    );
                }
                self.sync_plan();
                let plan_document_id = expected_scope
                    .as_ref()
                    .map(|(_, document_id, _)| document_id.clone())
                    .unwrap_or_else(|| self.document_id.clone());
                let plan_revision_id = expected_scope
                    .as_ref()
                    .map(|(_, _, revision_id)| *revision_id)
                    .unwrap_or(self.revision_id);
                let plan_tab_id = expected_scope
                    .as_ref()
                    .map(|(tab_id, _, _)| tab_id.clone())
                    .unwrap_or_else(|| self.tab_id.clone());
                let plan_body = format!(
                    "Plan awaiting user confirmation. Target: {plan_document_id}@{plan_revision_id}."
                );
                self.snapshot.update_entry(self.plan_id, |entry| {
                    entry.status = "pending".to_string();
                    entry.body = plan_body;
                    entry.document_id = plan_document_id.clone();
                    entry.revision_id = plan_revision_id;
                });
                self.snapshot.pending_plan = Some(PendingPlan {
                    checkpoint: self.checkpoint.clone(),
                    plan_id: self.plan_id,
                    content: response.content.clone(),
                    reasoning: response.reasoning.clone(),
                    calls: history_calls,
                    tab_id: plan_tab_id,
                    document_id: plan_document_id,
                    expected_revision: plan_revision_id,
                });
                self.snapshot.busy = false;
                self.snapshot.task_state = TaskState::PendingPlan;
                self.log_terminal("turn.pending_plan", "plan awaiting confirmation", "pending_plan");
                self.notify();
                return Ok(());
            }

            let failed = self.execute_calls(&history_calls);
            if self.is_cancelled() {
                self.stop_cancelled();
                return Ok(());
            }
            if failed {
                failure_count += 1;
            } else {
                failure_count = 0;
            }

            let leftovers: Vec<u64> = stream.tool_entries.values().copied().collect();
            let had_leftovers = !leftovers.is_empty();
            for id in leftovers {
                self.snapshot.update_entry(id, |entry| {
                    entry.status = "error".to_string();
                    entry.meta = "failed".to_string();
                    entry.output = "Tool call was not completed by the model stream.".to_string();
                });
            }
            stream.tool_entries.clear();
            if had_leftovers {
                self.notify();
            }
        }

        if !finished {
            self.add_step("Stop at max iterations", "error");
            self.sync_plan();
            self.snapshot.push_entry(TimelineEntry {
                kind: "assistant".to_string(),
                title: "Agent".to_string(),
                body: format!(
                    "Stopped after reaching the max_iterations limit ({}). The model requested more tool calls. Progress so far is preserved: send 'continue' to resume the task, or raise Max iterations in Provider settings (up to 32).",
                    self.config.max_iterations
                ),
                status: "error".to_string(),
                meta: "failed".to_string(),
                checkpoint: self.checkpoint.clone(),
                ..Default::default()
            });
            self.push_result_entry("error", "Turn stopped at max_iterations.");
            self.snapshot.finish_task(TaskState::Failed);
            self.log_terminal("turn.failed", "turn ended at failure boundary", "failed");
        }
        if self.snapshot.task_state.is_active() {
            self.snapshot.finish_task(TaskState::Failed);
            self.log_terminal("turn.failed", "turn ended without terminal result", "failed");
        } else {
            self.snapshot.busy = false;
        }
        self.notify();
        Ok(())
    }

    pub(super) fn stop_cancelled(&mut self) {
        let reason = self.cancel_reason();
        self.stop_cancelled_with_reason(&reason);
    }

    pub(super) fn stop_cancelled_with_reason(&mut self, reason: &str) {
        for step in &mut self.steps {
            if step.status == "running" {
                step.status = "cancelled".to_string();
            } else if step.status == "pending" {
                step.status = "skipped".to_string();
            }
        }
        self.sync_plan();
        self.snapshot.update_entry(self.plan_id, |entry| {
            entry.status = "cancelled".to_string();
            entry.body = format!("Turn cancelled: {reason}");
        });

        let checkpoint = self.checkpoint.clone();
        let mut completed = 0usize;
        let mut failed = 0usize;
        let mut cancelled = 0usize;
        for entry in &mut self.snapshot.timeline {
            if entry.checkpoint != checkpoint {
                continue;
            }
            if entry.kind == "tool" {
                match entry.status.as_str() {
                    "done" => completed += 1,
                    "error" | "denied" => failed += 1,
                    "cancelled" | "skipped" => cancelled += 1,
                    "running" | "pending" | "streaming" => {
                        entry.status = "cancelled".to_string();
                        entry.meta = "cancelled".to_string();
                        if entry.output.is_empty()
                            || entry.output == "Executing tool..."
                            || entry.output == "Approved. Executing tool..."
                        {
                            entry.output = "Cancelled before completion.".to_string();
                        }
                        cancelled += 1;
                    }
                    _ => {}
                }
            } else if entry.kind == "assistant" && entry.status == "streaming" {
                entry.status = "cancelled".to_string();
                entry.meta = "cancelled".to_string();
            } else if entry.kind == "thought" && entry.status == "streaming" {
                entry.status = "done".to_string();
                entry.meta = "reasoning".to_string();
            }
        }

        let summary = format!(
            "Turn cancelled ({reason}). Completed tools: {completed}; failed: {failed}; cancelled or not started: {cancelled}. Earlier successful operations and checkpoint {} are preserved; rewind to the checkpoint or send a follow-up message to continue.",
            self.checkpoint
        );
        self.history.push(ChatMessage::assistant_with_reasoning(
            summary.clone(),
            String::new(),
            Vec::new(),
        ));
        self.snapshot.push_entry(TimelineEntry {
            kind: "assistant".to_string(),
            title: "Agent".to_string(),
            body: summary,
            status: "cancelled".to_string(),
            meta: "cancelled".to_string(),
            checkpoint: self.checkpoint.clone(),
            ..Default::default()
        });
        self.push_result_entry("cancelled", "Turn cancelled; checkpoint preserved.");
        self.snapshot.pending_plan = None;
        self.snapshot.finish_task(TaskState::Cancelled);
        self.log_terminal("turn.cancelled", &format!("turn cancelled: {reason}"), "cancelled");
        self.notify();
    }
}

fn push_step(steps: &mut Vec<PlanStep>, label: &str, status: &str) {
    let id = steps.len() as u32 + 1;
    steps.push(PlanStep {
        id,
        label: label.to_string(),
        status: status.to_string(),
        ..Default::default()
    });
}

fn push_preview_step(
    steps: &mut Vec<PlanStep>,
    label: &str,
    status: &str,
    preview: &crate::plan_preview::PlanStepPreview,
) {
    let id = steps.len() as u32 + 1;
    steps.push(PlanStep {
        id,
        label: label.to_string(),
        status: status.to_string(),
        tool: preview.tool.clone(),
        args: preview.args.clone(),
        target: preview.target.clone(),
        impact: preview.impact.clone(),
        risk: preview.risk.clone(),
    });
}

