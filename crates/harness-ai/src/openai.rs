//! OpenAI-compatible streaming chat completions provider.

use std::collections::BTreeMap;
use std::io::BufReader;
use std::time::{Duration, Instant};

use reqwest::blocking::Client;
use reqwest::header::{ACCEPT, CONTENT_TYPE};
use serde::Serialize;
use serde_json::{json, Value};

use crate::cancel::CancelToken;
use crate::config::{chat_completions_url, ProviderConfig};
use crate::message::{ChatRequest, ChatResponse, StreamDelta, ToolCall};
use crate::provider::ModelProvider;
use crate::sse::read_sse;

pub struct OpenAiProvider {
    config: ProviderConfig,
    client: Client,
}

impl OpenAiProvider {
    pub fn new(config: ProviderConfig) -> Result<Self, String> {
        let timeout = Duration::from_secs(config.timeout_secs.clamp(5, 600));
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .timeout(timeout)
            .build()
            .map_err(|err| format!("failed to build HTTP client: {err}"))?;
        Ok(Self { config, client })
    }

    fn endpoint(&self) -> String {
        chat_completions_url(&self.config.base_url)
    }

    fn request_body(&self, request: &ChatRequest) -> Value {
        let model = if request.model.trim().is_empty() {
            self.config.model.trim()
        } else {
            request.model.trim()
        };
        let include_reasoning = self.endpoint().to_ascii_lowercase().contains("deepseek")
            || model.to_ascii_lowercase().contains("deepseek")
            || model.to_ascii_lowercase().contains("reasoner");
        let messages: Vec<Value> = request
            .messages
            .iter()
            .map(|message| message.to_openai_with_reasoning(include_reasoning))
            .collect();
        let mut body = json!({
            "model": model,
            "messages": messages,
            "stream": true,
        });
        if !request.tools.is_empty() {
            let tools: Vec<Value> = request
                .tools
                .iter()
                .map(|tool| tool.to_openai())
                .collect();
            body["tools"] = Value::Array(tools);
            body["tool_choice"] = json!("auto");
        }
        if !omits_temperature(model) {
            if let Some(temperature) = request.temperature {
                body["temperature"] = json!(temperature);
            }
        }
        if let Some(max_tokens) = request.max_tokens {
            if max_tokens > 0 {
                body["max_tokens"] = json!(max_tokens);
            }
        }
        body
    }

    fn send_request(
        &self,
        request: &ChatRequest,
    ) -> Result<reqwest::blocking::Response, String> {
        let endpoint = self.endpoint();
        if endpoint.is_empty() {
            return Err("provider base URL is empty".to_string());
        }
        let body = self.request_body(request);
        let mut builder = self
            .client
            .post(&endpoint)
            .header(CONTENT_TYPE, "application/json")
            .header(ACCEPT, "text/event-stream")
            .json(&body);
        let api_key = self.config.api_key.trim();
        if !api_key.is_empty() {
            builder = builder.bearer_auth(api_key);
        }
        let response = builder
            .send()
            .map_err(|err| format!("request to {endpoint} failed: {err}"))?;
        let status = response.status();
        if !status.is_success() {
            let text = response.text().unwrap_or_default();
            let message = extract_error_message(&text);
            return Err(format!(
                "provider returned HTTP {}: {}",
                status.as_u16(),
                message
            ));
        }
        Ok(response)
    }

