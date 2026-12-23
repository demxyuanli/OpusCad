//! Sketch constraint, loft, and path-sweep benchmark scenarios.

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

fn rough_rect_profile() -> serde_json::Value {
    json!([[0.0, 0.0], [4.2, 0.3], [3.8, 2.8], [0.1, 3.1]])
}

fn rect_constraints(length: f64, height: f64) -> serde_json::Value {
    json!([
        { "kind": "perpendicular", "edge_a": 0, "edge_b": 1 },
        { "kind": "parallel", "edge_a": 0, "edge_b": 2 },
        { "kind": "perpendicular", "edge_a": 0, "edge_b": 3 },
        { "kind": "length", "edge": 0, "value": length },
        { "kind": "distance", "vertex_a": 1, "vertex_b": 2, "value": height },
    ])
}

fn tangent_profile() -> serde_json::Value {
    json!([
        [0.0, 0.0],
        [4.2, 0.2],
        [3.8, 4.1],
        [2.0, 4.4],
        [0.1, 3.9]
    ])
}

fn tangent_constraints() -> serde_json::Value {
    json!([
        { "kind": "perpendicular", "edge_a": 0, "edge_b": 1 },
        { "kind": "parallel", "edge_a": 0, "edge_b": 2 },
        { "kind": "tangent", "edge_a": 2, "edge_b": 3 },
        { "kind": "perpendicular", "edge_a": 0, "edge_b": 4 },
        { "kind": "length", "edge": 0, "value": 4.0 },
        { "kind": "distance", "vertex_a": 1, "vertex_b": 2, "value": 4.0 }
    ])
}

fn loft_sections_2x2_to_4x4() -> serde_json::Value {
    json!([
        {
            "offset": 0.0,
            "profile": [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]]
        },
        {
            "offset": 2.0,
            "profile": [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]]
        }
    ])
}

fn loft_hole_sections() -> serde_json::Value {
    let hole = json!([[1.0, 1.0], [3.0, 1.0], [3.0, 3.0], [1.0, 3.0]]);
    json!([
        {
            "offset": 0.0,
            "profile": [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]],
            "holes": [hole]
        },
        {
            "offset": 2.0,
            "profile": [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]],
            "holes": [json!([[1.0, 1.0], [3.0, 1.0], [3.0, 3.0], [1.0, 3.0]])]
        }
    ])
}

fn square_unit_profile() -> serde_json::Value {
    json!([[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]])
}

fn verify_feature_extrude_constraints(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume_between(run, 23.95, 24.05)?;
    expect_features(run, 1)?;
    expect_last_feature(run, "extrude", "with 5 constraint(s)")?;
    expect_build_label_contains(run, "with 5 constraint(s)")?;
    expect_tool_ok(run, "geometry_extrude")?;
    expect_tool_failure_count(run, 0)?;
    expect_max_calls(run, 1)?;
    let history = run.executor.history_snapshot();
    let Some(detail) = history
        .features
        .first()
        .and_then(|feature| feature.detail.as_ref())
    else {
        return Err("constrained extrude feature detail is missing".to_string());
    };
    match detail {
        harness_cad::Feature::Extrude { constraints, .. } => {
            if constraints.len() != 5 {
                return Err(format!(
                    "expected 5 stored constraints, got {}",
                    constraints.len()
                ));
            }
        }
        _ => return Err("expected extrude feature detail".to_string()),
    }
    Ok(())
}

fn verify_feature_constraint_edit(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume_between(run, 29.9, 30.1)?;
    expect_features(run, 1)?;
    expect_last_feature(run, "extrude", "with 5 constraint(s)")?;
    expect_tool_message_contains(run, "feature_edit", "edited_feature: 1")?;
    expect_tool_failure_count(run, 0)?;
    expect_max_calls(run, 2)?;
    Ok(())
}

fn verify_feature_constraint_tangent(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume_between(run, 31.9, 32.1)?;
    expect_features(run, 1)?;
    expect_last_feature(run, "extrude", "with 6 constraint(s)")?;
    expect_tool_ok(run, "geometry_extrude")?;
    expect_tool_failure_count(run, 0)?;
    expect_max_calls(run, 1)?;
    Ok(())
}

