//! Independent visual capture report with explicit real/simulated provenance.

use std::fs;
use std::path::Path;

use harness_agent::tools::{CAPTURE_RENDER_REAL, CAPTURE_RENDER_SIMULATED};
use harness_agent::ToolExecutor;
use harness_cad::{CadKind, CadSpec};
use serde::{Deserialize, Serialize};

use crate::executor::{FaultSpec, FaultTarget, HeadlessExecutor};

pub const VISUAL_REPORT_FORMAT: &str = "opuscad-visual-report";
pub const VISUAL_REPORT_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VisualItemReport {
    pub id: String,
    pub assertions: Vec<String>,
    pub render_mode: String,
    pub reason: String,
    pub width: u32,
    pub height: u32,
    pub bytes: usize,
    pub capture_path: String,
    pub simulated: bool,
    pub real: bool,
    pub pass: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct VisualMetrics {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub real: usize,
    pub simulated: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VisualReport {
    pub format: String,
    pub version: u32,
    pub metrics: VisualMetrics,
    pub items: Vec<VisualItemReport>,
}

impl VisualReport {
    pub fn write(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|err| format!("failed to create visual report directory: {err}"))?;
            }
        }
        let text = serde_json::to_string_pretty(self)
            .map_err(|err| format!("failed to encode visual report: {err}"))?;
        fs::write(path, text).map_err(|err| format!("failed to write visual report: {err}"))
    }
}

const PNG_SIGNATURE: &[u8] = &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

fn capture_item(
    id: &str,
    view: &str,
    width: u32,
    height: u32,
    inject_capture_fault: bool,
) -> VisualItemReport {
    let assertions = if inject_capture_fault {
        vec![
            "capture_fault_injected_once".to_string(),
            "retry_capture_succeeds".to_string(),
            "render_mode_label_present".to_string(),
            "capture_file_has_png_signature".to_string(),
        ]
    } else {
        vec![
            "capture_succeeds".to_string(),
            "render_mode_label_present".to_string(),
            "capture_file_has_png_signature".to_string(),
        ]
    };
    let mut item = VisualItemReport {
        id: id.to_string(),
        assertions,
        render_mode: "unknown".to_string(),
        reason: String::new(),
        width: 0,
        height: 0,
        bytes: 0,
        capture_path: String::new(),
        simulated: false,
        real: false,
        pass: false,
        error: None,
    };
    let result = run_capture(view, width, height, inject_capture_fault);
    match result {
        Ok((record, output)) => {
            let mut failures = Vec::new();
            let mode_line = format!("capture_mode: {}", record.render_mode);
            if !output.contains(&mode_line) {
                failures.push(format!("capture output missing '{mode_line}'"));
            }
            if !output.contains("capture_reason:") || record.render_reason.trim().is_empty() {
                failures.push("capture output missing non-empty capture_reason".to_string());
            }
            if record.capture_path.trim().is_empty() {
                failures.push("capture record has empty path".to_string());
            }
            if record.render_mode == CAPTURE_RENDER_SIMULATED {
                if record.width != 1 || record.height != 1 {
                    failures.push("simulated capture must report its real 1x1 dimensions".to_string());
                }
                if !output.contains(&format!("width: {}", record.width))
                    || !output.contains(&format!("height: {}", record.height))
                {
                    failures.push("simulated capture must not claim requested dimensions".to_string());
                }
            } else if record.render_mode == CAPTURE_RENDER_REAL {
                if record.width <= 1 || record.height <= 1 {
                    failures.push("real capture must produce a non-placeholder image".to_string());
                }
            } else {
                failures.push(format!("unknown render mode '{}'", record.render_mode));
            }
            if !record.capture_path.starts_with("captures/") {
                failures.push(format!(
                    "capture path '{}' is outside captures/",
                    record.capture_path
                ));
            }
            item.render_mode = record.render_mode.clone();
            item.reason = record.render_reason.clone();
            item.width = record.width;
            item.height = record.height;
            item.bytes = record.bytes;
            item.capture_path = record.capture_path.clone();
            item.simulated = record.render_mode == CAPTURE_RENDER_SIMULATED;
            item.real = record.render_mode == CAPTURE_RENDER_REAL;
            if failures.is_empty() {
                item.pass = true;
            } else {
                item.error = Some(failures.join("; "));
            }
        }
        Err(err) => {
            item.error = Some(err);
        }
    }
    item
}

fn run_capture(
    view: &str,
    width: u32,
    height: u32,
    inject_capture_fault: bool,
) -> Result<(crate::executor::CaptureRecord, String), String> {
    let mut executor = HeadlessExecutor::new()?;
    let spec = CadSpec::for_kind(CadKind::Box);
    executor.build_cad(&spec)?;
    executor.set_standard_view(view)?;
    if inject_capture_fault {
        executor.push_fault(FaultSpec::once(
            FaultTarget::Capture,
            "visual suite transient capture failure",
        ));
        let first = executor.capture_viewport(width, height);
        if first.is_ok() {
            return Err("injected capture fault did not fail".to_string());
        }
    }
    let output = executor.capture_viewport(width, height)?;
    let record = executor
        .capture_records()
        .last()
        .cloned()
        .ok_or_else(|| "capture did not record render provenance".to_string())?;
    let path = executor.sandbox_root().join(&record.capture_path);
    let bytes = fs::read(&path)
        .map_err(|err| format!("failed to read capture file '{}': {err}", record.capture_path))?;
    if !bytes.starts_with(PNG_SIGNATURE) {
        return Err(format!("capture file '{}' is not a PNG", record.capture_path));
    }
    if bytes.len() != record.bytes {
        return Err(format!(
            "capture byte count mismatch: record {} vs file {}",
            record.bytes,
            bytes.len()
        ));
    }
    Ok((record, output.output))
}

pub fn run_visual_suite() -> VisualReport {
    let items = vec![
        capture_item("visual_capture_iso", "iso", 320, 240, false),
        capture_item("visual_capture_front", "front", 160, 120, false),
        capture_item("visual_capture_recovery", "iso", 320, 240, true),
    ];
    let metrics = VisualMetrics {
        total: items.len(),
        passed: items.iter().filter(|item| item.pass).count(),
        failed: items.iter().filter(|item| !item.pass).count(),
        real: items.iter().filter(|item| item.real).count(),
        simulated: items.iter().filter(|item| item.simulated).count(),
    };
    VisualReport {
        format: VISUAL_REPORT_FORMAT.to_string(),
        version: VISUAL_REPORT_VERSION,
        metrics,
        items,
    }
}
