//! Deterministic providers used by benchmark scenarios.

use harness_agent::LocalProvider;
use harness_ai::{ChatMessage, ChatRequest, ChatResponse, ModelProvider, StreamDelta, ToolCall};
use serde_json::Value;

/// One scripted tool call emitted by the recovery provider.
#[derive(Clone, Debug)]
pub struct RecoveryStep {
    pub tool: String,
    pub arguments: Value,
}

impl RecoveryStep {
    pub fn new(tool: &str, arguments: Value) -> Self {
        Self {
            tool: tool.to_string(),
            arguments,
        }
    }
}

/// First failing tool call followed by a corrected retry after an error result.
#[derive(Clone, Debug)]
pub struct RecoveryPlan {
    pub first: RecoveryStep,
    pub retry: RecoveryStep,
}

/// Provider factory configured per scenario.
#[derive(Clone, Debug)]
pub enum ScenarioProvider {
    Local,
    Recovery(RecoveryPlan),
    Scripted(Vec<Vec<RecoveryStep>>),
}

impl ScenarioProvider {
    pub fn create(&self) -> Box<dyn ModelProvider> {
        match self {
            ScenarioProvider::Local => Box::new(LocalProvider::new()),
            ScenarioProvider::Recovery(plan) => Box::new(RecoveryProvider::new(plan.clone())),
            ScenarioProvider::Scripted(turns) => Box::new(ScriptedProvider::new(turns.clone())),
        }
    }
}

/// Emits a deterministic sequence of tool calls per user prompt turn.
pub struct ScriptedProvider {
    turns: Vec<Vec<RecoveryStep>>,
}

impl ScriptedProvider {
    pub fn new(turns: Vec<Vec<RecoveryStep>>) -> Self {
        Self { turns }
    }
}

impl ModelProvider for ScriptedProvider {
    fn describe(&self) -> String {
        "benchmark scripted provider".to_string()
    }

    fn chat_stream(
        &self,
        request: &ChatRequest,
        on_delta: &mut dyn FnMut(StreamDelta) -> Result<(), String>,
    ) -> Result<ChatResponse, String> {
        let user_index = request
            .messages
            .iter()
            .rposition(|message| matches!(message, ChatMessage::User { .. }))
            .ok_or_else(|| "no user prompt was provided".to_string())?;
        let user_turn = request.messages[..=user_index]
            .iter()
            .filter(|message| matches!(message, ChatMessage::User { .. }))
            .count()
            .saturating_sub(1);
        let tool_outputs = request.messages[user_index + 1..]
            .iter()
            .filter(|message| matches!(message, ChatMessage::Tool { .. }))
            .count();
        let steps = self.turns.get(user_turn).map(Vec::as_slice).unwrap_or(&[]);
        let step = steps.get(tool_outputs);
        let intro = if step.is_some() {
            format!("Scripted tool step {}.", tool_outputs + 1)
        } else {
            "Done.".to_string()
        };
        on_delta(StreamDelta::Text(intro.clone()))?;
        let mut response = ChatResponse {
            content: intro,
            ..Default::default()
        };
        if let Some(step) = step {
            let arguments = serde_json::to_string(&step.arguments)
                .map_err(|err| format!("failed to encode tool arguments: {err}"))?;
            let id = format!("scripted_call_{user_turn}_{tool_outputs}");
            on_delta(StreamDelta::ToolCall {
                index: 0,
                id: Some(id.clone()),
                name: Some(step.tool.clone()),
                arguments: Some(arguments.clone()),
            })?;
            response.tool_calls.push(ToolCall {
                id,
                name: step.tool.clone(),
                arguments,
                index: 0,
            });
            response.finish_reason = Some("tool_calls".to_string());
        } else {
            response.finish_reason = Some("stop".to_string());
        }
        Ok(response)
    }
}

/// Emits a first tool call, retries once after an error result, then closes the turn.
pub struct RecoveryProvider {
    plan: RecoveryPlan,
}

impl RecoveryProvider {
    pub fn new(plan: RecoveryPlan) -> Self {
        Self { plan }
    }
}

impl ModelProvider for RecoveryProvider {
    fn describe(&self) -> String {
        "benchmark recovery provider".to_string()
    }

    fn chat_stream(
        &self,
        request: &ChatRequest,
        on_delta: &mut dyn FnMut(StreamDelta) -> Result<(), String>,
    ) -> Result<ChatResponse, String> {
        let user_index = request
            .messages
            .iter()
            .rposition(|message| matches!(message, ChatMessage::User { .. }))
            .ok_or_else(|| "no user prompt was provided".to_string())?;
        let tool_outputs: Vec<&str> = request.messages[user_index + 1..]
            .iter()
            .filter_map(|message| match message {
                ChatMessage::Tool { content, .. } => Some(content.as_str()),
                _ => None,
            })
            .collect();
        let attempt = tool_outputs.len();
        let first_failed = tool_outputs
            .first()
            .map(|output| !harness_agent::envelope::output_ok(output))
            .unwrap_or(false);
        let step = if attempt == 0 {
            Some(&self.plan.first)
        } else if attempt == 1 && first_failed {
            Some(&self.plan.retry)
        } else {
            None
        };
        let intro = if step.is_some() {
            if attempt == 0 {
                "Attempting the first tool call."
            } else {
                "Retrying with corrected parameters."
            }
        } else {
            "Done."
        };
        on_delta(StreamDelta::Text(intro.to_string()))?;
        let mut response = ChatResponse {
            content: intro.to_string(),
            ..Default::default()
        };
        if let Some(step) = step {
            let arguments = serde_json::to_string(&step.arguments)
                .map_err(|err| format!("failed to encode tool arguments: {err}"))?;
            let id = format!("recovery_call_{attempt}");
            on_delta(StreamDelta::ToolCall {
                index: 0,
                id: Some(id.clone()),
                name: Some(step.tool.clone()),
                arguments: Some(arguments.clone()),
            })?;
            response.tool_calls.push(ToolCall {
                id,
                name: step.tool.clone(),
                arguments,
                index: 0,
            });
            response.finish_reason = Some("tool_calls".to_string());
        } else {
            response.finish_reason = Some("stop".to_string());
        }
        Ok(response)
    }
}
