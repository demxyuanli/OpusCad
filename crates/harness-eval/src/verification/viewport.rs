//! Query, viewport and plugin verification checks.

use super::envelopes::{
    expect_capture_saved, expect_tool_failure_count, expect_tool_message_contains,
    expect_tool_ok, expect_tool_ok_count,
};
use super::helpers::{expect_tool_failure, expect_verified};
use crate::scenarios::ScenarioRun;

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

fn expect_import_feature(run: &ScenarioRun<'_>) -> Result<(), String> {
    let history = run.executor.history_snapshot();
    let Some(first) = history.features.first() else {
        return Err("imported history is empty".to_string());
    };
    if first.kind != "import" {
        return Err(format!(
            "expected an import feature in history, got '{}'",
            first.kind
        ));
    }
    let Some(build) = run.executor.last_build() else {
        return Err("no imported geometry was built".to_string());
    };
    if !build.label.starts_with("STEP ") {
        return Err(format!(
            "expected imported STEP label, got '{}'",
            build.label
        ));
    }
    if build.face_count == 0 || build.mesh.triangles == 0 {
        return Err("imported STEP model produced no faces or triangles".to_string());
    }
    Ok(())
}

pub(crate) fn verify_step_import_views(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_tool_failure_count(run, 0)?;
    expect_tool_ok(run, "file_import")?;
    expect_tool_message_contains(run, "file_import", "verification: PASS")?;
    expect_tool_ok_count(run, "viewport_set_standard_view", 2)?;
    expect_tool_message_contains(run, "viewport_set_standard_view", "iso")?;
    expect_tool_message_contains(run, "viewport_set_standard_view", "front")?;
    expect_capture_saved(run, "viewport_capture")?;
    expect_import_feature(run)
}

pub(crate) fn verify_display_modes(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_tool_failure_count(run, 0)?;
    expect_tool_ok_count(run, "viewport_set_display_mode", 3)?;
    for mode in ["shaded_with_edges", "wireframe", "hidden_line"] {
        expect_tool_message_contains(run, "viewport_set_display_mode", mode)?;
    }
    Ok(())
}

pub(crate) fn verify_step_import_recovery(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_tool_failure(run)?;
    expect_tool_ok(run, "file_import")?;
    expect_tool_message_contains(run, "file_import", "verification: PASS")?;
    expect_import_feature(run)
}
