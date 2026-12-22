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