fn verify_feature_constraint_binding(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume_between(run, 35.95, 36.05)?;
    expect_features(run, 1)?;
    expect_max_calls(run, 7)?;
    expect_tool_failure_count(run, 1)?;
    expect_tool_message_contains(run, "feature_bind", "binding_value: 5.000")?;
    expect_tool_message_contains(run, "parameter_set", "value: 6.000")?;
    expect_tool_message_contains(run, "feature_unbind", "value: 6.000")?;
    expect_tool_output_contains(run, "bound to expression 'w'")?;
    let history = run.executor.history_snapshot();
    if !history.bindings.is_empty() {
        return Err(format!(
            "expected bindings cleared after unbind, got {}",
            history.bindings.len()
        ));
    }
    let Some(detail) = history
        .features
        .first()
        .and_then(|feature| feature.detail.as_ref())
    else {
        return Err("frozen constrained feature detail is missing".to_string());
    };
    match detail {
        harness_cad::Feature::Extrude { constraints, .. } => {
            let Some(harness_cad::SketchConstraint::Length { value, .. }) =
                constraints.get(3)
            else {
                return Err("expected length constraint at index 4".to_string());
            };
            if (value - 6.0).abs() > 1e-6 {
                return Err(format!(
                    "expected frozen length constraint 6.0, got {value:.3}"
                ));
            }
        }
        _ => return Err("expected extrude feature detail".to_string()),
    }
    Ok(())
}

fn verify_recovery_constraint_tangent(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume_between(run, 23.95, 24.05)?;
    expect_features(run, 1)?;
    expect_tool_failure_count(run, 1)?;
    expect_tool_ok(run, "geometry_extrude")?;
    expect_tool_output_contains(run, "share a vertex")?;
    expect_max_calls(run, 2)?;
    Ok(())
}

fn verify_feature_loft(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume_between(run, 18.55, 18.75)?;
    expect_features(run, 1)?;
    expect_last_feature(run, "loft", "Loft 2-section profile on XY")?;
    expect_build_label_contains(run, "Loft 2-section profile on XY")?;
    expect_tool_ok(run, "geometry_loft")?;
    expect_tool_failure_count(run, 0)?;
    expect_max_calls(run, 1)?;
    Ok(())
}

fn verify_feature_loft_edit(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume_between(run, 37.2, 37.45)?;
    expect_features(run, 1)?;
    expect_last_feature(run, "loft", "Loft 2-section profile on XY")?;
    expect_tool_message_contains(run, "feature_edit", "edited_feature: 1")?;
    expect_tool_failure_count(run, 0)?;
    expect_max_calls(run, 2)?;
    Ok(())
}

fn verify_feature_loft_with_hole(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume_between(run, 23.9, 24.1)?;
    expect_features(run, 1)?;
    expect_last_feature(run, "loft", "with 2 hole(s)")?;
    expect_tool_ok(run, "geometry_loft")?;
    expect_tool_failure_count(run, 0)?;
    expect_max_calls(run, 1)?;
    Ok(())
}

fn verify_feature_loft_recovery(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume_between(run, 18.55, 18.75)?;
    expect_features(run, 1)?;
    expect_tool_failure_count(run, 1)?;
    expect_tool_ok(run, "geometry_loft")?;
    expect_tool_output_contains(run, "strictly increasing")?;
    expect_max_calls(run, 2)?;
    Ok(())
}

fn verify_feature_path_sweep(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume_between(run, 3.95, 4.05)?;
    expect_features(run, 1)?;
    expect_last_feature(run, "path_sweep", "PathSweep 4-pt profile along 2-pt path on XY")?;
    expect_tool_ok(run, "geometry_path_sweep")?;
    expect_tool_failure_count(run, 0)?;
    expect_max_calls(run, 1)?;
    Ok(())
}

fn verify_feature_path_sweep_bent_edit(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume_between(run, 5.95, 6.05)?;
    expect_features(run, 1)?;
    expect_last_feature(run, "path_sweep", "along 2-pt path on XY")?;
    expect_tool_message_contains(run, "feature_edit", "edited_feature: 1")?;
    expect_tool_failure_count(run, 0)?;
    expect_max_calls(run, 2)?;
    Ok(())
}

