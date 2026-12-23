//! Unified tool result envelope shared by the agent loop, model context, and UI.

use harness_cad::DocumentHistory;
use serde_json::{json, Map, Value};

pub const ENVELOPE_VERSION: u32 = 1;

fn tool_docs(tool: &str) -> Vec<String> {
    let docs: &[&str] = match tool {
        "geometry_build_box"
        | "geometry_build_cylinder"
        | "geometry_build_sphere"
        | "geometry_build_cone"
        | "geometry_build_torus"
        | "geometry_build_plate_hole" => &["geometry.build_*", "feature.edit", "project.save"],
        "geometry_fillet" | "geometry_chamfer" | "geometry_shell" => {
            &["query.topology", "feature.edit", "document.history"]
        }
        "geometry_face_measure" | "geometry_face_shell" => {
            &["query.topology", "feature.edit", "document.history"]
        }
        "geometry_build_wedge"
        | "geometry_pattern"
        | "geometry_mirror"
        | "geometry_sweep"
        | "geometry_extrude"
        | "geometry_revolve"
        | "geometry_loft"
        | "geometry_path_sweep" => &["feature.edit", "document.history", "query.measure"],
        "geometry_boolean" | "geometry_transform" => {
            &["geometry.boolean", "feature.edit", "document.history"]
        }
        "query_measure" | "query_topology" | "query_section" => {
            &["query.measure", "query.topology", "query.section"]
        }
        "viewport_set_display_mode"
        | "viewport_reset_camera"
        | "viewport_set_standard_view"
        | "viewport_capture" => &["viewport.camera", "viewport.capture"],
        "feature_edit" => &["feature.edit", "document.history", "query.topology"],
        "parameter_set" | "parameter_list" | "parameter_delete" => {
            &["parameter.expr", "parameter.bind", "document.history"]
        }
        "feature_bind" | "feature_unbind" => {
            &["parameter.expr", "parameter.bind", "feature.edit"]
        }
        "project_save" | "project_load" => &["project.save", "project.load", "project.v3"],
        "file_export" | "file_import" => &["file.export", "file.import"],
        "document_history" | "document_undo" | "document_redo" => &["document.history"],
        other if other.starts_with("plugin_") => &["plugin.schema"],
        _ => &["document.history"],
    };
    docs.iter().map(|item| item.to_string()).collect()
}

