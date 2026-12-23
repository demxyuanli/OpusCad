//! Runner turn-end wrap-up and tool-call execution helpers.

use std::time::Instant;

use harness_ai::{ChatMessage, ChatRequest, ToolCall};

use crate::context::build_messages;
use crate::envelope::{
    build_envelope, build_envelope_with_evidence, output_metric, output_message,
};
use crate::mode::{mode_denial_hint, mode_denies_tool};
use crate::plan_preview::describe_plan_step;
use crate::policy::{
    tool_requires_high_risk_confirmation, tool_risk_reason_with_plugins,
    tool_risk_with_plugins, ApprovalDecision, ApprovalRequest, ToolRisk,
};
use crate::session::TimelineEntry;
use crate::task_state::TaskState;
use crate::tools::{
    display_tool_name, execute_tool_guarded, parse_tool_args, tool_step_label, ToolOutcome,
};

use super::{
    push_preview_step, Runner, APPROVAL_TIMEOUT_SECS, MAX_SELF_CORRECTION_RETRIES,
};
impl Runner<'_> {
    /// End the turn once the self-correction budget is exhausted. Ask the model
    /// for a tool-free wrap-up so the user still learns what succeeded and what
    /// failed, falling back to a fixed notice when the model call fails.
    pub(super) fn stop_after_retry_limit(&mut self) {
        if self.is_cancelled() {
            self.stop_cancelled();
            return;
        }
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
        let cancel = self.cancel.clone();
        match self
            .provider
            .chat_stream_cancellable(&request, &cancel, &mut |_| Ok(()))
        {
            Ok(response) => {
                if self.is_cancelled() {
                    self.stop_cancelled();
                    return;
                }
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
                if self.is_cancelled() || harness_ai::is_cancelled_message(&err) {
                    self.stop_cancelled();
                    return;
                }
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
        self.push_result_entry("error", "Stopped after exhausting the tool self-correction budget.");
        self.snapshot.finish_task(TaskState::Failed);
        self.notify();
    }

    pub(super) fn skip_remaining_calls(&mut self, calls: &[ToolCall], reason: &str) {
        let cancel_message = harness_ai::cancelled_message(reason);
        for call in calls {
            let canonical = call.name.clone();
            let display = display_tool_name(&canonical);
            self.snapshot.push_entry(TimelineEntry {
                kind: "tool".to_string(),
                title: display.clone(),
                tool: display.clone(),
                args: call.arguments.clone(),
                status: "skipped".to_string(),
                meta: "cancelled".to_string(),
                output: "Not started: turn cancelled.".to_string(),
                checkpoint: self.checkpoint.clone(),
                ..Default::default()
            });
            let envelope = build_envelope(
                &canonical,
                false,
                &cancel_message,
                self.executor.history().ok().as_ref(),
                &self.checkpoint,
                None,
            );
            self.history.push(ChatMessage::tool(
                call.id.clone(),
                canonical,
                envelope,
            ));
        }
        self.notify();
    }

    pub(super) fn execute_calls(&mut self, calls: &[ToolCall]) -> bool {
        let mut tool_failed = false;
        for (index, call) in calls.iter().enumerate() {
            if self.is_cancelled() {
                let reason = self.cancel_reason();
                if index < calls.len() {
                    let remaining = calls[index..].to_vec();
                    self.skip_remaining_calls(&remaining, &reason);
                }
                return tool_failed;
            }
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

            let schema = self
                .tools
                .iter()
                .find(|definition| definition.name == canonical)
                .map(|definition| &definition.parameters);
            if let (Ok(args), Some(schema)) = (&parsed, schema) {
                if let Err(err) = crate::tool_schema::validate_arguments(&canonical, schema, args) {
                    tool_failed = true;
                    let envelope = build_envelope(
                        &canonical,
                        false,
                        &err,
                        self.executor.history().ok().as_ref(),
                        &self.checkpoint,
                        None,
                    );
                    self.snapshot.update_entry(entry_id, |entry| {
                        entry.status = "error".to_string();
                        entry.meta = "invalid arguments".to_string();
                        entry.output = envelope.clone();
                    });
                    self.audit_tool(&display, &arguments, "rejected", &err, None);
                    self.add_step(&format!("Rejected invalid arguments for {display}"), "error");
                    self.sync_plan();
                    self.notify();
                    self.history.push(ChatMessage::tool(
                        call.id.clone(),
                        canonical.clone(),
                        envelope,
                    ));
                    continue;
                }
            }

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
                self.audit_tool(&display, &arguments, "denied", &denial, None);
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
            let preview = describe_plan_step(&canonical, &parsed, &arguments, risk.as_str());
            push_preview_step(&mut self.steps, &step_label, "running", &preview);
            let tool_step = self.steps.len() - 1;
            self.sync_plan();
            self.notify();

            let mut denied_reason: Option<String> = None;
            let high_risk = tool_requires_high_risk_confirmation(&canonical, &self.plugins);
            if (self.config.confirm_risky_tools || high_risk) && risk == ToolRisk::Confirm {
                let base_reason = tool_risk_reason_with_plugins(&canonical, &self.plugins);
                let total_steps = if high_risk { 2 } else { 1 };
                let mut approved_early = false;
                for step_index in 1..=total_steps {
                    let secondary = step_index > 1;
                    let reason = if secondary {
                        format!(
                            "secondary confirmation required for high-risk action ({base_reason})"
                        )
                    } else if high_risk {
                        format!("high-risk action (step 1 of 2): {base_reason}")
                    } else {
                        base_reason.clone()
                    };
                    let request = ApprovalRequest {
                        id: entry_id,
                        tool: display.clone(),
                        arguments: arguments.clone(),
                        reason: reason.clone(),
                        timeout_secs: APPROVAL_TIMEOUT_SECS,
                        high_risk,
                        secondary,
                    };
                    let meta = if high_risk {
                        if secondary {
                            "awaiting secondary confirmation (2/2)".to_string()
                        } else {
                            "awaiting high-risk approval (1/2)".to_string()
                        }
                    } else {
                        "awaiting approval".to_string()
                    };
                    self.snapshot.update_entry(entry_id, |entry| {
                        entry.status = "pending".to_string();
                        entry.meta = meta.clone();
                        entry.approval_id = entry_id;
                        entry.risk = risk.as_str().to_string();
                        entry.output = if secondary {
                            format!("Awaiting secondary confirmation: {}", request.reason)
                        } else {
                            format!("Awaiting user approval: {}", request.reason)
                        };
                    });
                    self.steps[tool_step].label = if secondary {
                        format!("Awaiting secondary confirmation for {display}")
                    } else if high_risk {
                        format!("Awaiting high-risk approval (1/2) for {display}")
                    } else {
                        format!("Awaiting approval for {display}")
                    };
                    self.sync_plan();
                    self.notify();

                    match self.executor.request_approval(&request) {
                        Ok(ApprovalDecision::Approved) => {
                            if secondary || step_index == total_steps {
                                approved_early = true;
                            }
                        }
                        Ok(ApprovalDecision::Denied(reason)) => {
                            denied_reason = Some(if secondary {
                                format!("secondary confirmation denied: {reason}")
                            } else {
                                reason
                            });
                            break;
                        }
                        Err(err) => {
                            denied_reason = Some(format!("approval failed: {err}"));
                            break;
                        }
                    }
                    if self.is_cancelled() {
                        break;
                    }
                }
                if approved_early && denied_reason.is_none() && !self.is_cancelled() {
                    self.steps[tool_step].label = step_label.clone();
                    self.snapshot.update_entry(entry_id, |entry| {
                        entry.status = "running".to_string();
                        entry.meta = if high_risk {
                            "approved after secondary confirmation".to_string()
                        } else {
                            "approved".to_string()
                        };
                        entry.output = "Approved. Executing tool...".to_string();
                    });
                    self.sync_plan();
                    self.notify();
                }
            }

            if self.is_cancelled() {
                let reason = self.cancel_reason();
                self.steps[tool_step].status = "cancelled".to_string();
                self.snapshot.update_entry(entry_id, |entry| {
                    entry.status = "cancelled".to_string();
                    entry.meta = "cancelled".to_string();
                    entry.output = "Cancelled while awaiting approval.".to_string();
                    entry.duration_ms = 0;
                    entry.approval_id = 0;
                });
                self.audit_tool(&display, &arguments, "cancelled", "cancelled while awaiting approval", None);
                self.sync_plan();
                self.notify();
                if index + 1 < calls.len() {
                    self.skip_remaining_calls(&calls[index + 1..], &reason);
                }
                return tool_failed;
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
                self.audit_tool(&display, &arguments, "denied", &reason, None);
                self.sync_plan();
                self.notify();
                self.history.push(ChatMessage::tool(
                    call.id.clone(),
                    canonical.clone(),
                    envelope,
                ));
                continue;
            }

            let mut tool_ids = crate::logging::current_ids();
            if tool_ids.turn_id.is_empty() {
                tool_ids.turn_id = self.checkpoint.clone();
            }
            tool_ids = tool_ids.with_tool(&call.id, &format!("{}-{}", tool_ids.turn_id, call.id));
            crate::logging::set_current_ids(tool_ids.clone());
            crate::logging::emit_event(
                "tool.started",
                &format!("tool {canonical} started"),
                &tool_ids,
            );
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
            let result_label = if ok {
                "succeeded"
            } else if self.is_cancelled() {
                "cancelled"
            } else {
                "failed"
            };
            crate::logging::emit_event(
                "tool.finished",
                &format!("tool {canonical} {result_label} in {duration} ms"),
                &{
                    let mut ids = tool_ids.clone();
                    ids.result = result_label.to_string();
                    ids
                },
            );
            if !ok && self.is_cancelled() {
                let reason = self.cancel_reason();
                let message = harness_ai::cancelled_message(&reason);
                let envelope = build_envelope(
                    &canonical,
                    false,
                    &message,
                    self.executor.history().ok().as_ref(),
                    &self.checkpoint,
                    None,
                );
                self.steps[tool_step].status = "cancelled".to_string();
                self.snapshot.update_entry(entry_id, |entry| {
                    entry.args = arguments.clone();
                    entry.status = "cancelled".to_string();
                    entry.meta = "cancelled".to_string();
                    entry.output = envelope.clone();
                    entry.duration_ms = duration;
                    entry.approval_id = 0;
                });
                self.audit_tool(&display, &arguments, "cancelled", &reason, None);
                self.sync_plan();
                self.notify();
                self.history.push(ChatMessage::tool(
                    call.id.clone(),
                    canonical.clone(),
                    envelope,
                ));
                if index + 1 < calls.len() {
                    self.skip_remaining_calls(&calls[index + 1..], &reason);
                }
                return tool_failed;
            }
            if !ok {
                tool_failed = true;
            }
            let history_snapshot = self.executor.history().ok();
            let evidence = self.executor.active_evidence();
            let evidence_scope = evidence
                .as_ref()
                .map(|bundle| (bundle.document_id.clone(), bundle.revision_id))
                .or_else(|| {
                    self.executor
                        .checkpoint_scope()
                        .map(|(_, document_id, revision_id)| (document_id, revision_id))
                })
                .unwrap_or_else(|| (self.document_id.clone(), self.revision_id));
            let envelope = build_envelope_with_evidence(
                &canonical,
                ok,
                &outcome.output,
                history_snapshot.as_ref(),
                &self.checkpoint,
                evidence.as_ref(),
            );
            if ok && canonical == "viewport_capture" {
                let mode = output_metric(&envelope, "capture_mode")
                    .unwrap_or_else(|| crate::tools::CAPTURE_RENDER_SIMULATED.to_string());
                let reason = output_metric(&envelope, "capture_reason").unwrap_or_default();
                if let Some(path) = output_metric(&envelope, "capture_path") {
                    let detail = format!(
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
                    );
                    let annotated = if reason.is_empty() {
                        format!("[{mode}] {detail}")
                    } else {
                        format!("[{mode}] {detail} - {reason}")
                    };
                    self.snapshot.last_capture = Some(annotated);
                } else {
                    let summary = output_message(&envelope);
                    self.snapshot.last_capture = Some(format!("[{mode}] {summary}"));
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
                entry.document_id = evidence_scope.0.clone();
                entry.revision_id = evidence_scope.1;
                entry.evidence = evidence.clone();
            });
            self.sync_plan();
            self.notify();
            self.history.push(ChatMessage::tool(
                call.id.clone(),
                canonical.clone(),
                envelope,
            ));
            let mut audit_reason = output_message(&display_output);
            if let Some(tag) = crate::untrusted::detect_injection_attempt(&outcome.output) {
                crate::logging::emit_event(
                    "security.injection_suspected",
                    &format!(
                        "tool output for {canonical} contained untrusted instruction pattern '{tag}'; treated as data"
                    ),
                    &tool_ids,
                );
                audit_reason = format!("injection_suspected:{tag}; {audit_reason}");
            }
            let evidence_id = evidence.as_ref().map(|bundle| bundle.id.clone());
            self.audit_tool(
                &display,
                &arguments,
                if ok { "succeeded" } else { "failed" },
                &audit_reason,
                evidence_id,
            );
            if ok
                && canonical == "viewport_capture"
                && self.config.egress.include_screenshots
            {
                if let Some(data_url) = outcome.image_data_url.clone() {
                    self.history.push(ChatMessage::user_image(
                        "Viewport capture from viewport_capture. Inspect the image to verify the visual result before replying.",
                        data_url,
                    ));
                }
            }
            if self.is_cancelled() {
                let reason = self.cancel_reason();
                if index + 1 < calls.len() {
                    self.skip_remaining_calls(&calls[index + 1..], &reason);
                }
                return tool_failed;
            }
        }
        tool_failed
    }
}
