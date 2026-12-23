//! Complete parameter and impact preview for Plan-mode tool calls.

use serde_json::Value;

use crate::mode::is_read_only_tool;
use crate::tools::display_tool_name;

#[derive(Clone, Debug, Default)]
pub struct PlanStepPreview {
    pub tool: String,
    pub args: String,
    pub target: String,
    pub impact: String,
    pub risk: String,
}

fn string_field<'a>(args: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for key in keys {
        if let Some(value) = args.get(*key).and_then(Value::as_str) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
    }
    None
}

fn describe_target(canonical: &str, args: &Value) -> String {
    if let Some(name) = string_field(args, &["filename", "path"]) {
        return format!("file: {name}");
    }
    if let Some(name) = string_field(args, &["feature", "target", "name"]) {
        return format!("feature: {name}");
    }
    if let Some(scene) = string_field(args, &["scene"]) {
        return format!("scene: {scene}");
    }
    if let Some(mode) = string_field(args, &["mode"]) {
        return format!("viewport: {mode}");
    }
    if let Some(kind) = string_field(args, &["operand_kind"]) {
        let operation = string_field(args, &["operation"]).unwrap_or("boolean");
        return format!("active document ({operation} with {kind})");
    }
    if canonical == "query_topology" || canonical == "query_section" || canonical == "query_measure" {
        return "active document geometry".to_string();
    }
    if canonical == "geometry_face_measure" || canonical == "geometry_face_shell" {
        if let Some(selection) = string_field(args, &["selection_id"]) {
            return format!("selected face ({selection})");
        }
        if let Some(face_id) = args.get("face_id").and_then(Value::as_u64) {
            return format!("face #{face_id}");
        }
        return "active viewport selection".to_string();
    }
    if canonical.starts_with("parameter_")
        || canonical.starts_with("feature_bind")
        || canonical.starts_with("feature_unbind")
    {
        return "active document parameters".to_string();
    }
    if canonical == "geometry_transform" {
        return "active document placement".to_string();
    }
    if canonical.starts_with("viewport_") {
        return "viewport".to_string();
    }
    "active document".to_string()
}

fn describe_impact(canonical: &str) -> &'static str {
    match canonical {
        "file_export" | "project_save" => "writes a file inside the sandbox",
        "file_import" | "project_load" => {
            "reads a sandbox file and replaces the active document"
        }
        "viewport_set_display_mode"
        | "viewport_reset_camera"
        | "viewport_set_standard_view"
        | "viewport_load_example"
        | "viewport_capture" => "viewport only; active document revision unchanged",
        "document_history" | "parameter_list" | "query_measure" | "query_topology"
        | "query_section" | "document_undo" | "document_redo" | "geometry_face_measure" => {
            "read-only or history check; no new document features"
        }
        other if is_read_only_tool(other) => "read-only; active document revision unchanged",
        other if other.starts_with("plugin_") => {
            "plugin tool; capability and policy are checked before execution"
        }
        _ => "mutates the active document and advances the document revision",
    }
}

pub fn describe_plan_step(
    canonical: &str,
    parsed: &Result<Value, String>,
    raw_arguments: &str,
    risk: &str,
) -> PlanStepPreview {
    let tool = display_tool_name(canonical);
    let (args, target, impact) = match parsed {
        Ok(value) => {
            let pretty = serde_json::to_string_pretty(value)
                .unwrap_or_else(|_| raw_arguments.trim().to_string());
            let target = describe_target(canonical, value);
            (pretty, target, describe_impact(canonical))
        }
        Err(_) => (
            raw_arguments.trim().to_string(),
            "active document".to_string(),
            "invalid arguments; rejected before execution",
        ),
    };
    PlanStepPreview {
        tool,
        args: if args.trim().is_empty() {
            "{}".to_string()
        } else {
            args
        },
        target,
        impact: impact.to_string(),
        risk: risk.to_string(),
    }
}
