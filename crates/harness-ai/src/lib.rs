//! Model provider adapter layer for OpenAI-compatible streaming APIs.

pub mod cancel;
pub mod config;
pub mod egress;
pub mod message;
pub mod openai;
pub mod provider;
pub mod sse;

pub use cancel::{
    cancel_reason_from_message, cancelled_message, is_cancelled_message, CancelToken,
};
pub use config::{
    chat_completions_url, normalize_mode, ProviderConfig, ProviderConfigInput,
    PublicProviderConfig, DEEPSEEK_BASE_URL, DEEPSEEK_MODEL, DEEPSEEK_MODEL_VERSION, MODE_LOCAL,
    MODE_OPENAI,
};
pub use egress::{
    EgressManifest, EgressPolicy, EgressSection, EGRESS_FORMAT_VERSION,
};
pub use message::{
    ChatMessage, ChatRequest, ChatResponse, StreamDelta, ToolCall, ToolDefinition,
};
pub use openai::{probe_openai, OpenAiProvider, ProviderProbe};
pub use provider::ModelProvider;