fn verify_feature_path_sweep_binding(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume_between(run, 11.9, 12.1)?;
    expect_features(run, 1)?;
    expect_last_feature(run, "path_sweep", "with 5 constraint(s)")?;
    expect_tool_message_contains(run, "feature_bind", "binding_value: 2.000")?;
    expect_tool_message_contains(run, "parameter_set", "value: 3.000")?;
    expect_tool_failure_count(run, 0)?;
    expect_max_calls(run, 4)?;
    let history = run.executor.history_snapshot();
    if history.bindings.len() != 1
        || history.bindings[0].parameter != "constraint_4_value"
        || history.bindings[0].expression != "w"
    {
        return Err("expected F-001.constraint_4_value binding to 'w'".to_string());
    }
    Ok(())
}

fn verify_project_constraint_roundtrip(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_volume_between(run, 3.95, 4.05)?;
    expect_tool_failure_count(run, 0)?;
    expect_max_calls(run, 5)?;
    let project = run
        .executor
        .sandbox_root()
        .join("projects")
        .join("constraint_bench.opuscad");
    let text = std::fs::read_to_string(&project)
        .map_err(|err| format!("constraint project was not saved: {err}"))?;
    for needle in [
        "\"op\": \"path_sweep\"",
        "\"constraints\"",
        "\"kind\": \"length\"",
        "\"path\"",
    ] {
        if !text.contains(needle) {
            return Err(format!("project file is missing '{needle}'"));
        }
    }
    expect_last_feature(run, "path_sweep", "PathSweep")?;
    Ok(())
}

fn verify_project_loft_roundtrip(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_features(run, 1)?;
    expect_volume_between(run, 18.55, 18.75)?;
    expect_tool_failure_count(run, 0)?;
    expect_max_calls(run, 5)?;
    let project = run
        .executor
        .sandbox_root()
        .join("projects")
        .join("loft_bench.opuscad");
    let text = std::fs::read_to_string(&project)
        .map_err(|err| format!("loft project was not saved: {err}"))?;
    for needle in ["\"op\": \"loft\"", "\"sections\"", "\"offset\": 2.0"] {
        if !text.contains(needle) {
            return Err(format!("project file is missing '{needle}'"));
        }
    }
    expect_last_feature(run, "loft", "Loft 2-section profile on XY")?;
    Ok(())
}

