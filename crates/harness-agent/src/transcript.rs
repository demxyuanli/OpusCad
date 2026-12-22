//! Markdown transcript export for agent sessions, useful for sharing and debugging.

use std::time::{SystemTime, UNIX_EPOCH};

use harness_ai::ChatMessage;
use serde_json::Value;

use crate::session::{HarnessSnapshot, TimelineEntry};

struct UtcParts {
    year: i64,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
}

fn now_utc() -> UtcParts {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    UtcParts {
        year,
        month,
        day,
        hour: (rem / 3_600) as u32,
        minute: ((rem % 3_600) / 60) as u32,
        second: (rem % 60) as u32,
    }
}

/// Howard Hinnant's civil_from_days algorithm, days since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if month <= 2 { y + 1 } else { y };
    (year, month, day)
}

fn timestamp_label() -> String {
    let now = now_utc();
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
        now.year, now.month, now.day, now.hour, now.minute, now.second
    )
}

/// Compact UTC stamp suitable for file names.
pub fn file_stamp() -> String {
    let now = now_utc();
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        now.year, now.month, now.day, now.hour, now.minute, now.second
    )
}

fn fence_for(text: &str) -> String {
    let mut longest = 0usize;
    let mut current = 0usize;
    for ch in text.chars() {
        if ch == '`' {
            current += 1;
            if current > longest {
                longest = current;
            }
        } else {
            current = 0;
        }
    }
    "`".repeat(longest.max(2) + 1)
}

fn code_block(lang: &str, text: &str) -> String {
    let fence = fence_for(text);
    let trimmed = text.trim_end_matches(['\n', '\r']);
    if lang.is_empty() {
        format!("{fence}\n{trimmed}\n{fence}")
    } else {
        format!("{fence}{lang}\n{trimmed}\n{fence}")
    }
}

fn pretty_json_or_raw(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
            if let Ok(pretty) = serde_json::to_string_pretty(&value) {
                return pretty;
            }
        }
    }
    trimmed.to_string()
}

fn render_timeline_entry(entry: &TimelineEntry, out: &mut String) {
    out.push_str(&format!(
        "### #{} {} - {} [{}]\n\n",
        entry.id, entry.kind, entry.title, entry.status
    ));
    if !entry.meta.is_empty() || !entry.checkpoint.is_empty() {
        let mut parts: Vec<String> = Vec::new();
        if !entry.meta.is_empty() {
            parts.push(format!("meta: {}", entry.meta));
        }
        if !entry.checkpoint.is_empty() {
            parts.push(format!("checkpoint: {}", entry.checkpoint));
        }
        out.push_str(&format!("_{}_\n\n", parts.join(" | ")));
    }
    if !entry.body.is_empty() {
        out.push_str(entry.body.trim_end());
        out.push_str("\n\n");
    }
    if !entry.steps.is_empty() {
        out.push_str("Steps:\n\n");
        for step in &entry.steps {
            out.push_str(&format!(
                "- [{}] {} (id {})\n",
                step.status, step.label, step.id
            ));
        }
        out.push('\n');
    }
    if !entry.tool.is_empty() {
        out.push_str(&format!("**Tool:** `{}`\n\n", entry.tool));
    }
    if !entry.args.trim().is_empty() {
        out.push_str("Arguments:\n\n");
        out.push_str(&code_block("json", &pretty_json_or_raw(&entry.args)));
        out.push_str("\n\n");
    }
    if !entry.output.trim().is_empty() {
        out.push_str("Output:\n\n");
        out.push_str(&code_block("text", &pretty_json_or_raw(&entry.output)));
        out.push_str("\n\n");
    }
    if entry.duration_ms > 0 {
        out.push_str(&format!("Duration: {} ms\n\n", entry.duration_ms));
    }
}

