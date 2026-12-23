//! Runner turn-end wrap-up and tool-call execution helpers.

use std::time::Instant;

use harness_ai::{ChatMessage, ChatRequest, ToolCall};

use crate::context::build_messages;
use crate::envelope::{build_envelope, output_metric, output_message};
use crate::mode::{mode_denial_hint, mode_denies_tool};
use crate::policy::{
    tool_risk_reason_with_plugins, tool_risk_with_plugins, ApprovalDecision, ApprovalRequest,
    ToolRisk,
};
use crate::session::TimelineEntry;
use crate::tools::{
    display_tool_name, execute_tool_guarded, parse_tool_args, tool_step_label, ToolOutcome,
};

use super::{Runner, APPROVAL_TIMEOUT_SECS, MAX_SELF_CORRECTION_RETRIES};
impl Runner<'_> {
    /// End the turn once the self-correction budget is exhausted. Ask the model
    /// for a tool-free wrap-up so the user still learns what succeeded and what
    /// failed, falling back to a fixed notice when the model call fails.
    pub(super) fn stop_after_retry_limit(&mut self) {
        self.add_step("Stop after 2 self-correction retries", "error");
        self.sync_plan();
        let fallback = format!(
            "Stopped after {} failed tool calls in a row. Earlier successful operations are preserved; review the tool hints or refine the request in a follow-up message.",
            MAX_SELF_CORRECTION_RETRIES
        );
        let mut message = fallback;
        let mut status = "error".to_string();
        let mut meta = "self-correction limit".to_string();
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
        let mut messages = build_messages(
            self.history,
            &state,
            self.mode,
            &self.checkpoint,
            &plan_summary,
            self.snapshot.last_capture.as_deref(),
        );
        messages.push(ChatMessage::user(format!(
            "The tool retry budget is exhausted after repeated failed calls. Do not call any tools. In the language of the user's latest message, briefly tell the user what was completed successfully, what could not be done, and a practical next step."
        )));
        let request = ChatRequest {
            model: self.config.model.trim().to_string(),
            messages,
            tools: Vec::new(),
            temperature: Some(self.config.temperature),
            max_tokens: Some(self.config.max_tokens),
        };
        match self.provider.chat_stream(&request, &mut |_| Ok(())) {
            Ok(response) => {
                let content = response.content.trim().to_string();
                if !content.is_empty() {
                    self.history.push(ChatMessage::assistant_with_reasoning(
                        content.clone(),
                        response.reasoning.clone(),
                        Vec::new(),
                    ));
                    message = content;
                    status = "done".to_string();
                    meta = "self-correction limit summary".to_string();
                }
            }
            Err(err) => {
                message = format!("{message} (summary request failed: {err})");
            }
        }
        self.snapshot.push_entry(TimelineEntry {
            kind: "assistant".to_string(),
            title: "Agent".to_string(),
            body: message,
            status,
            meta,
            checkpoint: self.checkpoint.clone(),
            ..Default::default()
        });
        self.snapshot.busy = false;
        self.notify();
    }

    pub(super) fn execute_calls(&mut self, calls: &[ToolCall]) -> bool {
        let mut tool_failed = false;
        for call in calls {
            let canonical = call.name.clone();
            let display = display_tool_name(&canonical);
            let entry_id = self.snapshot.push_entry(TimelineEntry {
                kind: "tool".to_string(),
                title: display.clone(),
                tool: display.clone(),
                status: "running".to_string(),
                meta: "running".to_string(),
                checkpoint: self.checkpoint.clone(),
                ..Default::default()
            });
            let arguments = call.arguments.clone();
            let parsed = parse_tool_args(&call.arguments);
            let risk = tool_risk_with_plugins(&canonical, &self.plugins);
            self.snapshot.update_entry(entry_id, |entry| {
                entry.tool = display.clone();
                entry.title = display.clone();
                entry.args = arguments.clone();
                entry.status = "running".to_string();
                entry.meta = "running".to_string();
                entry.output = "Executing tool...".to_string();
                entry.duration_ms = 0;
                entry.approval_id = 0;
                entry.risk = risk.as_str().to_string();
            });
            self.notify();

            if mode_denies_tool(self.mode, &canonical) {
                tool_failed = true;
                let denial = mode_denial_hint(self.mode, &display);
                let envelope = build_envelope(
                    &canonical,
                    false,
                    &denial,
                    self.executor.history().ok().as_ref(),
                    &self.checkpoint,
                    None,
                );
                self.snapshot.update_entry(entry_id, |entry| {
                    entry.status = "denied".to_string();
                    entry.meta = "denied by mode".to_string();
                    entry.output = envelope.clone();
                });
                self.add_step(&format!("Blocked {display} in {} mode", self.mode.as_str()), "error");
                self.sync_plan();
                self.notify();
                self.history.push(ChatMessage::tool(
                    call.id.clone(),
                    canonical.clone(),
                    envelope,
                ));
                continue;
            }

            let step_label = match &parsed {
                Ok(args) => tool_step_label(&canonical, args),
                Err(_) => format!("Run {display}"),
            };
            self.add_step(&step_label, "running");
            let tool_step = self.steps.len() - 1;
            self.sync_plan();
            self.notify();

            let mut denied_reason: Option<String> = None;
            if self.config.confirm_risky_tools && risk == ToolRisk::Confirm {
                let request = ApprovalRequest {
                    id: entry_id,
                    tool: display.clone(),
                    arguments: arguments.clone(),
                    reason: tool_risk_reason_with_plugins(&canonical, &self.plugins),
                    timeout_secs: APPROVAL_TIMEOUT_SECS,
                };
                self.snapshot.update_entry(entry_id, |entry| {
                    entry.status = "pending".to_string();
                    entry.meta = "awaiting approval".to_string();
                    entry.approval_id = entry_id;
                    entry.risk = risk.as_str().to_string();
                    entry.output = format!("Awaiting user approval: {}", request.reason);
                });
                self.steps[tool_step].label = format!("Awaiting approval for {display}");
                self.sync_plan();
                self.notify();

                match self.executor.request_approval(&request) {
                    Ok(ApprovalDecision::Approved) => {
                        self.steps[tool_step].label = step_label.clone();
                        self.snapshot.update_entry(entry_id, |entry| {
                            entry.status = "running".to_string();
                            entry.meta = "approved".to_string();
                            entry.output = "Approved. Executing tool...".to_string();
                        });
                        self.sync_plan();
                        self.notify();
                    }
                    Ok(ApprovalDecision::Denied(reason)) => {
                        denied_reason = Some(reason);
                    }
                    Err(err) => {
                        denied_reason = Some(format!("approval failed: {err}"));
                    }
                }
            }

            if let Some(reason) = denied_reason {
                tool_failed = true;
                self.steps[tool_step].label = format!("Denied {display}");
                self.steps[tool_step].status = "error".to_string();
                let message = format!("tool call denied: {reason}");
                let envelope = build_envelope(
                    &canonical,
                    false,
                    &message,
                    self.executor.history().ok().as_ref(),
                    &self.checkpoint,
                    None,
                );
                self.snapshot.update_entry(entry_id, |entry| {
                    entry.status = "denied".to_string();
                    entry.meta = "denied".to_string();
                    entry.output = envelope.clone();
                    entry.duration_ms = 0;
                });
                self.sync_plan();
                self.notify();
                self.history.push(ChatMessage::tool(
                    call.id.clone(),
                    canonical.clone(),
                    envelope,
                ));
                continue;
            }

            let started = Instant::now();
            let outcome = match &parsed {
                Ok(args) => execute_tool_guarded(&canonical, args, self.executor),
                Err(err) => ToolOutcome {
                    ok: false,
                    output: err.clone(),
                    image_data_url: None,
                },
            };
            let duration = started.elapsed().as_millis() as u64;
            let ok = outcome.ok;
            if !ok {
                tool_failed = true;
            }
            let history_snapshot = self.executor.history().ok();
            let envelope = build_envelope(
                &canonical,
                ok,
                &outcome.output,
                history_snapshot.as_ref(),
                &self.checkpoint,
                None,
            );
            if ok && canonical == "viewport_capture" {
                if let Some(path) = output_metric(&envelope, "capture_path") {
                    self.snapshot.last_capture = Some(format!(
                        "{} ({} x {})",
                        path,
                        outcome
                            .output
                            .lines()
                            .find_map(|line| line.strip_prefix("width:"))
                            .map(str::trim)
                            .unwrap_or("?"),
                        outcome
                            .output
                            .lines()
                            .find_map(|line| line.strip_prefix("height:"))
                            .map(str::trim)
                            .unwrap_or("?")
                    ));
                } else {
                    let summary = output_message(&envelope);
                    self.snapshot.last_capture = Some(summary);
                }
            }
            let display_output = if ok {
                envelope.clone()
            } else {
                envelope.clone()
            };
            self.steps[tool_step].status = if ok { "done" } else { "error" }.to_string();
            self.snapshot.update_entry(entry_id, |entry| {
                entry.args = arguments.clone();
                entry.status = if ok { "done" } else { "error" }.to_string();
                entry.meta = if ok { "completed" } else { "failed" }.to_string();
                entry.output = display_output.clone();
                entry.duration_ms = duration;
            });
            self.sync_plan();
            self.notify();
            self.history.push(ChatMessage::tool(
                call.id.clone(),
                canonical.clone(),
                envelope,
            ));
            if ok && canonical == "viewport_capture" {
                if let Some(data_url) = outcome.image_data_url.clone() {
                    self.history.push(ChatMessage::user_image(
                        "Viewport capture from viewport_capture. Inspect the image to verify the visual result before replying.",
                        data_url,
                    ));
                }
            }
        }
        tool_failed
    }
}
