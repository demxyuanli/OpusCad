//! Server-sent events reader for OpenAI-compatible streaming responses.

use std::io::BufRead;

#[derive(Clone, Debug)]
pub struct SseEvent {
    pub event: Option<String>,
    pub data: String,
}

pub fn read_sse<R: BufRead>(
    reader: &mut R,
    on_event: &mut dyn FnMut(SseEvent) -> Result<(), String>,
) -> Result<(), String> {
    let mut line = String::new();
    let mut event_name: Option<String> = None;
    loop {
        line.clear();
        let read = reader
            .read_line(&mut line)
            .map_err(|err| format!("failed to read provider stream: {err}"))?;
        if read == 0 {
            break;
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            event_name = None;
            continue;
        }
        if trimmed.starts_with(':') {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("event:") {
            event_name = Some(rest.trim().to_string());
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("data:") {
            let value = rest.strip_prefix(' ').unwrap_or(rest);
            if value.is_empty() {
                continue;
            }
            on_event(SseEvent {
                event: event_name.take(),
                data: value.to_string(),
            })?;
        }
    }
    Ok(())
}