fn render_message(index: usize, message: &ChatMessage, out: &mut String) {
    match message {
        ChatMessage::System { content } => {
            out.push_str(&format!("### {index}. System\n\n"));
            out.push_str(&code_block("text", content));
            out.push_str("\n\n");
        }
        ChatMessage::User { content } => {
            out.push_str(&format!("### {index}. User\n\n"));
            out.push_str(content.trim_end());
            out.push_str("\n\n");
        }
        ChatMessage::UserImage {
            content,
            image_data_url,
        } => {
            out.push_str(&format!("### {index}. User (image)\n\n"));
            out.push_str(content.trim_end());
            out.push_str("\n\n");
            let prefix: String = image_data_url.chars().take(40).collect();
            out.push_str(&format!(
                "![viewport capture]({prefix}...)\n\n_Image data URL omitted: {} characters._\n\n",
                image_data_url.chars().count()
            ));
        }
        ChatMessage::Assistant {
            content,
            tool_calls,
            reasoning,
        } => {
            out.push_str(&format!("### {index}. Assistant\n\n"));
            if !reasoning.trim().is_empty() {
                out.push_str("<details>\n<summary>Reasoning</summary>\n\n");
                out.push_str(&code_block("text", reasoning));
                out.push_str("\n\n</details>\n\n");
            }
            if !content.trim().is_empty() {
                out.push_str(content.trim_end());
                out.push('\n');
            } else {
                out.push_str("_(no text content)_\n");
            }
            out.push('\n');
            for call in tool_calls {
                out.push_str(&format!(
                    "#### Tool Call: `{}` (id `{}`)\n\n",
                    call.name, call.id
                ));
                out.push_str(&code_block("json", &pretty_json_or_raw(&call.arguments)));
                out.push_str("\n\n");
            }
        }
        ChatMessage::Tool {
            tool_call_id,
            name,
            content,
        } => {
            out.push_str(&format!(
                "### {index}. Tool Result: `{name}` (id `{tool_call_id}`)\n\n"
            ));
            out.push_str(&code_block("json", &pretty_json_or_raw(content)));
            out.push_str("\n\n");
        }
    }
}

/// Render the full conversation (timeline + raw model messages) as Markdown.
pub fn render_markdown(snapshot: &HarnessSnapshot, messages: &[ChatMessage]) -> String {
    let mut out = String::new();
    out.push_str("# 3DExplorer Conversation\n\n");
    out.push_str(&format!("- Title: {}\n", snapshot.title));
    out.push_str(&format!("- Session: {}\n", snapshot.session_id));
    out.push_str(&format!("- Mode: {}\n", snapshot.mode.as_str()));
    out.push_str(&format!("- Planner: {}\n", snapshot.runtime.planner));
    out.push_str(&format!("- Turns: {}\n", snapshot.prompt_count));
    out.push_str(&format!("- Status: {}\n", if snapshot.busy { "running" } else { "idle" }));
    if let Some(capture) = snapshot.last_capture.as_deref() {
        out.push_str(&format!("- Last capture: {capture}\n"));
    }
    out.push_str(&format!("- Exported: {}\n\n", timestamp_label()));

    if !snapshot.checkpoints.is_empty() {
        out.push_str("## Checkpoints\n\n");
        out.push_str("| ID | Turn | Label | Timeline length | History length |\n");
        out.push_str("| --- | --- | --- | --- | --- |\n");
        for checkpoint in &snapshot.checkpoints {
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} |\n",
                checkpoint.id,
                checkpoint.turn,
                checkpoint.label.replace('|', "\\|"),
                checkpoint.timeline_len,
                checkpoint.history_len
            ));
        }
        out.push('\n');
    }

    out.push_str("## Timeline\n\n");
    if snapshot.timeline.is_empty() {
        out.push_str("_No timeline entries._\n\n");
    } else {
        for entry in &snapshot.timeline {
            render_timeline_entry(entry, &mut out);
        }
    }

    out.push_str("## Model Messages\n\n");
    if messages.is_empty() {
        out.push_str("_No model messages recorded._\n\n");
    } else {
        for (index, message) in messages.iter().enumerate() {
            render_message(index + 1, message, &mut out);
        }
    }

    if let Some(plan) = snapshot.pending_plan.as_ref() {
        out.push_str("## Pending Plan\n\n");
        out.push_str(&format!("- Checkpoint: {}\n", plan.checkpoint));
        out.push_str(&format!("- Plan id: {}\n\n", plan.plan_id));
        if !plan.content.trim().is_empty() {
            out.push_str(plan.content.trim_end());
            out.push_str("\n\n");
        }
        for call in &plan.calls {
            out.push_str(&format!(
                "- `{}` ({}) `{}`\n",
                call.name, call.id, call.arguments
            ));
        }
        out.push('\n');
    }

    out
}
