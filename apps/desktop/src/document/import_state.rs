//! Import task state machine shared between tools and the UI status channel.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::DocumentState;

pub const IMPORT_STATE_IDLE: &str = "idle";
pub const IMPORT_STATE_QUEUED: &str = "queued";
pub const IMPORT_STATE_IMPORTING: &str = "importing";
pub const IMPORT_STATE_MESHING: &str = "meshing";
pub const IMPORT_STATE_READY: &str = "ready";
pub const IMPORT_STATE_FAILED: &str = "failed";
pub const IMPORT_STATE_CANCELLED: &str = "cancelled";

pub const DEFAULT_IMPORT_TIMEOUT_MS: u64 = 120_000;

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ImportTaskState {
    pub active: bool,
    pub state: String,
    pub stage: String,
    pub progress: f32,
    pub message: String,
    pub source: String,
    pub started_at_ms: u64,
    pub updated_at_ms: u64,
    pub deadline_ms: u64,
    pub error: Option<String>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

impl DocumentState {
    pub fn import_state(&self) -> ImportTaskState {
        self.import
            .lock()
            .map(|state| state.clone())
            .unwrap_or_else(|_| ImportTaskState {
                state: IMPORT_STATE_FAILED.to_string(),
                message: "import state lock poisoned".to_string(),
                error: Some("import state lock poisoned".to_string()),
                ..Default::default()
            })
    }

    pub fn begin_import_task(&self, source: &str, timeout_ms: u64) -> Result<(), String> {
        let mut state = self
            .import
            .lock()
            .map_err(|_| "import state lock poisoned".to_string())?;
        if state.active {
            return Err("another import is already running".to_string());
        }
        let now = now_ms();
        let timeout = timeout_ms.max(1_000);
        *state = ImportTaskState {
            active: true,
            state: IMPORT_STATE_QUEUED.to_string(),
            stage: "queued".to_string(),
            progress: 0.0,
            message: "Import queued".to_string(),
            source: source.to_string(),
            started_at_ms: now,
            updated_at_ms: now,
            deadline_ms: now.saturating_add(timeout),
            error: None,
        };
        Ok(())
    }

    pub fn update_import_task(
        &self,
        state_name: &str,
        stage: &str,
        progress: f32,
        message: &str,
    ) -> Result<(), String> {
        let mut state = self
            .import
            .lock()
            .map_err(|_| "import state lock poisoned".to_string())?;
        if !state.active {
            return Err("import task is not active".to_string());
        }
        if state.state == IMPORT_STATE_CANCELLED {
            return Err("cancelled: import was cancelled".to_string());
        }
        if now_ms() > state.deadline_ms {
            let error = "resource_budget_exceeded: import exceeded its stage deadline".to_string();
            state.active = false;
            state.state = IMPORT_STATE_FAILED.to_string();
            state.stage = stage.to_string();
            state.message = error.clone();
            state.error = Some(error.clone());
            state.updated_at_ms = now_ms();
            return Err(error);
        }
        state.state = state_name.to_string();
        state.stage = stage.to_string();
        state.progress = progress.clamp(0.0, 1.0);
        state.message = message.to_string();
        state.updated_at_ms = now_ms();
        Ok(())
    }

    pub fn finish_import_task(&self, terminal: &str, message: &str, error: Option<&str>) {
        if let Ok(mut state) = self.import.lock() {
            if !state.active {
                return;
            }
            state.active = false;
            state.state = terminal.to_string();
            state.stage = terminal.to_string();
            state.progress = if terminal == IMPORT_STATE_READY { 1.0 } else { state.progress };
            state.message = message.to_string();
            state.error = error.map(str::to_string);
            state.updated_at_ms = now_ms();
        }
    }

    pub fn cancel_import_task(&self) -> Result<ImportTaskState, String> {
        let mut state = self
            .import
            .lock()
            .map_err(|_| "import state lock poisoned".to_string())?;
        if state.active && state.state != IMPORT_STATE_CANCELLED {
            state.state = IMPORT_STATE_CANCELLED.to_string();
            state.stage = "cancelled".to_string();
            state.active = false;
            state.message = "Import cancelled by user".to_string();
            state.error = Some("cancelled: import cancelled by user".to_string());
            state.updated_at_ms = now_ms();
        }
        Ok(state.clone())
    }

    pub fn check_import_abort(&self) -> Result<(), String> {
        let mut state = self
            .import
            .lock()
            .map_err(|_| "import state lock poisoned".to_string())?;
        if state.state == IMPORT_STATE_CANCELLED {
            return Err("cancelled: import cancelled by user".to_string());
        }
        if state.active && now_ms() > state.deadline_ms {
            state.active = false;
            state.state = IMPORT_STATE_FAILED.to_string();
            state.stage = "timeout".to_string();
            state.message = "Import exceeded its stage deadline".to_string();
            state.error = Some(
                "resource_budget_exceeded: import exceeded its stage deadline".to_string(),
            );
            state.updated_at_ms = now_ms();
            return Err(
                "resource_budget_exceeded: import exceeded its stage deadline".to_string(),
            );
        }
        Ok(())
    }
}