fn error_hints(tool: &str, message: &str) -> Vec<String> {
    let lower = message.to_ascii_lowercase();
    let mut hints: Vec<String> = Vec::new();
    if lower.contains("not permitted") || lower.contains("requires plan confirmation") {
        hints.push("Switch mode or confirm the plan before calling this tool.".to_string());
    }
    if lower.contains("stale_revision") {
        hints.insert(0, "The active document changed while the model was reasoning or awaiting approval. Re-read the current state (history and state summary) before retrying; never silently overwrite the user's edit.".to_string());
    }
    if message.trim_start().to_ascii_lowercase().starts_with("cancelled:") {
        hints.insert(0, "The turn was cancelled before this tool ran. Do not retry automatically; wait for a follow-up user message or rewind to the last checkpoint.".to_string());
    }
    if lower.contains("denied") {
        hints.push("The user denied this tool call; explain the limitation instead of retrying.".to_string());
    }
    if lower.contains("radius") || lower.contains("distance") || lower.contains("thickness") {
        hints.push("Use feature_edit with a positive finite radius, distance, or thickness.".to_string());
    }
    if lower.contains("edge index") || lower.contains("edge indices") || lower.contains("needs at least one edge") {
        hints.push("Call query_topology first to list valid 0-based edge indices.".to_string());
    }
    if lower.contains("face index") || lower.contains("opening face") || lower.contains("opening_face") {
        hints.push("Call query_topology first to list valid 0-based face indices.".to_string());
    }
    if lower.contains("stale_selection") {
        hints.insert(0, "The viewport selection was made on an older document revision. Ask the user to click the face again on the current model before retrying; never reuse the stale selection_id.".to_string());
    }
    if lower.contains("missing_selection") {
        hints.insert(0, "No face is selected. Ask the user to click a face in the viewport, or pass an explicit 0-based face_id.".to_string());
    }
    if lower.contains("out of range") || lower.contains("not found") {
        hints.push("Call document_history to inspect feature ids, names, and indices.".to_string());
    }
    if lower.contains("no active model") {
        hints.push("Create a primitive first, then retry the modeling tool.".to_string());
    }
    if lower.contains("max_iterations") || lower.contains("budget") {
        hints.push("Simplify the task or continue in a follow-up turn.".to_string());
    }
    if lower.contains("brepcheck_analyzer") || lower.contains("unorientableshape") || lower.contains("notclosed") {
        hints.push("Chamfer or fillet fewer edges per call (for example only the long parallel edges) or reduce the distance/radius; successful operations keep earlier results.".to_string());
    }
    if lower.contains("produced no shape") {
        hints.push("Some edges cannot be filleted or chamfered on this shape; try a different edge subset or smaller radius/distance.".to_string());
    }
    if lower.contains("closed circular") {
        hints.push("Closed circular rim edges (kind=circle closed in query_topology) are not supported by the kernel fillet/chamfer. Do not retry them; use straight edges or finish with the geometry already built.".to_string());
    }
    if lower.contains("parameter cycle") {
        hints.push("Break the cycle: set one parameter to a literal or reference a different parameter, then re-apply dependent expressions.".to_string());
    }
    if lower.contains("unknown parameter") {
        hints.push("Call parameter_list first; parameter_set expressions may only reference already defined parameters.".to_string());
    }
    if lower.contains("profile") {
        hints.push("Provide a closed polygon profile of 3 to 256 [u, v] points with positive area on the chosen sketch plane.".to_string());
    }
    if lower.contains("must evaluate to an integer") {
        hints.push("Integer bindings (count, steps) must evaluate to whole numbers; wrap the expression with floor() or round().".to_string());
    }
    if lower.contains("axis binding must evaluate") {
        hints.push("Bind the revolve axis to an integer selector: 1 = x, 2 = y, 3 = z; the axis must still lie on the sketch plane.".to_string());
    }
    if lower.contains("constraint") {
        hints.push("Sketch constraints use 0-based edge/vertex indices on the normalized profile; parallel/perpendicular/angle need two distinct edges, tangent edges must share a vertex, and length/distance targets must be positive. Bind dimensional targets with constraint_<1-based index>_value.".to_string());
    }
    if lower.contains("loft") {
        hints.push("Loft needs at least two sections with strictly increasing offsets, matching profile point counts and winding, and matching hole loop counts.".to_string());
    }
    if lower.contains("path_sweep") || lower.contains("path sweep") || lower.contains("sketch path") {
        hints.push("Path sweep needs an open planar polyline path with at least two distinct points and a non-reversing tangent; profile coordinates are relative to each path station in the cross-section frame.".to_string());
    }
    if lower.contains("axis")
        && (lower.contains("revolve") || lower.contains("plane"))
        && !lower.contains("axis binding must evaluate")
    {
        hints.push("The revolve axis must lie on the sketch plane: xy allows x or y, yz allows y or z, zx allows z or x, and the profile must stay on one side of the axis.".to_string());
    }
    if lower.contains("angle_deg") {
        hints.push("Use angle_deg in (0, 360] for revolve features.".to_string());
    }
    if lower.contains("is bound to expression") {
        hints.push("The feature parameter is driven by a binding. Change the document parameter or call feature_unbind first.".to_string());
    }
    if hints.is_empty() {
        hints.push(format!(
            "Inspect the error, correct parameters for {tool}, and retry when sensible."
        ));
    }
    hints
}

fn parse_metrics(message: &str) -> Map<String, Value> {
    let mut metrics = Map::new();
    for line in message.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((key, value)) = trimmed.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        if key.is_empty() || value.is_empty() {
            continue;
        }
        if !key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ' ' || c == '-')
        {
            continue;
        }
        let normalized_key = key.replace(' ', "_");
        if matches!(
            normalized_key.as_str(),
            "verification" | "error" | "message" | "shape" | "status"
        ) {
            continue;
        }
        if let Ok(number) = value.parse::<f64>() {
            if number.is_finite() {
                metrics.insert(normalized_key, json!(number));
                continue;
            }
        }
        if let Ok(flag) = value.parse::<bool>() {
            metrics.insert(normalized_key, json!(flag));
            continue;
        }
        metrics.insert(normalized_key, json!(value));
    }
    metrics
}

fn parse_verification(message: &str) -> Option<Value> {
    for line in message.lines() {
        let trimmed = line.trim();
        if let Some(summary) = trimmed.strip_prefix("verification:") {
            let summary = summary.trim();
            let passed = summary.to_ascii_uppercase().starts_with("PASS");
            let checks: Vec<String> = summary
                .trim_start_matches("PASS")
                .trim_start_matches("FAIL")
                .trim()
                .trim_matches(|c| c == '(' || c == ')')
                .split(',')
                .map(|item| item.trim().to_string())
                .filter(|item| !item.is_empty())
                .collect();
            return Some(json!({
                "passed": passed,
                "summary": summary,
                "checks": checks,
            }));
        }
    }
    None
}

fn history_value(history: Option<&DocumentHistory>, checkpoint: &str) -> Value {
    match history {
        Some(history) => json!({
            "can_undo": history.can_undo,
            "can_redo": history.can_redo,
            "feature_count": history.features.len(),
            "checkpoint": checkpoint,
        }),
        None => json!({
            "can_undo": false,
            "can_redo": false,
            "feature_count": 0,
            "checkpoint": checkpoint,
        }),
    }
}

