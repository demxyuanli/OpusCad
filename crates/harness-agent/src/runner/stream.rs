//! Streaming timeline projection for assistant text, reasoning, and tool calls.

use std::collections::BTreeMap;

use harness_ai::{ChatResponse, StreamDelta};

use crate::session::{HarnessSnapshot, TimelineEntry};
use crate::tools::{display_tool_name, normalize_tool_name};

#[derive(Default)]
pub(super) struct StreamState {
    pub(super) checkpoint: String,
    pub(super) text_entry: Option<u64>,
    pub(super) thought_entry: Option<u64>,
    pub(super) tool_entries: BTreeMap<usize, u64>,
    pub(super) tool_names: BTreeMap<usize, String>,
    pub(super) tool_args: BTreeMap<usize, String>,
}

impl StreamState {
    pub(super) fn apply(
        &mut self,
        snapshot: &mut HarnessSnapshot,
        on_snapshot: &mut dyn FnMut(&HarnessSnapshot),
        delta: StreamDelta,
    ) {
        match delta {
            StreamDelta::Text(chunk) => {
                if chunk.is_empty() {
                    return;
                }
                let id = match self.text_entry {
                    Some(id) => id,
                    None => {
                        let id = snapshot.push_entry(TimelineEntry {
                            kind: "assistant".to_string(),
                            title: "Agent".to_string(),
                            status: "streaming".to_string(),
                            meta: "streaming".to_string(),
                            checkpoint: self.checkpoint.clone(),
                            ..Default::default()
                        });
                        self.text_entry = Some(id);
                        id
                    }
                };
                snapshot.update_entry(id, |entry| entry.body.push_str(&chunk));
            }
            StreamDelta::Reasoning(chunk) => {
                if chunk.is_empty() {
                    return;
                }
                let id = match self.thought_entry {
                    Some(id) => id,
                    None => {
                        let id = snapshot.push_entry(TimelineEntry {
                            kind: "thought".to_string(),
                            title: "Reasoning".to_string(),
                            status: "streaming".to_string(),
                            meta: "reasoning".to_string(),
                            checkpoint: self.checkpoint.clone(),
                            ..Default::default()
                        });
                        self.thought_entry = Some(id);
                        id
                    }
                };
                snapshot.update_entry(id, |entry| entry.body.push_str(&chunk));
            }
            StreamDelta::ToolCall {
                index,
                id: _,
                name,
                arguments,
            } => {
                let entry_id = match self.tool_entries.get(&index).copied() {
                    Some(id) => id,
                    None => {
                        let id = snapshot.push_entry(TimelineEntry {
                            kind: "tool".to_string(),
                            title: "Preparing tool call".to_string(),
                            status: "running".to_string(),
                            meta: "streaming arguments".to_string(),
                            output: "Receiving tool call stream...".to_string(),
                            checkpoint: self.checkpoint.clone(),
                            ..Default::default()
                        });
                        self.tool_entries.insert(index, id);
                        id
                    }
                };
                if let Some(name) = name {
                    if !name.is_empty() {
                        let current = self.tool_names.entry(index).or_default();
                        if current.is_empty() {
                            *current = name.clone();
                        } else if name != *current && !current.ends_with(&name) {
                            current.push_str(&name);
                        }
                        let display = display_tool_name(&normalize_tool_name(current));
                        snapshot.update_entry(entry_id, |entry| {
                            entry.tool = display.clone();
                            entry.title = display;
                        });
                    }
                }
                if let Some(chunk) = arguments {
                    if !chunk.is_empty() {
                        self.tool_args
                            .entry(index)
                            .or_default()
                            .push_str(&chunk);
                        if let Some(text) = self.tool_args.get(&index).cloned() {
                            snapshot.update_entry(entry_id, |entry| entry.args = text);
                        }
                    }
                }
            }
        }
        on_snapshot(snapshot);
    }

    pub(super) fn finish(
        &mut self,
        snapshot: &mut HarnessSnapshot,
        response: &ChatResponse,
        has_tools: bool,
        failed: bool,
    ) {
        let (status, meta) = if has_tools {
            ("done", "tool calls")
        } else if failed {
            ("error", "failed")
        } else {
            ("done", "completed")
        };
        if let Some(id) = self.text_entry.take() {
            if has_tools && response.content.trim().is_empty() {
                snapshot.remove_entry(id);
            } else {
                snapshot.update_entry(id, |entry| {
                    entry.body = response.content.clone();
                    entry.status = status.to_string();
                    entry.meta = meta.to_string();
                });
            }
        } else if !response.content.trim().is_empty() {
            snapshot.push_entry(TimelineEntry {
                kind: "assistant".to_string(),
                title: "Agent".to_string(),
                body: response.content.clone(),
                status: status.to_string(),
                meta: meta.to_string(),
                checkpoint: self.checkpoint.clone(),
                ..Default::default()
            });
        }
        if let Some(id) = self.thought_entry.take() {
            snapshot.update_entry(id, |entry| {
                if !response.reasoning.is_empty() {
                    entry.body = response.reasoning.clone();
                }
                entry.status = "done".to_string();
                entry.meta = "reasoning".to_string();
            });
        } else if !response.reasoning.trim().is_empty() {
            snapshot.push_entry(TimelineEntry {
                kind: "thought".to_string(),
                title: "Reasoning".to_string(),
                body: response.reasoning.clone(),
                status: "done".to_string(),
                meta: "reasoning".to_string(),
                checkpoint: self.checkpoint.clone(),
                ..Default::default()
            });
        }
    }

    pub(super) fn cancel(&mut self, snapshot: &mut HarnessSnapshot, reason: &str) {
        if let Some(id) = self.text_entry.take() {
            snapshot.update_entry(id, |entry| {
                entry.status = "cancelled".to_string();
                entry.meta = "cancelled".to_string();
                if !reason.is_empty() && !entry.body.contains(reason) {
                    if !entry.body.is_empty() && !entry.body.ends_with('\n') {
                        entry.body.push('\n');
                    }
                    entry.body.push_str(&format!("[Turn cancelled: {reason}]"));
                }
            });
        }
        if let Some(id) = self.thought_entry.take() {
            snapshot.update_entry(id, |entry| {
                entry.status = "done".to_string();
                entry.meta = "reasoning".to_string();
            });
        }
        let tool_ids: Vec<u64> = self.tool_entries.values().copied().collect();
        for id in tool_ids {
            snapshot.update_entry(id, |entry| {
                entry.status = "cancelled".to_string();
                entry.meta = "cancelled".to_string();
                entry.output = "Cancelled before execution.".to_string();
            });
        }
        self.tool_entries.clear();
    }

    pub(super) fn fail(&mut self, snapshot: &mut HarnessSnapshot) {
        if let Some(id) = self.text_entry.take() {
            snapshot.update_entry(id, |entry| {
                entry.status = "error".to_string();
                entry.meta = "stream failed".to_string();
            });
        }
        if let Some(id) = self.thought_entry.take() {
            snapshot.update_entry(id, |entry| {
                entry.status = "done".to_string();
                entry.meta = "reasoning".to_string();
            });
        }
        let tool_ids: Vec<u64> = self.tool_entries.values().copied().collect();
        for id in tool_ids {
            snapshot.update_entry(id, |entry| {
                entry.status = "error".to_string();
                entry.meta = "stream failed".to_string();
                entry.output = "Stream aborted before tool execution.".to_string();
            });
        }
        self.tool_entries.clear();
    }
}
