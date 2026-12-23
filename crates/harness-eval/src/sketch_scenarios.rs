//! Sketch-driven extrude, revolve, and parameter binding benchmark scenarios.

use serde_json::json;

use crate::executor::ApprovalPolicy;
use crate::provider::{RecoveryPlan, RecoveryStep, ScenarioProvider};
use crate::scenarios::{Scenario, ScenarioRun};
use crate::verification::{
    expect_build_label_contains, expect_features, expect_last_feature, expect_max_calls,
    expect_tool_failure_count, expect_tool_message_contains, expect_tool_ok,
    expect_tool_output_contains, expect_volume_between, expect_verified,
};

fn step(tool: &str, arguments: serde_json::Value) -> RecoveryStep {
    RecoveryStep::new(tool, arguments)
}

fn scripted(turns: Vec<Vec<RecoveryStep>>) -> ScenarioProvider {
    ScenarioProvider::Scripted(turns)
}

fn square_profile() -> serde_json::Value {
    json!([[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]])
}

fn annulus_profile() -> serde_json::Value {
    json!([[0.0, 1.0], [2.0, 1.0], [2.0, 3.0], [0.0, 3.0]])
}

fn verify_extrude_feature(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_last_feature(run, "extrude", "Extrude 4-pt profile h=2.00 on XY")?;
    expect_build_label_contains(run, "Extrude 4-pt profile h=2.00 on XY")?;
    expect_volume_between(run, 23.99, 24.01)?;
    expect_tool_ok(run, "geometry_extrude")?;
    expect_tool_failure_count(run, 0)?;
    Ok(())
}

fn verify_extrude_edit(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_last_feature(run, "extrude", "Extrude 4-pt profile h=3.00 on XY")?;
    expect_volume_between(run, 35.99, 36.01)?;
    expect_tool_message_contains(run, "feature_edit", "edited_feature: 1")?;
    Ok(())
}

fn verify_extrude_fuse(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 2)?;
    expect_last_feature(run, "extrude", "Extrude 4-pt profile h=2.00 on XY")?;
    expect_build_label_contains(run, "(extrude h=2.00)")?;
    expect_volume_between(run, 12.95, 13.05)?;
    expect_tool_ok(run, "geometry_extrude")?;
    expect_tool_failure_count(run, 0)?;
    Ok(())
}

fn verify_revolve_feature(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_last_feature(run, "revolve", "Revolve 4-pt profile 360.0 deg around X on XY")?;
    expect_build_label_contains(run, "Revolve 4-pt profile 360.0 deg around X on XY")?;
    expect_volume_between(run, 50.0, 50.6)?;
    expect_tool_ok(run, "geometry_revolve")?;
    expect_tool_failure_count(run, 0)?;
    Ok(())
}

fn verify_revolve_edit(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_last_feature(run, "revolve", "Revolve 4-pt profile 180.0 deg around X on XY")?;
    expect_volume_between(run, 24.9, 25.4)?;
    expect_tool_message_contains(run, "feature_edit", "edited_feature: 1")?;
    Ok(())
}

fn verify_extrude_recovery(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_last_feature(run, "extrude", "Extrude")?;
    expect_tool_failure_count(run, 1)?;
    expect_tool_ok(run, "geometry_extrude")?;
    expect_volume_between(run, 23.99, 24.01)?;
    Ok(())
}

fn verify_revolve_recovery(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_last_feature(run, "revolve", "Revolve")?;
    expect_tool_failure_count(run, 1)?;
    expect_tool_ok(run, "geometry_revolve")?;
    expect_volume_between(run, 50.0, 50.6)?;
    Ok(())
}

