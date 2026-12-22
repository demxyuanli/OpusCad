//! Scenario verification checks separated from benchmark definitions.

use crate::scenarios::ScenarioRun;

mod helpers;

pub(crate) use helpers::*;

pub(crate) fn verify_primitive_box(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 24.0, 0.05)?;
    expect_features(run, 1)?;
    expect_max_calls(run, 1)?;
    Ok(())
}

pub(crate) fn verify_boolean_cut(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 19.979, 0.05)?;
    expect_features(run, 2)?;
    expect_max_calls(run, 2)?;
    Ok(())
}

pub(crate) fn verify_fillet_feature(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 23.983, 0.01)?;
    expect_features(run, 2)?;
    expect_max_calls(run, 2)?;
    let history = run.executor.history_snapshot();
    let Some(last) = history.features.last() else {
        return Err("fillet feature missing from history".to_string());
    };
    if last.kind != "fillet" || !last.editable {
        return Err(format!(
            "expected an editable fillet feature, got kind '{}' editable {}",
            last.kind, last.editable
        ));
    }
    let Some(build) = run.executor.last_build() else {
        return Err("no geometry was built".to_string());
    };
    if !build.label.contains("fillet") {
        return Err(format!("expected fillet label, got '{}'", build.label));
    }
    Ok(())
}

pub(crate) fn verify_fillet_edit_replay(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 23.961, 0.01)?;
    expect_features(run, 2)?;
    expect_max_calls(run, 3)?;
    expect_tool_output_contains(run, "edited_feature: 2")?;
    let history = run.executor.history_snapshot();
    let Some(last) = history.features.last() else {
        return Err("fillet feature missing from history".to_string());
    };
    if last.kind != "fillet" || !last.label.contains("0.30") {
        return Err(format!(
            "expected replayed fillet r=0.30, got kind '{}' label '{}'",
            last.kind, last.label
        ));
    }
    Ok(())
}

pub(crate) fn verify_failed_fillet_edit_rollback(
    run: &ScenarioRun<'_>,
) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 23.983, 0.01)?;
    expect_features(run, 2)?;
    expect_max_calls(run, 3)?;
    expect_tool_failure(run)?;
    expect_tool_output_contains(run, "feature 2")?;
    expect_tool_output_contains(run, "fillet radius must be a positive")?;
    Ok(())
}

pub(crate) fn verify_feature_edit_replay(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 51.958, 0.1)?;
    expect_features(run, 2)?;
    expect_max_calls(run, 3)?;
    expect_tool_output_contains(run, "edited_feature: 1")?;
    Ok(())
}

pub(crate) fn verify_failed_edit_rollback(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 51.958, 0.1)?;
    expect_features(run, 2)?;
    expect_max_calls(run, 4)?;
    expect_tool_failure(run)?;
    expect_tool_output_contains(run, "feature 2")?;
    expect_tool_output_contains(run, "radius must be positive")?;
    Ok(())
}

pub(crate) fn verify_project_save_load(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 19.979, 0.05)?;
    expect_features(run, 2)?;
    expect_max_calls(run, 5)?;
    let project = run
        .executor
        .sandbox_root()
        .join("projects")
        .join("bench.3dxproj");
    if !project.is_file() {
        return Err("project file projects/bench.3dxproj was not saved".to_string());
    }
    if !run.executor.history_snapshot().can_undo {
        return Err("loaded project should remain undoable".to_string());
    }
    Ok(())
}

pub(crate) fn verify_legacy_project_v1_migration(
    run: &ScenarioRun<'_>,
) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 24.0, 0.05)?;
    expect_features(run, 1)?;
    expect_max_calls(run, 2)?;
    let upgraded = run
        .executor
        .sandbox_root()
        .join("projects")
        .join("upgraded.3dxproj");
    let text = std::fs::read_to_string(&upgraded)
        .map_err(|err| format!("upgraded project was not saved: {err}"))?;
    if !text.contains("\"version\": 3") {
        return Err("upgraded project should be saved with version 3".to_string());
    }
    Ok(())
}

