//! Process-isolated kernel import and meshing through the worker boundary.

use std::path::Path;
use std::time::Duration;

use harness_cad::worker::{KernelWorker, WorkerImportResult};
use harness_cad::{ImportFormat, Unit};

use super::import_state::DEFAULT_IMPORT_TIMEOUT_MS;
use super::DocumentState;

impl DocumentState {
    pub fn import_via_kernel_worker<F>(
        &self,
        path: &Path,
        format: Option<ImportFormat>,
        unit: Unit,
        deflection: f64,
        abort: F,
    ) -> Result<WorkerImportResult, String>
    where
        F: FnMut() -> Result<(), String>,
    {
        let mut guard = self
            .kernel_worker
            .lock()
            .map_err(|_| "kernel worker lock poisoned".to_string())?;
        if guard.is_none() {
            *guard = Some(KernelWorker::spawn_default()?);
        }
        let worker = guard
            .as_mut()
            .ok_or_else(|| "kernel worker unavailable".to_string())?;
        let timeout = Duration::from_millis(DEFAULT_IMPORT_TIMEOUT_MS);
        let result = worker.import(path, format, unit, deflection, timeout, abort);
        if let Err(err) = &result {
            if err.starts_with("worker_")
                || err.starts_with("cancelled:")
                || err.starts_with("resource_budget_exceeded:")
            {
                *guard = None;
            }
        }
        result
    }

    pub fn shutdown_kernel_worker(&self) {
        if let Ok(mut guard) = self.kernel_worker.lock() {
            *guard = None;
        }
    }
}
