//! Model provider trait implemented by network and offline providers.

use crate::cancel::CancelToken;
use crate::message::{ChatRequest, ChatResponse, StreamDelta};

pub trait ModelProvider: Send + Sync {
    fn describe(&self) -> String;

    fn chat_stream(
        &self,
        request: &ChatRequest,
        on_delta: &mut dyn FnMut(StreamDelta) -> Result<(), String>,
    ) -> Result<ChatResponse, String>;

    fn chat_stream_cancellable(
        &self,
        request: &ChatRequest,
        cancel: &CancelToken,
        on_delta: &mut dyn FnMut(StreamDelta) -> Result<(), String>,
    ) -> Result<ChatResponse, String> {
        cancel.check()?;
        self.chat_stream(request, &mut |delta| {
            cancel.check()?;
            on_delta(delta)
        })
    }
}
