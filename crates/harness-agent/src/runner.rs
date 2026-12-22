//! Configurable agent loop driven by a model provider with streaming events.

use harness_ai::{
    ChatMessage, ChatRequest, ModelProvider, ProviderConfig, ToolCall, ToolDefinition,
};
use harness_plugin::PluginRegistry;

use crate::context::build_messages;
use crate::mode::{requires_plan_confirmation, AgentMode};
use crate::session::{CheckpointInfo, HarnessSnapshot, PendingPlan, PlanStep, TimelineEntry};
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

pub fn run_turn(
    snapshot: &mut HarnessSnapshot,
    history: &mut Vec<ChatMessage>,
    config: &ProviderConfig,
    provider: &dyn ModelProvider,
    prompt: &str,
    executor: &mut dyn ToolExecutor,
    on_snapshot: &mut dyn FnMut(&HarnessSnapshot),
) -> Result<(), String> {
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return Err("prompt is empty".to_string());
    }
    crate::mode::auto_escalate_read_only_mode(snapshot, prompt);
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
    let provider_label = provider.describe();
    snapshot.busy = true;
    snapshot.set_planner(&provider_label);
    snapshot.prompt_count += 1;
    snapshot.set_title_from_prompt(prompt);
    let checkpoint = format!("CP-{:02}", snapshot.prompt_count);
    let compact = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
    let label: String = compact.chars().take(32).collect();
    let timeline_len = snapshot.timeline.len();
    let history_len = history.len();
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
    });
    let _ = executor.save_checkpoint(&checkpoint);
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
    let pending = snapshot
        .pending_plan
        .take()
        .ok_or_else(|| "there is no pending plan to confirm".to_string())?;
    snapshot.busy = true;
    let checkpoint = pending.checkpoint.clone();
    let plan_id = pending.plan_id;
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
    };
    let failed = runner.execute_calls(&pending.calls);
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
    if snapshot.busy {
        return Err("cannot rewind while the agent is busy".to_string());
    }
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
    on_snapshot(snapshot);
    Ok(())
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
}

impl Runner<'_> {
    fn notify(&mut self) {
        (self.on_snapshot)(self.snapshot);
    }

    fn sync_plan(&mut self) {
        self.snapshot.update_plan(self.plan_id, self.steps.clone());
    }

    fn add_step(&mut self, label: &str, status: &str) {
        push_step(&mut self.steps, label, status);
    }

    fn drive_loop(&mut self, mut failure_count: u32) -> Result<(), String> {
        let mut finished = false;
        for iteration in 0..self.config.max_iterations {
            if failure_count > MAX_SELF_CORRECTION_RETRIES {
                self.stop_after_retry_limit();
                return Ok(());
            }

            let stream_label = if iteration == 0 {
                "Stream model response".to_string()
            } else {
                "Reason over tool results and stream response".to_string()
            };
            self.add_step(&stream_label, "running");
            let stream_step = self.steps.len() - 1;
            self.sync_plan();
            self.notify();

            let mut state = self.executor.state_summary();
            let selection = self.executor.selection_summary();
            if !selection.trim().is_empty() {
                if !state.trim().is_empty() {
                    state.push_str("\n\n");
                }
                state.push_str("Selected entity:\n");
                state.push_str(selection.trim());
            }
            let plan_summary = self.snapshot.last_plan_summary();
            let messages = build_messages(
                self.history,
                &state,
                self.mode,
                &self.checkpoint,
                &plan_summary,
                self.snapshot.last_capture.as_deref(),
            );
            let request = ChatRequest {
                model: self.config.model.trim().to_string(),
                messages,
                tools: self.tools.clone(),
                temperature: Some(self.config.temperature),
                max_tokens: Some(self.config.max_tokens),
            };

            let provider = self.provider;
            let snapshot = &mut *self.snapshot;
            let on_snapshot = &mut *self.on_snapshot;
            let mut stream = StreamState {
                checkpoint: self.checkpoint.clone(),
                ..Default::default()
            };
            let stream_result = provider.chat_stream(&request, &mut |delta| {
                stream.apply(snapshot, on_snapshot, delta);
                Ok(())
            });

            let response = match stream_result {
                Ok(response) => response,
                Err(err) => {
                    stream.fail(snapshot);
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
                    self.snapshot.busy = false;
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
                snapshot,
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
                } else if response.content.trim().is_empty() && !had_text {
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
                    self.add_step(&format!("Awaiting confirmation: {label}"), "pending");
                }
                self.sync_plan();
                self.snapshot.update_entry(self.plan_id, |entry| {
                    entry.status = "pending".to_string();
                    entry.body = "Plan awaiting user confirmation.".to_string();
                });
                self.snapshot.pending_plan = Some(PendingPlan {
                    checkpoint: self.checkpoint.clone(),
                    plan_id: self.plan_id,
                    content: response.content.clone(),
                    reasoning: response.reasoning.clone(),
                    calls: history_calls,
                });
                self.snapshot.busy = false;
                self.notify();
                return Ok(());
            }

            let failed = self.execute_calls(&history_calls);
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
        }
        self.snapshot.busy = false;
        self.notify();
        Ok(())
    }
}

fn push_step(steps: &mut Vec<PlanStep>, label: &str, status: &str) {
    let id = steps.len() as u32 + 1;
    steps.push(PlanStep {
        id,
        label: label.to_string(),
        status: status.to_string(),
    });
}