pub(crate) fn verify_import_project_replay(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 24.0, 1.0)?;
    expect_features(run, 1)?;
    expect_max_calls(run, 6)?;
    let project = run
        .executor
        .sandbox_root()
        .join("projects")
        .join("imported.3dxproj");
    if !project.is_file() {
        return Err("project file projects/imported.3dxproj was not saved".to_string());
    }
    let history = run.executor.history_snapshot();
    let Some(first) = history.features.first() else {
        return Err("imported project has no feature history".to_string());
    };
    if first.kind != "import" {
        return Err(format!(
            "expected imported project to replay an import feature, got '{}'",
            first.kind
        ));
    }
    let Some(build) = run.executor.last_build() else {
        return Err("no geometry was built".to_string());
    };
    if !build.label.starts_with("STEP model") {
        return Err(format!(
            "expected replayed STEP model label, got '{}'",
            build.label
        ));
    }
    Ok(())
}

pub(crate) fn verify_export_step_roundtrip(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_max_calls(run, 3)?;
    let exported = run
        .executor
        .sandbox_root()
        .join("exports")
        .join("model.step");
    let size = std::fs::metadata(&exported)
        .map(|meta| meta.len())
        .unwrap_or(0);
    if size == 0 {
        return Err("exported exports/model.step is missing or empty".to_string());
    }
    let Some(build) = run.executor.last_build() else {
        return Err("no geometry was built".to_string());
    };
    if !build.label.starts_with("STEP model") {
        return Err(format!(
            "expected imported STEP label, got '{}'",
            build.label
        ));
    }
    expect_volume(run, 24.0, 1.0)?;
    Ok(())
}

pub(crate) fn verify_denied_export_blocked(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 24.0, 0.05)?;
    expect_features(run, 1)?;
    expect_max_calls(run, 2)?;
    expect_denied(run)?;
    expect_tool_failure(run)?;
    let exported = run
        .executor
        .sandbox_root()
        .join("exports")
        .join("model.step");
    if exported.exists() {
        return Err("denied export still wrote exports/model.step".to_string());
    }
    Ok(())
}

pub(crate) fn verify_geometry_transform(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 24.0, 0.05)?;
    expect_features(run, 3)?;
    expect_max_calls(run, 3)?;
    let history = run.executor.history_snapshot();
    let Some(last) = history.features.last() else {
        return Err("transform feature missing from history".to_string());
    };
    if last.kind != "transform" {
        return Err(format!(
            "expected transform feature, got kind '{}'",
            last.kind
        ));
    }
    let Some(build) = run.executor.last_build() else {
        return Err("no geometry was built".to_string());
    };
    if !build.label.contains("(transformed)") {
        return Err(format!(
            "expected transformed label, got '{}'",
            build.label
        ));
    }
    Ok(())
}

pub(crate) fn verify_undo_redo_cycle(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 19.979, 0.05)?;
    expect_features(run, 2)?;
    expect_max_calls(run, 4)?;
    expect_tool_output_contains(run, "shape: Box 4.00 x 3.00 x 2.00")?;
    let history = run.executor.history_snapshot();
    if !history.can_undo || history.can_redo {
        return Err(format!(
            "unexpected history flags after redo: can_undo {} can_redo {}",
            history.can_undo, history.can_redo
        ));
    }
    Ok(())
}

pub(crate) fn verify_recovery_invalid_radius(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 9.425, 0.05)?;
    expect_features(run, 1)?;
    expect_max_calls(run, 2)?;
    expect_tool_failure(run)?;
    expect_tool_output_contains(run, "radius must be positive")?;
    Ok(())
}

pub(crate) fn verify_recovery_injected_build_fault(
    run: &ScenarioRun<'_>,
) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 8.0, 0.05)?;
    expect_features(run, 1)?;
    expect_max_calls(run, 2)?;
    expect_tool_failure(run)?;
    let injected = run.executor.faults_injected();
    if injected != 1 {
        return Err(format!("expected 1 injected fault, observed {injected}"));
    }
    expect_tool_output_contains(run, "injected fault")?;
    Ok(())
}