/// Build the canonical JSON envelope for any tool result.
pub fn build_envelope(
    tool: &str,
    ok: bool,
    message: &str,
    history: Option<&DocumentHistory>,
    checkpoint: &str,
    extra: Option<(&str, Value)>,
) -> String {
    let metrics = parse_metrics(message);
    let verification = parse_verification(message).unwrap_or(Value::Null);
    let hints = if ok {
        Vec::new()
    } else {
        error_hints(tool, message)
    };
    let mut object = json!({
        "version": ENVELOPE_VERSION,
        "tool": tool,
        "ok": ok,
        "message": message,
        "metrics": Value::Object(metrics),
        "verification": verification,
        "history": history_value(history, checkpoint),
        "hints": hints,
        "docs": tool_docs(tool),
        "checkpoint": checkpoint,
    });
    if !ok {
        object["error"] = json!(message);
        if message.trim_start().to_ascii_lowercase().starts_with("stale_revision") {
            object["error_code"] = json!("stale_revision");
        } else if message.trim_start().to_ascii_lowercase().starts_with("cancelled:") {
            object["error_code"] = json!("cancelled");
        }
    }
    if let Some((key, value)) = extra {
        if let Some(map) = object.as_object_mut() {
            map.insert(key.to_string(), value);
        }
    }
    serde_json::to_string(&object).unwrap_or_else(|_| {
        json!({
            "version": ENVELOPE_VERSION,
            "tool": tool,
            "ok": ok,
            "message": message,
        })
        .to_string()
    })
}

/// Build an envelope that also binds the tool result to the active document
/// revision and its evidence bundle. Legacy envelope fields remain unchanged.
pub fn build_envelope_with_evidence(
    tool: &str,
    ok: bool,
    message: &str,
    history: Option<&DocumentHistory>,
    checkpoint: &str,
    evidence: Option<&harness_cad::EvidenceBundle>,
) -> String {
    let evidence_value = evidence.map(|bundle| {
        json!({
            "id": bundle.id,
            "document_id": bundle.document_id,
            "revision_id": bundle.revision_id,
            "unit": bundle.unit,
            "source": bundle.source,
            "geometry_passed": bundle.geometry.passed,
            "intent_configured": bundle.intent_configured(),
            "intent_passed": bundle
                .intent
                .as_ref()
                .map(|report| report.passed)
                .unwrap_or(false),
            "created_at": bundle.created_at,
        })
    });
    let extra = evidence_value
        .as_ref()
        .map(|value| ("evidence", value.clone()));
    let base = build_envelope(tool, ok, message, history, checkpoint, extra);
    let Some(bundle) = evidence else {
        return base;
    };
    let Ok(mut object) = serde_json::from_str::<Value>(&base) else {
        return base;
    };
    if let Some(map) = object.as_object_mut() {
        map.insert("document_id".to_string(), json!(bundle.document_id));
        map.insert("revision_id".to_string(), json!(bundle.revision_id));
        map.insert("unit".to_string(), json!(bundle.unit));
        map.insert("evidence_id".to_string(), json!(bundle.id));
        map.insert(
            "deprecated_fields".to_string(),
            json!(["history.checkpoint"]),
        );
    }
    object.to_string()
}

/// Extract `ok` from a tool output that may be an envelope or legacy text.
pub fn output_ok(output: &str) -> bool {
    let trimmed = crate::untrusted::unwrap_tool_output(output);
    if trimmed.starts_with('{') {
        if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
            if let Some(ok) = value.get("ok").and_then(|item| item.as_bool()) {
                return ok;
            }
        }
    }
    !trimmed.starts_with("error:")
}

/// Extract the human-readable message from an envelope or legacy output.
pub fn output_message(output: &str) -> String {
    let trimmed = crate::untrusted::unwrap_tool_output(output);
    if trimmed.starts_with('{') {
        if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
            if let Some(message) = value.get("message").and_then(|item| item.as_str()) {
                return message.to_string();
            }
        }
    }
    trimmed.strip_prefix("error: ").unwrap_or(trimmed).to_string()
}

/// Extract a string metric (such as capture_path) from an envelope.
pub fn output_metric(output: &str, key: &str) -> Option<String> {
    let trimmed = crate::untrusted::unwrap_tool_output(output);
    if trimmed.starts_with('{') {
        let value: Value = serde_json::from_str(trimmed).ok()?;
        let metric = value.get("metrics")?.get(key)?;
        return match metric {
            Value::String(text) => Some(text.clone()),
            Value::Number(number) => Some(number.to_string()),
            Value::Bool(flag) => Some(flag.to_string()),
            _ => None,
        };
    }
    None
}
