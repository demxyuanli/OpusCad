//! Extended feature verification checks for R3 feature tools.

use super::envelopes::{
    expect_build_label_contains, expect_last_feature, expect_tool_failure_count,
    expect_tool_message_contains, expect_tool_ok, expect_volume_between,
};
use super::helpers::{expect_features, expect_tool_failure, expect_verified};
use crate::scenarios::ScenarioRun;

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
