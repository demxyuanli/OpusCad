//! Model provider trait implemented by network and offline providers.

use crate::message::{ChatRequest, ChatResponse, StreamDelta};

pub trait ModelProvider: Send + Sync {
    fn describe(&self) -> String;

    fn chat_stream(
        &self,
        request: &ChatRequest,
        on_delta: &mut dyn FnMut(StreamDelta) -> Result<(), String>,
    ) -> Result<ChatResponse, String>;
}
