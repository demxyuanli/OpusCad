//! Chat messages, tool definitions, and streaming delta types.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: String,
    #[serde(default)]
    pub index: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ChatMessage {
    System { content: String },
    User { content: String },
    UserImage {
        content: String,
        image_data_url: String,
    },
    Assistant {
        content: String,
        tool_calls: Vec<ToolCall>,
        #[serde(default)]
        reasoning: String,
    },
    Tool {
        tool_call_id: String,
        name: String,
        content: String,
    },
}

impl ChatMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self::System {
            content: content.into(),
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self::User {
            content: content.into(),
        }
    }

    pub fn user_image(content: impl Into<String>, image_data_url: impl Into<String>) -> Self {
        Self::UserImage {
            content: content.into(),
            image_data_url: image_data_url.into(),
        }
    }

    pub fn assistant(content: impl Into<String>, tool_calls: Vec<ToolCall>) -> Self {
        Self::assistant_with_reasoning(content, "", tool_calls)
    }

    pub fn assistant_with_reasoning(
        content: impl Into<String>,
        reasoning: impl Into<String>,
        tool_calls: Vec<ToolCall>,
    ) -> Self {
        Self::Assistant {
            content: content.into(),
            tool_calls,
            reasoning: reasoning.into(),
        }
    }

    pub fn tool(tool_call_id: impl Into<String>, name: impl Into<String>, content: impl Into<String>) -> Self {
        Self::Tool {
            tool_call_id: tool_call_id.into(),
            name: name.into(),
            content: content.into(),
        }
    }

    pub fn to_openai(&self) -> Value {
        self.to_openai_with_reasoning(false)
    }

    pub fn to_openai_with_reasoning(&self, include_reasoning: bool) -> Value {
        match self {
            ChatMessage::System { content } => json!({ "role": "system", "content": content }),
            ChatMessage::User { content } => json!({ "role": "user", "content": content }),
            ChatMessage::UserImage {
                content,
                image_data_url,
            } => json!({
                "role": "user",
                "content": [
                    { "type": "text", "text": content },
                    { "type": "image_url", "image_url": { "url": image_data_url } }
                ]
            }),
            ChatMessage::Assistant {
                content,
                tool_calls,
                reasoning,
            } => {
                let mut message = json!({ "role": "assistant" });
                if tool_calls.is_empty() {
                    message["content"] = json!(content);
                } else {
                    message["content"] = if content.is_empty() {
                        Value::Null
                    } else {
                        json!(content)
                    };
                    let calls: Vec<Value> = tool_calls
                        .iter()
                        .map(|call| {
                            json!({
                                "id": call.id,
                                "type": "function",
                                "function": {
                                    "name": call.name,
                                    "arguments": call.arguments,
                                }
                            })
                        })
                        .collect();
                    message["tool_calls"] = Value::Array(calls);
                }
                if include_reasoning {
                    // DeepSeek thinking mode requires reasoning_content on every earlier
                    // assistant message whenever tools are present, including final answers.
                    message["reasoning_content"] = json!(reasoning);
                }
                message
            }
            ChatMessage::Tool {
                tool_call_id,
                name: _,
                content,
            } => json!({
                "role": "tool",
                "tool_call_id": tool_call_id,
                "content": content,
            }),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

impl ToolDefinition {
    pub fn to_openai(&self) -> Value {
        json!({
            "type": "function",
            "function": {
                "name": self.name,
                "description": self.description,
                "parameters": self.parameters,
            }
        })
    }
}

#[derive(Clone, Debug)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    pub tools: Vec<ToolDefinition>,
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StreamDelta {
    Text(String),
    Reasoning(String),
    ToolCall {
        index: usize,
        id: Option<String>,
        name: Option<String>,
        arguments: Option<String>,
    },
}

#[derive(Clone, Debug, Default)]
pub struct ChatResponse {
    pub content: String,
    pub reasoning: String,
    pub tool_calls: Vec<ToolCall>,
    pub finish_reason: Option<String>,
}
