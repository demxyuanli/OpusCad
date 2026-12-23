//! Cooperative cancellation token shared by agent loop, providers, and tools.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const DEFAULT_REASON: &str = "cancelled by user";

#[derive(Debug, Default)]
struct CancelInner {
    cancelled: AtomicBool,
    reason: Mutex<Option<String>>,
}

#[derive(Clone, Debug, Default)]
pub struct CancelToken {
    inner: Arc<CancelInner>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self, reason: impl Into<String>) {
        if self.inner.cancelled.swap(true, Ordering::SeqCst) {
            return;
        }
        let text = reason.into();
        let text = text.trim();
        let value = if text.is_empty() {
            DEFAULT_REASON.to_string()
        } else {
            text.to_string()
        };
        if let Ok(mut reason) = self.inner.reason.lock() {
            *reason = Some(value);
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.inner.cancelled.load(Ordering::SeqCst)
    }

    pub fn reason(&self) -> String {
        self.inner
            .reason
            .lock()
            .ok()
            .and_then(|reason| reason.clone())
            .unwrap_or_else(|| DEFAULT_REASON.to_string())
    }

    pub fn check(&self) -> Result<(), String> {
        if self.is_cancelled() {
            Err(cancelled_message(&self.reason()))
        } else {
            Ok(())
        }
    }
}

pub fn cancelled_message(reason: &str) -> String {
    let trimmed = reason.trim();
    if trimmed.is_empty() {
        format!("cancelled: {DEFAULT_REASON}")
    } else {
        format!("cancelled: {trimmed}")
    }
}

pub fn is_cancelled_message(message: &str) -> bool {
    message.trim_start().starts_with("cancelled:")
}

pub fn cancel_reason_from_message(message: &str) -> String {
    message
        .trim_start()
        .strip_prefix("cancelled:")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_REASON.to_string())
}
