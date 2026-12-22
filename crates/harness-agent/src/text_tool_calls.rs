//! Fallback parser for tool calls emitted as text by models without native tool calling.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};

use harness_ai::ToolCall;
use serde_json::Value;

use crate::tool_defs::tool_definitions;
use crate::tools::normalize_tool_name;

static NEXT_CALL_BASE: AtomicU64 = AtomicU64::new(1);

pub struct ParsedTextToolCalls {
    pub calls: Vec<ToolCall>,
    pub remaining: String,
}

struct WrapperSpan {
    outer_start: usize,
    outer_end: usize,
    inner_start: usize,
    inner_end: usize,
}

pub fn extract_text_tool_calls(content: &str) -> Option<ParsedTextToolCalls> {
    if content.trim().is_empty() {
        return None;
    }
    let known: HashSet<String> = tool_definitions()
        .into_iter()
        .map(|definition| definition.name)
        .collect();
    let base_id = NEXT_CALL_BASE.fetch_add(1024, Ordering::Relaxed);
    let mut calls: Vec<ToolCall> = Vec::new();
    let mut removed: Vec<(usize, usize)> = Vec::new();

    let mut wrappers = wrapper_spans(content);
    wrappers.sort_by_key(|span| span.outer_start);
    let mut last_wrapper_end = 0usize;
    for span in wrappers {
        if span.outer_start < last_wrapper_end {
            continue;
        }
        let inner = &content[span.inner_start..span.inner_end];
        let before = calls.len();
        collect_from_text(inner, &known, base_id, &mut calls);
        if calls.len() > before {
            removed.push((span.outer_start, span.outer_end));
            last_wrapper_end = span.outer_end;
        }
    }

    let spans = find_json_spans(content);
    for (start, end) in spans {
        if removed
            .iter()
            .any(|(r_start, r_end)| start < *r_end && end > *r_start)
        {
            continue;
        }
        let before = calls.len();
        if let Ok(value) = serde_json::from_str::<Value>(&content[start..end]) {
            collect_from_value(&value, &known, base_id, &mut calls);
        }
        if calls.len() > before {
            removed.push((start, end));
        }
    }

    if calls.is_empty() {
        return None;
    }
    removed.sort_by_key(|(start, _)| *start);
    let mut remaining = String::new();
    let mut cursor = 0usize;
    for (start, end) in removed {
        if start < cursor {
            continue;
        }
        if start > cursor {
            remaining.push_str(&content[cursor..start]);
        }
        cursor = end;
    }
    if cursor < content.len() {
        remaining.push_str(&content[cursor..]);
    }
    let remaining = remaining
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string();
    Some(ParsedTextToolCalls { calls, remaining })
}

fn collect_from_text(
    text: &str,
    known: &HashSet<String>,
    base_id: u64,
    calls: &mut Vec<ToolCall>,
) {
    for (start, end) in find_json_spans(text) {
        if let Ok(value) = serde_json::from_str::<Value>(&text[start..end]) {
            collect_from_value(&value, known, base_id, calls);
        }
    }
}

fn collect_from_value(
    value: &Value,
    known: &HashSet<String>,
    base_id: u64,
    calls: &mut Vec<ToolCall>,
) {
    match value {
        Value::Array(items) => {
            for item in items {
                collect_from_value(item, known, base_id, calls);
            }
        }
        Value::Object(map) => {
            for key in ["tool_calls", "calls"] {
                if let Some(Value::Array(items)) = map.get(key) {
                    let before = calls.len();
                    for item in items {
                        collect_from_value(item, known, base_id, calls);
                    }
                    if calls.len() > before {
                        return;
                    }
                }
            }
            if let Some(function) = map.get("function") {
                if function.is_object() {
                    collect_from_call_object(function, known, base_id, calls);
                    return;
                }
            }
            collect_from_call_object(value, known, base_id, calls);
        }
        _ => {}
    }
}

fn collect_from_call_object(
    value: &Value,
    known: &HashSet<String>,
    base_id: u64,
    calls: &mut Vec<ToolCall>,
) {
    let Some(map) = value.as_object() else {
        return;
    };
    if map.contains_key("version") && map.contains_key("ok") && map.contains_key("message") {
        return;
    }
    let raw_name = map
        .get("name")
        .or_else(|| map.get("tool"))
        .and_then(Value::as_str);
    let Some(raw_name) = raw_name else {
        return;
    };
    let canonical = normalize_tool_name(raw_name);
    if !known.contains(&canonical) {
        return;
    }
    let arguments = ["arguments", "parameters", "input", "args"]
        .iter()
        .find_map(|key| map.get(*key))
        .map(arguments_to_string)
        .unwrap_or_else(|| "{}".to_string());
    let index = calls.len();
    calls.push(ToolCall {
        id: format!("text_call_{base_id}_{index}"),
        name: canonical,
        arguments,
        index,
    });
}

fn arguments_to_string(value: &Value) -> String {
    match value {
        Value::Null => "{}".to_string(),
        Value::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                "{}".to_string()
            } else {
                trimmed.to_string()
            }
        }
        other => other.to_string(),
    }
}

fn wrapper_spans(content: &str) -> Vec<WrapperSpan> {
    let mut spans: Vec<WrapperSpan> = Vec::new();
    let lower = content.to_ascii_lowercase();
    let open_tag = "<tool_call>";
    let close_tag = "</tool_call>";
    let mut cursor = 0usize;
    while let Some(relative) = lower[cursor..].find(open_tag) {
        let start = cursor + relative;
        let inner_start = start + open_tag.len();
        let Some(close_relative) = lower[inner_start..].find(close_tag) else {
            break;
        };
        let inner_end = inner_start + close_relative;
        let end = inner_end + close_tag.len();
        spans.push(WrapperSpan {
            outer_start: start,
            outer_end: end,
            inner_start,
            inner_end,
        });
        cursor = end;
    }

    let mut offset = 0usize;
    let mut fence_open: Option<(usize, usize)> = None;
    for line in content.split_inclusive('\n') {
        let line_trimmed = line.trim_start();
        if let Some((start, inner_start)) = fence_open {
            if line_trimmed.starts_with("```") {
                let outer_end = offset + line.len();
                let inner_end = offset;
                spans.push(WrapperSpan {
                    outer_start: start,
                    outer_end,
                    inner_start,
                    inner_end,
                });
                fence_open = None;
            }
        } else if line_trimmed.starts_with("```") {
            let indent = line.len() - line_trimmed.len();
            let start = offset + indent;
            let inner_start = offset + line.len();
            fence_open = Some((start, inner_start));
        }
        offset += line.len();
    }
    spans
}

fn find_json_spans(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'{' || byte == b'[' {
            if let Some(end) = matching_end(bytes, index) {
                spans.push((index, end));
                index = end;
                continue;
            }
        }
        index += 1;
    }
    spans
}

fn matching_end(bytes: &[u8], start: usize) -> Option<usize> {
    let open = bytes[start];
    let close = match open {
        b'{' => b'}',
        b'[' => b']',
        _ => return None,
    };
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (offset, byte) in bytes.iter().enumerate().skip(start) {
        if in_string {
            if escaped {
                escaped = false;
            } else if *byte == b'\\' {
                escaped = true;
            } else if *byte == b'"' {
                in_string = false;
            }
            continue;
        }
        if *byte == b'"' {
            in_string = true;
            continue;
        }
        if *byte == open {
            depth += 1;
        } else if *byte == close {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(offset + 1);
            }
        }
    }
    None
}