pub(crate) fn verify_recovery_fillet_fault(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 23.961, 0.01)?;
    expect_features(run, 2)?;
    expect_max_calls(run, 2)?;
    expect_tool_failure(run)?;
    let injected = run.executor.faults_injected();
    if injected != 1 {
        return Err(format!("expected 1 injected fault, observed {injected}"));
    }
    expect_tool_output_contains(run, "injected fault")?;
    Ok(())
}

pub(crate) fn verify_recovery_boolean_empty_cut(
    run: &ScenarioRun<'_>,
) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 19.979, 0.05)?;
    expect_features(run, 2)?;
    expect_max_calls(run, 2)?;
    expect_tool_failure(run)?;
    expect_tool_output_contains(run, "may not intersect")?;
    Ok(())
}

fn tool_envelopes(run: &ScenarioRun<'_>, tool: &str) -> Vec<serde_json::Value> {
    run.snapshot
        .timeline
        .iter()
        .filter(|entry| entry.kind == "tool")
        .filter_map(|entry| serde_json::from_str::<serde_json::Value>(&entry.output).ok())
        .filter(|value| value.get("tool").and_then(|item| item.as_str()) == Some(tool))
        .collect()
}

pub(crate) fn expect_tool_ok(run: &ScenarioRun<'_>, tool: &str) -> Result<(), String> {
    let entries = tool_envelopes(run, tool);
    if entries
        .iter()
        .any(|value| value.get("ok").and_then(|item| item.as_bool()) == Some(true))
    {
        return Ok(());
    }
    Err(format!("expected a successful '{tool}' tool envelope"))
}

pub(crate) fn expect_tool_ok_count(
    run: &ScenarioRun<'_>,
    tool: &str,
    minimum: usize,
) -> Result<(), String> {
    let count = tool_envelopes(run, tool)
        .iter()
        .filter(|value| value.get("ok").and_then(|item| item.as_bool()) == Some(true))
        .count();
    if count < minimum {
        return Err(format!(
            "expected at least {minimum} successful '{tool}' envelope(s), got {count}"
        ));
    }
    Ok(())
}

pub(crate) fn expect_tool_message_contains(
    run: &ScenarioRun<'_>,
    tool: &str,
    needle: &str,
) -> Result<(), String> {
    let found = tool_envelopes(run, tool).iter().any(|value| {
        value.get("ok").and_then(|item| item.as_bool()) == Some(true)
            && value
                .get("message")
                .and_then(|item| item.as_str())
                .map(|message| message.contains(needle))
                .unwrap_or(false)
    });
    if !found {
        return Err(format!("no successful '{tool}' envelope contained '{needle}'"));
    }
    Ok(())
}

pub(crate) fn expect_last_feature(
    run: &ScenarioRun<'_>,
    kind: &str,
    label_contains: &str,
) -> Result<(), String> {
    let history = run.executor.history_snapshot();
    let Some(last) = history.features.last() else {
        return Err("feature history is empty".to_string());
    };
    if last.kind != kind {
        return Err(format!(
            "expected last feature kind '{kind}', got '{}'",
            last.kind
        ));
    }
    if !last.editable {
        return Err(format!("expected editable {kind} feature"));
    }
    if !label_contains.is_empty() && !last.label.contains(label_contains) {
        return Err(format!(
            "expected {kind} label to contain '{label_contains}', got '{}'",
            last.label
        ));
    }
    Ok(())
}

pub(crate) fn expect_build_label_contains(
    run: &ScenarioRun<'_>,
    needle: &str,
) -> Result<(), String> {
    let Some(build) = run.executor.last_build() else {
        return Err("no geometry was built".to_string());
    };
    if !build.label.contains(needle) {
        return Err(format!(
            "expected build label to contain '{needle}', got '{}'",
            build.label
        ));
    }
    Ok(())
}