    fn chat_stream_inner(
        &self,
        request: &ChatRequest,
        cancel: Option<&CancelToken>,
        on_delta: &mut dyn FnMut(StreamDelta) -> Result<(), String>,
    ) -> Result<ChatResponse, String> {
        if let Some(token) = cancel {
            token.check()?;
        }
        let response = self.send_request(request)?;
        let content_type = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        if content_type.contains("application/json") {
            if let Some(token) = cancel {
                token.check()?;
            }
            let text = response
                .text()
                .map_err(|err| format!("failed to read provider response: {err}"))?;
            return parse_non_stream(&text, &mut |delta| {
                if let Some(token) = cancel {
                    token.check()?;
                }
                on_delta(delta)
            });
        }

        let mut accumulator = ToolCallAccumulator::default();
        let mut output = ChatResponse::default();
        let mut reader = BufReader::new(response);
        read_sse(&mut reader, &mut |event| {
            if let Some(token) = cancel {
                token.check()?;
            }
            if event.event.as_deref() == Some("error") {
                return Err(format!("provider stream error: {}", event.data));
            }
            let data = event.data.trim();
            if data.is_empty() || data == "[DONE]" {
                return Ok(());
            }
            let chunk: Value = serde_json::from_str(data)
                .map_err(|err| format!("invalid stream chunk: {err}"))?;
            if let Some(error) = chunk.get("error") {
                return Err(format!(
                    "provider stream error: {}",
                    extract_error_value(error)
                ));
            }
            let Some(choice) = chunk
                .get("choices")
                .and_then(|value| value.as_array())
                .and_then(|choices| choices.first())
            else {
                return Ok(());
            };
            if let Some(reason) = choice.get("finish_reason").and_then(|value| value.as_str()) {
                output.finish_reason = Some(reason.to_string());
            }
            let Some(delta) = choice.get("delta") else {
                return Ok(());
            };
            if let Some(text) = delta.get("content").and_then(|value| value.as_str()) {
                if !text.is_empty() {
                    output.content.push_str(text);
                    if let Some(token) = cancel {
                        token.check()?;
                    }
                    on_delta(StreamDelta::Text(text.to_string()))?;
                }
            }
            for key in ["reasoning_content", "reasoning"] {
                if let Some(text) = delta.get(key).and_then(|value| value.as_str()) {
                    if !text.is_empty() {
                        output.reasoning.push_str(text);
                        if let Some(token) = cancel {
                            token.check()?;
                        }
                        on_delta(StreamDelta::Reasoning(text.to_string()))?;
                    }
                }
            }
            if let Some(calls) = delta.get("tool_calls").and_then(|value| value.as_array()) {
                for call in calls {
                    let index = call
                        .get("index")
                        .and_then(|value| value.as_u64())
                        .unwrap_or(0) as usize;
                    let id = call
                        .get("id")
                        .and_then(|value| value.as_str())
                        .filter(|value| !value.is_empty())
                        .map(|value| value.to_string());
                    let function = call.get("function");
                    let name = function
                        .and_then(|value| value.get("name"))
                        .and_then(|value| value.as_str())
                        .filter(|value| !value.is_empty())
                        .map(|value| value.to_string());
                    let arguments = function
                        .and_then(|value| value.get("arguments"))
                        .and_then(value_to_arguments);
                    let delta = StreamDelta::ToolCall {
                        index,
                        id,
                        name,
                        arguments,
                    };
                    accumulator.apply(&delta);
                    if let Some(token) = cancel {
                        token.check()?;
                    }
                    on_delta(delta)?;
                }
            }
            Ok(())
        })?;
        if let Some(token) = cancel {
            token.check()?;
        }
        output.tool_calls = accumulator.finish();
        Ok(output)
    }
}

impl ModelProvider for OpenAiProvider {
    fn describe(&self) -> String {
        format!("openai-compatible / {}", self.config.model.trim())
    }

    fn chat_stream(
        &self,
        request: &ChatRequest,
        on_delta: &mut dyn FnMut(StreamDelta) -> Result<(), String>,
    ) -> Result<ChatResponse, String> {
        self.chat_stream_inner(request, None, on_delta)
    }