fn verify_sketch_project_roundtrip(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_max_calls(run, 7)?;
    expect_tool_failure_count(run, 0)?;
    let project = run
        .executor
        .sandbox_root()
        .join("projects")
        .join("sketch_bench.3dxproj");
    let text = std::fs::read_to_string(&project)
        .map_err(|err| format!("sketch project was not saved: {err}"))?;
    for needle in ["\"version\": 5", "\"op\": \"revolve\"", "\"angle_deg\": 360.0"] {
        if !text.contains(needle) {
            return Err(format!("project file is missing '{needle}'"));
        }
    }
    expect_last_feature(run, "revolve", "Revolve 4-pt profile 360.0 deg")?;
    expect_volume_between(run, 50.0, 50.6)?;
    Ok(())
}

fn verify_extrude_parameter_binding(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_max_calls(run, 4)?;
    expect_tool_failure_count(run, 0)?;
    expect_tool_message_contains(run, "feature_bind", "binding_value: 3.000")?;
    expect_tool_message_contains(run, "parameter_set", "value: 4.000")?;
    expect_last_feature(run, "extrude", "Extrude 4-pt profile h=4.00 on XY")?;
    expect_volume_between(run, 47.95, 48.05)?;
    let history = run.executor.history_snapshot();
    if history.bindings.len() != 1
        || history.bindings[0].parameter != "height"
        || history.bindings[0].expression != "h"
    {
        return Err("expected F-001.height binding to 'h'".to_string());
    }
    Ok(())
}

fn verify_revolve_parameter_binding(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_max_calls(run, 4)?;
    expect_tool_failure_count(run, 0)?;
    expect_tool_message_contains(run, "feature_bind", "binding_value: 180.000")?;
    expect_tool_message_contains(run, "parameter_set", "value: 90.000")?;
    expect_last_feature(run, "revolve", "Revolve 4-pt profile 90.0 deg around X on XY")?;
    expect_volume_between(run, 12.4, 12.75)?;
    let history = run.executor.history_snapshot();
    if history.bindings.len() != 1
        || history.bindings[0].parameter != "angle_deg"
        || history.bindings[0].expression != "a"
    {
        return Err("expected F-001.angle_deg binding to 'a'".to_string());
    }
    Ok(())
}

fn verify_extrude_with_hole(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_last_feature(
        run,
        "extrude",
        "Extrude 4-pt profile h=2.00 on XY with 1 hole(s)",
    )?;
    expect_build_label_contains(run, "Extrude 4-pt profile h=2.00 on XY with 1 hole(s)")?;
    expect_volume_between(run, 23.95, 24.05)?;
    expect_tool_ok(run, "geometry_extrude")?;
    expect_tool_failure_count(run, 0)?;
    Ok(())
}

fn verify_extrude_holes_edit(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_last_feature(
        run,
        "extrude",
        "Extrude 4-pt profile h=2.00 on XY with 2 hole(s)",
    )?;
    expect_volume_between(run, 27.95, 28.05)?;
    expect_tool_message_contains(run, "feature_edit", "edited_feature: 1")?;
    Ok(())
}

fn verify_extrude_holes_clear(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_last_feature(run, "extrude", "Extrude 4-pt profile h=2.00 on XY")?;
    expect_volume_between(run, 31.95, 32.05)?;
    expect_tool_message_contains(run, "feature_edit", "edited_feature: 1")?;
    Ok(())
}

fn verify_extrude_cut(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 2)?;
    expect_last_feature(run, "extrude", "Extrude 4-pt profile h=3.00 on XY (cut)")?;
    expect_build_label_contains(run, "(extrude cut h=3.00)")?;
    expect_volume_between(run, 19.95, 20.05)?;
    expect_tool_ok(run, "geometry_extrude")?;
    expect_tool_failure_count(run, 0)?;
    Ok(())
}

fn verify_extrude_common(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 2)?;
    expect_last_feature(run, "extrude", "Extrude 4-pt profile h=3.00 on XY (common)")?;
    expect_build_label_contains(run, "(extrude common h=3.00)")?;
    expect_volume_between(run, 3.95, 4.05)?;
    expect_tool_ok(run, "geometry_extrude")?;
    expect_tool_failure_count(run, 0)?;
    Ok(())
}