pub(crate) fn expect_volume_between(
    run: &ScenarioRun<'_>,
    min: f64,
    max: f64,
) -> Result<(), String> {
    let Some(build) = run.executor.last_build() else {
        return Err("no geometry was built".to_string());
    };
    if build.volume < min || build.volume > max {
        return Err(format!(
            "volume {:.3} is outside range [{:.3}, {:.3}]",
            build.volume, min, max
        ));
    }
    Ok(())
}

pub(crate) fn expect_capture_saved(
    run: &ScenarioRun<'_>,
    tool: &str,
) -> Result<(), String> {
    let entries = tool_envelopes(run, tool);
    let Some(last) = entries
        .iter()
        .rev()
        .find(|value| value.get("ok").and_then(|item| item.as_bool()) == Some(true))
    else {
        return Err("no successful capture envelope was recorded".to_string());
    };
    let path = last
        .get("metrics")
        .and_then(|metrics| metrics.get("capture_path"))
        .and_then(|value| value.as_str())
        .ok_or_else(|| "capture envelope is missing capture_path metric".to_string())?;
    if !path.starts_with("captures/") {
        return Err(format!("capture path '{path}' is outside captures/"));
    }
    if !run.executor.sandbox_root().join(path).is_file() {
        return Err(format!("capture file '{path}' was not written"));
    }
    let has_image = run
        .history
        .iter()
        .any(|message| matches!(message, harness_ai::ChatMessage::UserImage { image_data_url, .. } if image_data_url.starts_with("data:image/png;base64,")));
    if !has_image {
        return Err("capture image was not injected into chat history".to_string());
    }
    if run
        .snapshot
        .last_capture
        .as_deref()
        .map(|text| text.trim().is_empty())
        .unwrap_or(true)
    {
        return Err("snapshot last_capture is empty".to_string());
    }
    Ok(())
}

pub(crate) fn verify_chamfer_feature(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 2)?;
    expect_last_feature(run, "chamfer", "Chamfer d=0.20")?;
    expect_build_label_contains(run, "chamfer")?;
    expect_volume_between(run, 23.0, 23.99)?;
    expect_tool_ok(run, "geometry_chamfer")?;
    expect_tool_failure_count(run, 0)?;
    Ok(())
}

pub(crate) fn expect_tool_failure_count(
    run: &ScenarioRun<'_>,
    expected: usize,
) -> Result<(), String> {
    if run.tool_failures != expected {
        return Err(format!(
            "expected {expected} tool failure(s), got {}",
            run.tool_failures
        ));
    }
    Ok(())
}

pub(crate) fn verify_chamfer_edit_replay(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 2)?;
    expect_last_feature(run, "chamfer", "Chamfer d=0.40")?;
    expect_tool_message_contains(run, "feature_edit", "edited_feature: 2")?;
    expect_volume_between(run, 23.0, 23.97)?;
    Ok(())
}

pub(crate) fn verify_chamfer_recovery(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 2)?;
    expect_tool_failure(run)?;
    expect_tool_ok(run, "geometry_chamfer")?;
    expect_build_label_contains(run, "chamfer")?;
    Ok(())
}

pub(crate) fn verify_shell_feature(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 2)?;
    expect_last_feature(run, "shell", "Shell t=0.20")?;
    expect_build_label_contains(run, "shell")?;
    expect_volume_between(run, 4.0, 23.5)?;
    expect_tool_ok(run, "geometry_shell")?;
    expect_tool_failure_count(run, 0)?;
    Ok(())
}

pub(crate) fn verify_shell_edit_replay(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 2)?;
    expect_last_feature(run, "shell", "Shell t=0.30")?;
    expect_tool_message_contains(run, "feature_edit", "edited_feature: 2")?;
    Ok(())
}

pub(crate) fn verify_shell_recovery(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 2)?;
    expect_tool_failure(run)?;
    expect_tool_ok(run, "geometry_shell")?;
    expect_build_label_contains(run, "shell")?;
    Ok(())
}