    fn chat_stream_cancellable(
        &self,
        request: &ChatRequest,
        cancel: &CancelToken,
        on_delta: &mut dyn FnMut(StreamDelta) -> Result<(), String>,
    ) -> Result<ChatResponse, String> {
        self.chat_stream_inner(request, Some(cancel), on_delta)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ProviderProbe {
    pub ok: bool,
    pub endpoint: String,
    pub model: String,
    pub latency_ms: u64,
    pub message: String,
}

pub fn probe_openai(config: &ProviderConfig) -> Result<ProviderProbe, String> {
    config.validate()?;
    let endpoint = config.endpoint();
    if endpoint.is_empty() {
        return Err("provider base URL is empty".to_string());
    }
    let model = config.model.trim().to_string();
    let timeout = Duration::from_secs(config.timeout_secs.clamp(5, 600).min(30));
    let client = Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(timeout)
        .build()
        .map_err(|err| format!("failed to build HTTP client: {err}"))?;
    let mut body = json!({
        "model": model,
        "messages": [{ "role": "user", "content": "Reply with exactly: OK" }],
        "stream": false,
        "max_tokens": 16,
    });
    if !omits_temperature(&model) {
        body["temperature"] = json!(0.0);
    }
    let mut builder = client
        .post(&endpoint)
        .header(CONTENT_TYPE, "application/json")
        .json(&body);
    let api_key = config.api_key.trim();
    if !api_key.is_empty() {
        builder = builder.bearer_auth(api_key);
    }
    let started = Instant::now();
    let response = builder
        .send()
        .map_err(|err| format!("request to {endpoint} failed: {err}"))?;
    let status = response.status();
    let text = response
        .text()
        .map_err(|err| format!("failed to read provider response: {err}"))?;
    if !status.is_success() {
        return Err(format!(
            "provider returned HTTP {}: {}",
            status.as_u16(),
            extract_error_message(&text)
        ));
    }
    let value: Value = serde_json::from_str(&text)
        .map_err(|err| format!("invalid provider JSON response: {err}"))?;
    if let Some(error) = value.get("error") {
        return Err(format!("provider error: {}", extract_error_value(error)));
    }
    let choice = value
        .get("choices")
        .and_then(|item| item.as_array())
        .and_then(|choices| choices.first())
        .ok_or_else(|| "provider response has no choices".to_string())?;
    let reply = choice
        .get("message")
        .and_then(|message| message.get("content"))
        .and_then(|content| content.as_str())
        .unwrap_or("")
        .trim();
    let message = if reply.is_empty() {
        "connection ok".to_string()
    } else {
        reply.chars().take(80).collect()
    };
    Ok(ProviderProbe {
        ok: true,
        endpoint,
        model,
        latency_ms: started.elapsed().as_millis() as u64,
        message,
    })
}

fn omits_temperature(model: &str) -> bool {
    let lower = model.trim().to_ascii_lowercase();
    lower.contains("deepseek")
        || lower.contains("reasoner")
        || lower.contains("-r1")
        || lower == "r1"
        || lower.contains("thinking")
        || lower.starts_with("o1")
        || lower.starts_with("o3")
        || lower.starts_with("o4")
}

fn value_to_arguments(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}

fn parse_non_stream(
    text: &str,
    on_delta: &mut dyn FnMut(StreamDelta) -> Result<(), String>,
) -> Result<ChatResponse, String> {
    let value: Value = serde_json::from_str(text)
        .map_err(|err| format!("invalid provider JSON response: {err}"))?;
    if let Some(error) = value.get("error") {
        return Err(format!("provider error: {}", extract_error_value(error)));
    }
    let choice = value
        .get("choices")
        .and_then(|item| item.as_array())
        .and_then(|choices| choices.first())
        .ok_or_else(|| "provider response has no choices".to_string())?;
    let message = choice.get("message").cloned().unwrap_or(Value::Null);
    let mut output = ChatResponse::default();
    output.finish_reason = choice
        .get("finish_reason")
        .and_then(|item| item.as_str())
        .map(|reason| reason.to_string());
    if let Some(content) = message.get("content").and_then(|item| item.as_str()) {
        if !content.is_empty() {
            output.content = content.to_string();
            on_delta(StreamDelta::Text(content.to_string()))?;
        }
    }
    for key in ["reasoning_content", "reasoning"] {
        if let Some(reasoning) = message.get(key).and_then(|item| item.as_str()) {
            if !reasoning.is_empty() {
                output.reasoning.push_str(reasoning);
                on_delta(StreamDelta::Reasoning(reasoning.to_string()))?;
            }
        }
    }
    if let Some(calls) = message.get("tool_calls").and_then(|item| item.as_array()) {
        for (index, call) in calls.iter().enumerate() {
            let id = call
                .get("id")
                .and_then(|item| item.as_str())
                .filter(|item| !item.is_empty())
                .map(|item| item.to_string())
                .unwrap_or_else(|| format!("call_{index}"));
            let function = call.get("function");
            let name = function
                .and_then(|item| item.get("name"))
                .and_then(|item| item.as_str())
                .unwrap_or("")
                .to_string();
            let arguments = function
                .and_then(|item| item.get("arguments"))
                .and_then(value_to_arguments)
                .filter(|item| !item.trim().is_empty())
                .unwrap_or_else(|| "{}".to_string());
            let tool_call = ToolCall {
                id: id.clone(),
                name: name.clone(),
                arguments: arguments.clone(),
                index,
            };
            on_delta(StreamDelta::ToolCall {
                index,
                id: Some(id),
                name: Some(name),
                arguments: Some(arguments),
            })?;
            output.tool_calls.push(tool_call);
        }
    }
    Ok(output)
}

fn extract_error_message(text: &str) -> String {
    let trimmed = text.trim();
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        if let Some(error) = value.get("error") {
            return extract_error_value(error);
        }
        if let Some(message) = value.get("message").and_then(|item| item.as_str()) {
            return message.to_string();
        }
    }
    let compact: String = trimmed.chars().take(400).collect();
    if compact.is_empty() {
        "empty error response".to_string()
    } else {
        compact
    }
}

fn extract_error_value(error: &Value) -> String {
    match error {
        Value::String(text) => text.clone(),
        Value::Object(_) => error
            .get("message")
            .and_then(|item| item.as_str())
            .map(|item| item.to_string())
            .unwrap_or_else(|| error.to_string()),
        other => other.to_string(),
    }
}

#[derive(Default)]
struct PartialToolCall {
    id: String,
    name: String,
    arguments: String,
}

#[derive(Default)]
struct ToolCallAccumulator {
    calls: BTreeMap<usize, PartialToolCall>,
}

impl ToolCallAccumulator {
    fn apply(&mut self, delta: &StreamDelta) {
        let StreamDelta::ToolCall {
            index,
            id,
            name,
            arguments,
        } = delta
        else {
            return;
        };
        let entry = self.calls.entry(*index).or_default();
        if let Some(id) = id {
            if !id.is_empty() && entry.id.is_empty() {
                entry.id = id.clone();
            }
        }
        if let Some(name) = name {
            if !name.is_empty() {
                if entry.name.is_empty() {
                    entry.name = name.clone();
                } else if name != &entry.name && !entry.name.ends_with(name.as_str()) {
                    entry.name.push_str(name);
                }
            }
        }
        if let Some(arguments) = arguments {
            entry.arguments.push_str(arguments);
        }
    }

    fn finish(self) -> Vec<ToolCall> {
        self.calls
            .into_iter()
            .map(|(index, partial)| {
                let id = if partial.id.is_empty() {
                    format!("call_{index}")
                } else {
                    partial.id
                };
                let arguments = if partial.arguments.trim().is_empty() {
                    "{}".to_string()
                } else {
                    partial.arguments
                };
                ToolCall {
                    id,
                    name: partial.name,
                    arguments,
                    index,
                }
            })
            .collect()
    }
}