fn verify_revolve_with_hole(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_last_feature(
        run,
        "revolve",
        "Revolve 4-pt profile 360.0 deg around X on XY with 1 hole(s)",
    )?;
    expect_volume_between(run, 37.6, 37.8)?;
    expect_tool_ok(run, "geometry_revolve")?;
    expect_tool_failure_count(run, 0)?;
    Ok(())
}

fn verify_extrude_hole_recovery(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_last_feature(run, "extrude", "with 1 hole(s)")?;
    expect_tool_failure_count(run, 1)?;
    expect_tool_ok(run, "geometry_extrude")?;
    expect_tool_output_contains(run, "must lie strictly inside the outer profile")?;
    expect_volume_between(run, 21.9, 22.1)?;
    Ok(())
}

pub(crate) fn sketch_scenarios() -> Vec<Scenario> {
    let extrude = vec![step(
        "geometry_extrude",
        json!({
            "plane": "xy",
            "profile": square_profile(),
            "height": 2.0,
        }),
    )];
    let mut extrude_edit = extrude.clone();
    extrude_edit.push(step("feature_edit", json!({ "index": 1, "height": 3.0 })));

    let extrude_fuse = vec![
        step(
            "geometry_build_box",
            json!({ "width": 1.0, "depth": 1.0, "height": 1.0 }),
        ),
        step(
            "geometry_extrude",
            json!({
                "plane": "xy",
                "profile": [[2.0, 0.0], [4.0, 0.0], [4.0, 3.0], [2.0, 3.0]],
                "height": 2.0,
            }),
        ),
    ];

    let revolve = vec![step(
        "geometry_revolve",
        json!({
            "plane": "xy",
            "profile": annulus_profile(),
            "axis": "x",
            "angle_deg": 360.0,
        }),
    )];
    let mut revolve_edit = revolve.clone();
    revolve_edit.push(step("feature_edit", json!({ "index": 1, "angle_deg": 180.0 })));

    vec![
        Scenario {
            id: "feature_extrude",
            title: "Extrude a closed sketch profile into the first solid feature",
            prompts: vec!["Extrude the sketch profile"],
            provider: scripted(vec![extrude]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_extrude_feature,
        },
        Scenario {
            id: "feature_extrude_edit",
            title: "Edit extrude height and replay the feature history",
            prompts: vec!["Edit extrude height"],
            provider: scripted(vec![extrude_edit]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_extrude_edit,
        },
        Scenario {
            id: "feature_extrude_fuse",
            title: "Fuse an extruded sketch profile into the active box",
            prompts: vec!["Add an extruded boss"],
            provider: scripted(vec![extrude_fuse]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_extrude_fuse,
        },
        Scenario {
            id: "feature_revolve",
            title: "Revolve a closed sketch profile around the X axis",
            prompts: vec!["Revolve the sketch profile"],
            provider: scripted(vec![revolve]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_revolve_feature,
        },
        Scenario {
            id: "feature_revolve_edit",
            title: "Edit revolve angle and replay the feature history",
            prompts: vec!["Half the revolve angle"],
            provider: scripted(vec![revolve_edit]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_revolve_edit,
        },
        Scenario {
            id: "recovery_extrude_profile",
            title: "Recover from a degenerate sketch profile with a valid retry",
            prompts: vec!["Extrude the sketch"],
            provider: ScenarioProvider::Recovery(RecoveryPlan {
                first: step(
                    "geometry_extrude",
                    json!({ "plane": "xy", "profile": [[0.0, 0.0], [1.0, 0.0]], "height": 2.0 }),
                ),
                retry: step(
                    "geometry_extrude",
                    json!({
                        "plane": "xy",
                        "profile": square_profile(),
                        "height": 2.0,
                    }),
                ),
            }),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: true,
            verify: verify_extrude_recovery,
        },
        Scenario {
            id: "recovery_revolve_axis",
            title: "Recover from a revolution axis outside the sketch plane",
            prompts: vec!["Revolve the sketch"],
            provider: ScenarioProvider::Recovery(RecoveryPlan {
                first: step(
                    "geometry_revolve",
                    json!({
                        "plane": "xy",
                        "profile": annulus_profile(),
                        "axis": "z",
                        "angle_deg": 360.0,
                    }),
                ),
                retry: step(
                    "geometry_revolve",
                    json!({
                        "plane": "xy",
                        "profile": annulus_profile(),
                        "axis": "x",
                        "angle_deg": 360.0,
                    }),
                ),
            }),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: true,
            verify: verify_revolve_recovery,
        },
        Scenario {
            id: "project_sketch_roundtrip",
            title: "Save and reload a project containing a revolve feature",
            prompts: vec!["Persist the revolve", "Reload the revolve project"],
            provider: scripted(vec![
                vec![
                    step(
                        "geometry_revolve",
                        json!({
                            "plane": "xy",
                            "profile": annulus_profile(),
                            "axis": "x",
                            "angle_deg": 360.0,
                        }),
                    ),
                    step("project_save", json!({ "filename": "sketch_bench" })),
                ],
                vec![
                    step(
                        "geometry_build_box",
                        json!({ "width": 1.0, "depth": 1.0, "height": 1.0 }),
                    ),
                    step("project_load", json!({ "filename": "sketch_bench" })),
                ],
            ]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_sketch_project_roundtrip,
        },
        Scenario {
            id: "feature_extrude_parameter_binding",
            title: "Bind extrude height to a document parameter and replay",
            prompts: vec!["Bind extrude height to a parameter"],
            provider: scripted(vec![vec![
                step(
                    "geometry_extrude",
                    json!({
                        "plane": "xy",
                        "profile": square_profile(),
                        "height": 2.0,
                    }),
                ),
                step("parameter_set", json!({ "name": "h", "expression": "3" })),
                step(
                    "feature_bind",
                    json!({ "index": 1, "parameter": "height", "expression": "h" }),
                ),
                step("parameter_set", json!({ "name": "h", "expression": "4" })),
            ]]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_extrude_parameter_binding,
        },
        Scenario {
            id: "feature_revolve_parameter_binding",
            title: "Bind revolve angle_deg to a document parameter and replay",
            prompts: vec!["Bind revolve angle to a parameter"],
            provider: scripted(vec![vec![
                step(
                    "geometry_revolve",
                    json!({
                        "plane": "xy",
                        "profile": annulus_profile(),
                        "axis": "x",
                        "angle_deg": 360.0,
                    }),
                ),
                step("parameter_set", json!({ "name": "a", "expression": "180" })),
                step(
                    "feature_bind",
                    json!({ "index": 1, "parameter": "angle_deg", "expression": "a" }),
                ),
                step("parameter_set", json!({ "name": "a", "expression": "90" })),
            ]]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_revolve_parameter_binding,
        },
        Scenario {
            id: "feature_extrude_with_hole",
            title: "Extrude a sketch profile with an inner hole loop",
            prompts: vec!["Extrude a plate with an inner hole"],
            provider: scripted(vec![vec![step(
                "geometry_extrude",
                json!({
                    "plane": "xy",
                    "profile": [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]],
                    "holes": [[[1.0, 1.0], [3.0, 1.0], [3.0, 3.0], [1.0, 3.0]]],
                    "height": 2.0,
                }),
            )]]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_extrude_with_hole,
        },
        Scenario {
            id: "feature_extrude_holes_edit",
            title: "Replace inner hole loops through feature_edit and replay",
            prompts: vec!["Change the plate to two holes"],
            provider: scripted(vec![vec![
                step(
                    "geometry_extrude",
                    json!({
                        "plane": "xy",
                        "profile": [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]],
                        "holes": [[[1.0, 1.0], [3.0, 1.0], [3.0, 3.0], [1.0, 3.0]]],
                        "height": 2.0,
                    }),
                ),
                step(
                    "feature_edit",
                    json!({
                        "index": 1,
                        "holes": [
                            [[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]],
                            [[2.5, 1.0], [3.5, 1.0], [3.5, 2.0], [2.5, 2.0]],
                        ],
                    }),
                ),
            ]]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_extrude_holes_edit,
        },
        Scenario {
            id: "feature_extrude_holes_clear",
            title: "Clear all inner holes through feature_edit and replay",
            prompts: vec!["Remove the hole loops"],
            provider: scripted(vec![vec![
                step(
                    "geometry_extrude",
                    json!({
                        "plane": "xy",
                        "profile": [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]],
                        "holes": [[[1.0, 1.0], [3.0, 1.0], [3.0, 3.0], [1.0, 3.0]]],
                        "height": 2.0,
                    }),
                ),
                step("feature_edit", json!({ "index": 1, "holes": [] })),
            ]]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_extrude_holes_clear,
        },
        Scenario {
            id: "feature_extrude_cut",
            title: "Cut an extruded sketch pocket from the active box",
            prompts: vec!["Cut a rectangular pocket"],
            provider: scripted(vec![vec![
                step(
                    "geometry_build_box",
                    json!({ "width": 4.0, "depth": 3.0, "height": 2.0 }),
                ),
                step(
                    "geometry_extrude",
                    json!({
                        "plane": "xy",
                        "profile": [[1.0, 1.0], [3.0, 1.0], [3.0, 2.0], [1.0, 2.0]],
                        "operation": "cut",
                        "height": 3.0,
                    }),
                ),
            ]]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_extrude_cut,
        },
        Scenario {
            id: "feature_extrude_common",
            title: "Intersect an extruded sketch solid with the active box",
            prompts: vec!["Intersect an extruded block"],
            provider: scripted(vec![vec![
                step(
                    "geometry_build_box",
                    json!({ "width": 4.0, "depth": 3.0, "height": 2.0 }),
                ),
                step(
                    "geometry_extrude",
                    json!({
                        "plane": "xy",
                        "profile": [[1.0, 1.0], [3.0, 1.0], [3.0, 2.0], [1.0, 2.0]],
                        "operation": "common",
                        "height": 3.0,
                    }),
                ),
            ]]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_extrude_common,
        },
        Scenario {
            id: "feature_revolve_with_hole",
            title: "Revolve a sketch profile with an inner hole loop around X",
            prompts: vec!["Revolve a hollow ring profile"],
            provider: scripted(vec![vec![step(
                "geometry_revolve",
                json!({
                    "plane": "xy",
                    "profile": annulus_profile(),
                    "holes": [[[0.5, 1.5], [1.5, 1.5], [1.5, 2.5], [0.5, 2.5]]],
                    "axis": "x",
                    "angle_deg": 360.0,
                }),
            )]]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_revolve_with_hole,
        },
        Scenario {
            id: "recovery_extrude_hole_outside",
            title: "Reject a hole loop outside the outer profile and recover",
            prompts: vec!["Extrude a plate with an interior hole"],
            provider: ScenarioProvider::Recovery(RecoveryPlan {
                first: step(
                    "geometry_extrude",
                    json!({
                        "plane": "xy",
                        "profile": square_profile(),
                        "holes": [[[5.0, 5.0], [6.0, 5.0], [6.0, 6.0], [5.0, 6.0]]],
                        "height": 2.0,
                    }),
                ),
                retry: step(
                    "geometry_extrude",
                    json!({
                        "plane": "xy",
                        "profile": square_profile(),
                        "holes": [[[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]]],
                        "height": 2.0,
                    }),
                ),
            }),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: true,
            verify: verify_extrude_hole_recovery,
        },
    ]
}