pub(crate) fn verify_wedge_feature(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_last_feature(run, "wedge", "Wedge")?;
    expect_build_label_contains(run, "Wedge")?;
    expect_volume_between(run, 1.0, 24.0)?;
    expect_tool_ok(run, "geometry_build_wedge")?;
    expect_tool_failure_count(run, 0)?;
    Ok(())
}

pub(crate) fn verify_wedge_edit_replay(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_last_feature(run, "wedge", "Wedge")?;
    expect_tool_message_contains(run, "feature_edit", "edited_feature: 1")?;
    Ok(())
}

pub(crate) fn verify_wedge_recovery(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_tool_failure(run)?;
    expect_tool_ok(run, "geometry_build_wedge")?;
    expect_build_label_contains(run, "Wedge")?;
    Ok(())
}

pub(crate) fn verify_pattern_feature(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 2)?;
    expect_last_feature(run, "pattern", "Pattern count=2")?;
    expect_build_label_contains(run, "pattern x2")?;
    expect_volume_between(run, 35.0, 49.0)?;
    expect_tool_ok(run, "geometry_pattern")?;
    expect_tool_failure_count(run, 0)?;
    Ok(())
}

pub(crate) fn verify_pattern_edit_replay(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 2)?;
    expect_last_feature(run, "pattern", "Pattern count=3")?;
    expect_tool_message_contains(run, "feature_edit", "edited_feature: 2")?;
    expect_volume_between(run, 60.0, 73.0)?;
    Ok(())
}

pub(crate) fn verify_pattern_recovery(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 2)?;
    expect_tool_failure(run)?;
    expect_tool_ok(run, "geometry_pattern")?;
    expect_build_label_contains(run, "pattern x2")?;
    Ok(())
}

pub(crate) fn verify_mirror_feature(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 2)?;
    expect_last_feature(run, "mirror", "Mirror across")?;
    expect_build_label_contains(run, "mirror")?;
    expect_volume_between(run, 23.0, 49.0)?;
    expect_tool_ok(run, "geometry_mirror")?;
    expect_tool_failure_count(run, 0)?;
    Ok(())
}

pub(crate) fn verify_mirror_edit_replay(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 2)?;
    expect_last_feature(run, "mirror", "keep original")?;
    expect_tool_message_contains(run, "feature_edit", "edited_feature: 2")?;
    expect_volume_between(run, 23.0, 49.0)?;
    Ok(())
}

pub(crate) fn verify_mirror_recovery(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 2)?;
    expect_tool_failure(run)?;
    expect_tool_ok(run, "geometry_mirror")?;
    expect_build_label_contains(run, "mirror")?;
    Ok(())
}

pub(crate) fn verify_sweep_feature(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 2)?;
    expect_last_feature(run, "sweep", "Sweep steps=2")?;
    expect_build_label_contains(run, "sweep x2")?;
    expect_volume_between(run, 40.0, 49.0)?;
    expect_tool_ok(run, "geometry_sweep")?;
    expect_tool_failure_count(run, 0)?;
    Ok(())
}

pub(crate) fn verify_sweep_edit_replay(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 2)?;
    expect_last_feature(run, "sweep", "Sweep steps=3")?;
    expect_tool_message_contains(run, "feature_edit", "edited_feature: 2")?;
    expect_volume_between(run, 60.0, 73.0)?;
    Ok(())
}

pub(crate) fn verify_sweep_recovery(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 2)?;
    expect_tool_failure(run)?;
    expect_tool_ok(run, "geometry_sweep")?;
    expect_build_label_contains(run, "sweep x2")?;
    Ok(())
}

pub(crate) fn verify_query_inspection(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_tool_failure_count(run, 0)?;
    expect_tool_ok(run, "query_measure")?;
    expect_tool_message_contains(run, "query_measure", "measure: ok")?;
    expect_tool_message_contains(run, "query_measure", "volume:")?;
    expect_tool_ok(run, "query_topology")?;
    expect_tool_message_contains(run, "query_topology", "query: ok")?;
    expect_tool_message_contains(run, "query_topology", "faces_total:")?;
    expect_tool_ok(run, "query_section")?;
    expect_tool_message_contains(run, "query_section", "section_edges:")?;
    Ok(())
}