pub(crate) fn advanced_sketch_scenarios() -> Vec<Scenario> {
    let constrained_extrude = vec![step(
        "geometry_extrude",
        json!({
            "plane": "xy",
            "profile": rough_rect_profile(),
            "constraints": rect_constraints(4.0, 3.0),
            "height": 2.0,
        }),
    )];
    let mut constraint_edit = constrained_extrude.clone();
    constraint_edit.push(step(
        "feature_edit",
        json!({
            "index": 1,
            "constraints": rect_constraints(5.0, 3.0),
        }),
    ));
    let loft_base = vec![
        step(
            "geometry_loft",
            json!({
                "plane": "xy",
                "sections": loft_sections_2x2_to_4x4(),
                "ruled": true,
            }),
        ),
        step("project_save", json!({ "filename": "loft_bench" })),
    ];
    let path_sweep_constraints = json!([
        { "kind": "perpendicular", "edge_a": 0, "edge_b": 1 },
        { "kind": "parallel", "edge_a": 0, "edge_b": 2 },
        { "kind": "perpendicular", "edge_a": 0, "edge_b": 3 },
        { "kind": "length", "edge": 0, "value": 1.0 },
        { "kind": "distance", "vertex_a": 1, "vertex_b": 2, "value": 1.0 }
    ]);

    vec![
        Scenario {
            id: "feature_extrude_constraints",
            title: "Solve parallel, perpendicular, and dimensional constraints before extruding",
            prompts: vec!["Extrude a constrained sketch"],
            provider: scripted(vec![constrained_extrude]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_feature_extrude_constraints,
        },
        Scenario {
            id: "feature_constraint_edit",
            title: "Edit dimensional constraints and replay the constrained sketch",
            prompts: vec!["Extrude a constrained sketch", "Change the length constraint to 5"],
            provider: scripted(vec![
                vec![step(
                    "geometry_extrude",
                    json!({
                        "plane": "xy",
                        "profile": rough_rect_profile(),
                        "constraints": rect_constraints(4.0, 3.0),
                        "height": 2.0,
                    }),
                )],
                vec![step(
                    "feature_edit",
                    json!({ "index": 1, "constraints": rect_constraints(5.0, 3.0) }),
                )],
            ]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_feature_constraint_edit,
        },
        Scenario {
            id: "feature_constraint_tangent",
            title: "Solve a tangent constraint between adjacent edges of a five-point profile",
            prompts: vec!["Extrude a profile with a tangent seam"],
            provider: scripted(vec![vec![step(
                "geometry_extrude",
                json!({
                    "plane": "xy",
                    "profile": tangent_profile(),
                    "constraints": tangent_constraints(),
                    "height": 2.0,
                }),
            )]]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_feature_constraint_tangent,
        },
        Scenario {
            id: "feature_constraint_binding",
            title: "Bind a dimensional constraint to a parameter and replay on parameter changes",
            prompts: vec![
                "Bind the constraint length",
                "Tune, guard, unbind, and detach the constraint",
            ],
            provider: scripted(vec![
                vec![
                    step(
                        "geometry_extrude",
                        json!({
                            "plane": "xy",
                            "profile": rough_rect_profile(),
                            "constraints": rect_constraints(4.0, 3.0),
                            "height": 2.0,
                        }),
                    ),
                    step("parameter_set", json!({ "name": "w", "expression": "5" })),
                    step(
                        "feature_bind",
                        json!({ "index": 1, "parameter": "constraint_4_value", "expression": "w" }),
                    ),
                ],
                vec![
                    step("parameter_set", json!({ "name": "w", "expression": "6" })),
                    step(
                        "feature_edit",
                        json!({ "index": 1, "constraints": rect_constraints(7.0, 3.0) }),
                    ),
                    step(
                        "feature_unbind",
                        json!({ "index": 1, "parameter": "constraint_4_value" }),
                    ),
                    step("parameter_set", json!({ "name": "w", "expression": "2" })),
                ],
            ]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_feature_constraint_binding,
        },
        Scenario {
            id: "recovery_constraint_tangent",
            title: "Recover from a tangent constraint on non-adjacent edges",
            prompts: vec!["Extrude with constraints"],
            provider: ScenarioProvider::Recovery(RecoveryPlan {
                first: step(
                    "geometry_extrude",
                    json!({
                        "plane": "xy",
                        "profile": rough_rect_profile(),
                        "constraints": [
                            { "kind": "tangent", "edge_a": 0, "edge_b": 2 }
                        ],
                        "height": 2.0,
                    }),
                ),
                retry: step(
                    "geometry_extrude",
                    json!({
                        "plane": "xy",
                        "profile": rough_rect_profile(),
                        "constraints": rect_constraints(4.0, 3.0),
                        "height": 2.0,
                    }),
                ),
            }),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: true,
            verify: verify_recovery_constraint_tangent,
        },
        Scenario {
            id: "feature_loft",
            title: "Loft a solid between two offset sketch sections",
            prompts: vec!["Loft two sketch sections"],
            provider: scripted(vec![vec![step(
                "geometry_loft",
                json!({
                    "plane": "xy",
                    "sections": loft_sections_2x2_to_4x4(),
                    "ruled": true,
                }),
            )]]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_feature_loft,
        },
        Scenario {
            id: "feature_loft_edit",
            title: "Edit a loft section offset and replay the loft feature",
            prompts: vec!["Loft two sketch sections", "Move the second section to offset 4"],
            provider: scripted(vec![
                vec![step(
                    "geometry_loft",
                    json!({
                        "plane": "xy",
                        "sections": loft_sections_2x2_to_4x4(),
                        "ruled": true,
                    }),
                )],
                vec![step(
                    "feature_edit",
                    json!({
                        "index": 1,
                        "sections": [
                            {
                                "offset": 0.0,
                                "profile": [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]]
                            },
                            {
                                "offset": 4.0,
                                "profile": [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]]
                            }
                        ],
                    }),
                )],
            ]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_feature_loft_edit,
        },
        Scenario {
            id: "feature_loft_with_hole",
            title: "Loft matching sections with inner hole loops and cut them through",
            prompts: vec!["Loft a hollow frustum of sections"],
            provider: scripted(vec![vec![step(
                "geometry_loft",
                json!({
                    "plane": "xy",
                    "sections": loft_hole_sections(),
                    "ruled": true,
                }),
            )]]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_feature_loft_with_hole,
        },
        Scenario {
            id: "feature_loft_recovery",
            title: "Recover from loft sections with non-increasing offsets",
            prompts: vec!["Loft two sketch sections"],
            provider: ScenarioProvider::Recovery(RecoveryPlan {
                first: step(
                    "geometry_loft",
                    json!({
                        "plane": "xy",
                        "sections": [
                            {
                                "offset": 2.0,
                                "profile": [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]]
                            },
                            {
                                "offset": 2.0,
                                "profile": [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]]
                            }
                        ],
                        "ruled": true,
                    }),
                ),
                retry: step(
                    "geometry_loft",
                    json!({
                        "plane": "xy",
                        "sections": loft_sections_2x2_to_4x4(),
                        "ruled": true,
                    }),
                ),
            }),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: true,
            verify: verify_feature_loft_recovery,
        },
        Scenario {
            id: "feature_path_sweep",
            title: "Sweep a cross-section profile along a straight planar path",
            prompts: vec!["Sweep a square profile along a path"],
            provider: scripted(vec![vec![step(
                "geometry_path_sweep",
                json!({
                    "plane": "xy",
                    "profile": square_unit_profile(),
                    "path": [[0.0, 0.0], [4.0, 0.0]],
                }),
            )]]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_feature_path_sweep,
        },
        Scenario {
            id: "feature_path_sweep_bent_edit",
            title: "Sweep along a bent path, then edit the path to a longer straight segment",
            prompts: vec![
                "Sweep a square profile along a bent path",
                "Straighten and lengthen the path",
            ],
            provider: scripted(vec![
                vec![step(
                    "geometry_path_sweep",
                    json!({
                        "plane": "xy",
                        "profile": square_unit_profile(),
                        "path": [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0]],
                        "ruled": true,
                    }),
                )],
                vec![step(
                    "feature_edit",
                    json!({
                        "index": 1,
                        "path": [[0.0, 0.0], [6.0, 0.0]],
                    }),
                )],
            ]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_feature_path_sweep_bent_edit,
        },
        Scenario {
            id: "feature_path_sweep_constraint_binding",
            title: "Bind a path-sweep profile length constraint to a parameter",
            prompts: vec![
                "Sweep a constrained profile along a path",
                "Drive the profile width with a parameter",
            ],
            provider: scripted(vec![
                vec![
                    step(
                        "geometry_path_sweep",
                        json!({
                            "plane": "xy",
                            "profile": square_unit_profile(),
                            "constraints": path_sweep_constraints.clone(),
                            "path": [[0.0, 0.0], [4.0, 0.0]],
                        }),
                    ),
                    step("parameter_set", json!({ "name": "w", "expression": "2" })),
                    step(
                        "feature_bind",
                        json!({
                            "index": 1,
                            "parameter": "constraint_4_value",
                            "expression": "w",
                        }),
                    ),
                ],
                vec![step("parameter_set", json!({ "name": "w", "expression": "3" }))],
            ]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_feature_path_sweep_binding,
        },
        Scenario {
            id: "project_constraint_roundtrip",
            title: "Save and reload a project with constrained path-sweep features",
            prompts: vec!["Sweep a constrained profile", "Reload the constrained project"],
            provider: scripted(vec![
                vec![
                    step(
                        "geometry_path_sweep",
                        json!({
                            "plane": "xy",
                            "profile": square_unit_profile(),
                            "constraints": path_sweep_constraints.clone(),
                            "path": [[0.0, 0.0], [4.0, 0.0]],
                        }),
                    ),
                    step("project_save", json!({ "filename": "constraint_bench" })),
                ],
                vec![
                    step(
                        "geometry_build_box",
                        json!({ "width": 1.0, "depth": 1.0, "height": 1.0 }),
                    ),
                    step("project_load", json!({ "filename": "constraint_bench" })),
                ],
            ]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_project_constraint_roundtrip,
        },
        Scenario {
            id: "project_loft_roundtrip",
            title: "Save and reload a project containing a loft feature",
            prompts: vec!["Loft two sketch sections", "Reload the loft project"],
            provider: scripted(vec![
                loft_base,
                vec![
                    step(
                        "geometry_build_box",
                        json!({ "width": 1.0, "depth": 1.0, "height": 1.0 }),
                    ),
                    step("project_load", json!({ "filename": "loft_bench" })),
                ],
            ]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_project_loft_roundtrip,
        },
    ]
}
