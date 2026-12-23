//! Scenario verification checks separated from benchmark definitions.

use crate::scenarios::ScenarioRun;

mod envelopes;
mod features;
mod helpers;
mod viewport;

pub(crate) use envelopes::*;
pub(crate) use features::*;
pub(crate) use helpers::*;
pub(crate) use viewport::*;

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
        .join("bench.opuscad");
    if !project.is_file() {
        return Err("project file projects/bench.opuscad was not saved".to_string());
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
        .join("upgraded.opuscad");
    let text = std::fs::read_to_string(&upgraded)
        .map_err(|err| format!("upgraded project was not saved: {err}"))?;
    if !text.contains("\"version\": 6") {
        return Err("upgraded project should be saved with version 6".to_string());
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
        .join("imported.opuscad");
    if !project.is_file() {
        return Err("project file projects/imported.opuscad was not saved".to_string());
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