pub(crate) fn verify_query_recovery(run: &ScenarioRun<'_>, tool: &str, needle: &str) -> Result<(), String> {
    expect_verified(run)?;
    expect_tool_failure(run)?;
    expect_tool_ok(run, tool)?;
    expect_tool_message_contains(run, tool, needle)?;
    Ok(())
}

pub(crate) fn verify_standard_views(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_tool_failure_count(run, 0)?;
    expect_tool_ok_count(run, "viewport_set_standard_view", 2)?;
    expect_tool_message_contains(run, "viewport_set_standard_view", "Standard view set to iso")?;
    expect_tool_message_contains(run, "viewport_set_standard_view", "Standard view set to front")?;
    Ok(())
}

pub(crate) fn verify_capture_from_view(run: &ScenarioRun<'_>, view: &str) -> Result<(), String> {
    expect_verified(run)?;
    expect_tool_failure_count(run, 0)?;
    expect_tool_ok(run, "viewport_set_standard_view")?;
    expect_tool_message_contains(run, "viewport_set_standard_view", view)?;
    expect_capture_saved(run, "viewport_capture")?;
    Ok(())
}

pub(crate) fn verify_standard_view_recovery(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_tool_failure(run)?;
    expect_tool_ok(run, "viewport_set_standard_view")?;
    expect_tool_message_contains(run, "viewport_set_standard_view", "iso")?;
    Ok(())
}

pub(crate) fn verify_capture_recovery(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_tool_failure(run)?;
    expect_capture_saved(run, "viewport_capture")?;
    Ok(())
}

pub(crate) fn verify_plugin_tools(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_tool_failure_count(run, 0)?;
    expect_tool_ok(run, "plugin_echo")?;
    expect_tool_message_contains(run, "plugin_echo", "echo: hello")?;
    expect_tool_ok(run, "plugin_sum")?;
    expect_tool_message_contains(run, "plugin_sum", "sum: 6.000")?;
    Ok(())
}

pub(crate) fn verify_plugin_recovery(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_tool_failure(run)?;
    expect_tool_ok(run, "plugin_sum")?;
    expect_tool_message_contains(run, "plugin_sum", "sum: 9.000")?;
    Ok(())
}

pub(crate) fn verify_named_feature_by_id(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 2)?;
    expect_tool_message_contains(run, "feature_edit", "edited_feature: 2")?;
    let history = run.executor.history_snapshot();
    let Some(last) = history.features.last() else {
        return Err("feature history is empty".to_string());
    };
    if last.id != "F-002" {
        return Err(format!("expected feature id F-002, got '{}'", last.id));
    }
    if last.name.as_deref() != Some("Outer chamfer") {
        return Err(format!(
            "expected renamed feature 'Outer chamfer', got {:?}",
            last.name
        ));
    }
    Ok(())
}

pub(crate) fn verify_query_measure_recovery(run: &ScenarioRun<'_>) -> Result<(), String> {
    verify_query_recovery(run, "query_measure", "measure: ok")
}

pub(crate) fn verify_query_topology_recovery(run: &ScenarioRun<'_>) -> Result<(), String> {
    verify_query_recovery(run, "query_topology", "query: ok")
}

pub(crate) fn verify_query_section_recovery(run: &ScenarioRun<'_>) -> Result<(), String> {
    verify_query_recovery(run, "query_section", "section_edges:")
}

pub(crate) fn verify_capture_iso(run: &ScenarioRun<'_>) -> Result<(), String> {
    verify_capture_from_view(run, "iso")
}

pub(crate) fn verify_capture_front(run: &ScenarioRun<'_>) -> Result<(), String> {
    verify_capture_from_view(run, "front")
}
