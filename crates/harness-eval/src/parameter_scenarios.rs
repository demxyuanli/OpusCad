//! Parametric expression, binding, and cycle-guard benchmark scenarios.

use harness_agent::ToolExecutor;
use harness_cad::{CadKind, CadSpec, Feature, RevolveAxis};
use serde_json::json;

use crate::executor::{ApprovalPolicy, HeadlessExecutor};
use crate::provider::{RecoveryPlan, RecoveryStep, ScenarioProvider};
use crate::scenarios::{Scenario, ScenarioRun};
use crate::verification::{
    expect_build_label_contains, expect_last_feature, expect_tool_failure_count,
    expect_tool_message_contains, expect_tool_ok, expect_tool_output_contains, expect_features,
    expect_max_calls, expect_verified, expect_volume, expect_volume_between,
};

fn step(tool: &str, arguments: serde_json::Value) -> RecoveryStep {
    RecoveryStep::new(tool, arguments)
}

fn scripted(turns: Vec<Vec<RecoveryStep>>) -> ScenarioProvider {
    ScenarioProvider::Scripted(turns)
}

fn preload_box(executor: &mut HeadlessExecutor) -> Result<(), String> {
    executor
        .build_cad(&CadSpec::for_kind(CadKind::Box))
        .map(|_| ())
}

fn verify_parameter_expression_replay(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 27.0, 0.05)?;
    expect_features(run, 1)?;
    expect_max_calls(run, 8)?;
    expect_tool_failure_count(run, 0)?;
    expect_tool_message_contains(run, "parameter_set", "value: 6.000")?;
    expect_tool_message_contains(run, "feature_bind", "binding_value: 6.000")?;
    expect_tool_message_contains(run, "parameter_set", "value: 1.500")?;
    expect_tool_message_contains(run, "parameter_list", "binding F-001.width: width")?;
    expect_tool_message_contains(run, "feature_unbind", "value: 4.500")?;
    expect_tool_message_contains(run, "parameter_delete", "deleted_parameter: width")?;
    let history = run.executor.history_snapshot();
    if history.parameters.len() != 1 {
        return Err(format!(
            "expected 1 remaining parameter, got {}",
            history.parameters.len()
        ));
    }
    let remaining = &history.parameters[0];
    if remaining.name != "p1" || (remaining.value - 1.5).abs() > 1e-6 {
        return Err(format!(
            "expected parameter p1 = 1.5, got {} = {:.3}",
            remaining.name, remaining.value
        ));
    }
    if !history.bindings.is_empty() {
        return Err(format!(
            "expected bindings to be cleared, got {}",
            history.bindings.len()
        ));
    }
    let Some(build) = run.executor.last_build() else {
        return Err("no geometry was built".to_string());
    };
    if !build.label.contains("Box 4.50 x 3.00 x 2.00") {
        return Err(format!(
            "expected replayed box width 4.50, got '{}'",
            build.label
        ));
    }
    Ok(())
}

fn verify_parameter_cycle_guard(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 16.0, 0.05)?;
    expect_features(run, 1)?;
    expect_max_calls(run, 9)?;
    expect_tool_failure_count(run, 4)?;
    expect_tool_message_contains(run, "parameter_list", "parameter b: 6.000 = a * 3")?;
    expect_tool_output_contains(run, "parameter cycle detected: a -> b -> a")?;
    expect_tool_output_contains(run, "bound to expression 'a'")?;
    expect_tool_output_contains(run, "unknown parameter 'missing_param'")?;
    expect_tool_output_contains(run, "referenced by parameter 'b'")?;
    let history = run.executor.history_snapshot();
    if history.parameters.len() != 2 {
        return Err(format!(
            "expected 2 parameters after rollback, got {}",
            history.parameters.len()
        ));
    }
    let Some(a) = history.parameters.iter().find(|item| item.name == "a") else {
        return Err("parameter a is missing".to_string());
    };
    if (a.value - 2.0).abs() > 1e-6 {
        return Err(format!(
            "cycle failure must leave a = 2.0, got {:.3}",
            a.value
        ));
    }
    if history.bindings.len() != 1
        || history.bindings[0].feature != "F-001"
        || history.bindings[0].parameter != "depth"
        || history.bindings[0].expression != "a"
    {
        return Err("expected F-001.depth binding to remain on 'a'".to_string());
    }
    let Some(build) = run.executor.last_build() else {
        return Err("no geometry was built".to_string());
    };
    if !build.label.contains("Box 4.00 x 2.00 x 2.00") {
        return Err(format!(
            "expected bound depth 2.00, got '{}'",
            build.label
        ));
    }
    Ok(())
}

fn verify_recovery_parameter_bind(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 36.0, 0.05)?;
    expect_features(run, 1)?;
    expect_max_calls(run, 2)?;
    expect_tool_failure_count(run, 1)?;
    expect_tool_ok(run, "feature_bind")?;
    expect_tool_message_contains(run, "feature_bind", "binding_value: 6.000")?;
    let history = run.executor.history_snapshot();
    if history.bindings.len() != 1
        || history.bindings[0].parameter != "width"
        || history.bindings[0].expression != "6"
    {
        return Err("expected retried F-001.width binding to expression '6'".to_string());
    }
    let Some(build) = run.executor.last_build() else {
        return Err("no geometry was built".to_string());
    };
    if !build.label.contains("Box 6.00 x 3.00 x 2.00") {
        return Err(format!(
            "expected retried width 6.00, got '{}'",
            build.label
        ));
    }
    Ok(())
}

fn verify_project_parameter_roundtrip(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 36.0, 0.05)?;
    expect_features(run, 1)?;
    expect_max_calls(run, 9)?;
    expect_tool_failure_count(run, 0)?;
    expect_tool_message_contains(run, "parameter_set", "value: 4.000")?;
    expect_tool_message_contains(run, "parameter_list", "parameter w: 6.000 = scale * 1.5")?;
    let project = run
        .executor
        .sandbox_root()
        .join("projects")
        .join("param_bench.opuscad");
    let text = std::fs::read_to_string(&project)
        .map_err(|err| format!("parameter project was not saved: {err}"))?;
    for needle in [
        "\"version\": 5",
        "\"parameters\"",
        "\"bindings\"",
        "\"expression\": \"scale * 1.5\"",
    ] {
        if !text.contains(needle) {
            return Err(format!("project file is missing '{needle}'"));
        }
    }
    let history = run.executor.history_snapshot();
    if history.parameters.len() != 2 {
        return Err(format!(
            "expected 2 parameters after load, got {}",
            history.parameters.len()
        ));
    }
    let Some(scale) = history.parameters.iter().find(|item| item.name == "scale") else {
        return Err("parameter scale is missing after load".to_string());
    };
    let Some(w) = history.parameters.iter().find(|item| item.name == "w") else {
        return Err("parameter w is missing after load".to_string());
    };
    if (scale.value - 4.0).abs() > 1e-6 || (w.value - 6.0).abs() > 1e-6 {
        return Err(format!(
            "expected scale = 4 and w = 6 after update, got {} = {:.3}, {} = {:.3}",
            scale.name, scale.value, w.name, w.value
        ));
    }
    if history.bindings.len() != 1
        || history.bindings[0].feature != "F-001"
        || history.bindings[0].parameter != "width"
        || history.bindings[0].expression != "w"
    {
        return Err("expected F-001.width binding to w after load".to_string());
    }
    let Some(build) = run.executor.last_build() else {
        return Err("no geometry was built".to_string());
    };
    if !build.label.contains("Box 6.00 x 3.00 x 2.00") {
        return Err(format!(
            "expected width 6.00 after parameter change, got '{}'",
            build.label
        ));
    }
    Ok(())
}

fn feature_detail(history: &harness_cad::DocumentHistory, index: usize) -> Option<&Feature> {
    history
        .features
        .iter()
        .find(|item| item.index == index)
        .and_then(|item| item.detail.as_ref())
}

fn preload_sweep(executor: &mut HeadlessExecutor) -> Result<(), String> {
    let mut spec = CadSpec::for_kind(CadKind::Box);
    spec.width = 1.0;
    spec.depth = 1.0;
    spec.height = 1.0;
    executor.build_cad(&spec)?;
    executor.sweep(2, [2.0, 0.0, 0.0], [0.0; 3])?;
    executor.set_parameter("n", "7")?;
    Ok(())
}

fn verify_parameter_vector_binding(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 24.0, 0.05)?;
    expect_features(run, 2)?;
    expect_max_calls(run, 9)?;
    expect_tool_failure_count(run, 1)?;
    expect_tool_message_contains(run, "feature_bind", "binding_value: 5.000")?;
    expect_tool_message_contains(run, "feature_bind", "binding_value: 30.000")?;
    expect_tool_message_contains(run, "parameter_set", "value: 7.000")?;
    expect_tool_message_contains(run, "feature_unbind", "value: 7.000")?;
    expect_tool_output_contains(run, "bound to expression 'dx'")?;
    expect_build_label_contains(run, "(transformed)")?;
    let history = run.executor.history_snapshot();
    if history.bindings.len() != 1
        || history.bindings[0].feature != "F-002"
        || history.bindings[0].parameter != "rotate_z"
        || history.bindings[0].expression != "dx * 6"
    {
        return Err("expected only F-002.rotate_z binding to 'dx * 6'".to_string());
    }
    match feature_detail(&history, 2) {
        Some(Feature::Transform {
            translate,
            rotate_deg,
        }) => {
            if (translate[0] - 7.0).abs() > 1e-6
                || translate[1].abs() > 1e-6
                || translate[2].abs() > 1e-6
                || rotate_deg[0].abs() > 1e-6
                || rotate_deg[1].abs() > 1e-6
                || (rotate_deg[2] - 24.0).abs() > 1e-6
            {
                return Err(format!(
                    "expected resolved transform translate [7,0,0] rotate [0,0,24], got translate [{:.2},{:.2},{:.2}] rotate [{:.2},{:.2},{:.2}]",
                    translate[0], translate[1], translate[2],
                    rotate_deg[0], rotate_deg[1], rotate_deg[2]
                ));
            }
        }
        _ => return Err("expected resolved transform feature detail at index 2".to_string()),
    }
    Ok(())
}

fn verify_parameter_pattern_count_binding(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 4.0, 0.05)?;
    expect_features(run, 2)?;
    expect_max_calls(run, 7)?;
    expect_tool_failure_count(run, 1)?;
    expect_tool_message_contains(run, "feature_bind", "binding_value: 3.000")?;
    expect_tool_message_contains(run, "parameter_set", "value: 4.000")?;
    expect_tool_message_contains(run, "feature_unbind", "value: 4.000")?;
    expect_tool_output_contains(run, "must evaluate to an integer")?;
    expect_last_feature(run, "pattern", "Pattern count=4")?;
    expect_build_label_contains(run, "pattern x4")?;
    let history = run.executor.history_snapshot();
    if !history.bindings.is_empty() {
        return Err(format!(
            "expected bindings to be cleared, got {}",
            history.bindings.len()
        ));
    }
    let Some(n) = history.parameters.iter().find(|item| item.name == "n") else {
        return Err("parameter n is missing".to_string());
    };
    if (n.value - 4.0).abs() > 1e-6 {
        return Err(format!("expected n = 4 after unbind, got {:.3}", n.value));
    }
    match feature_detail(&history, 2) {
        Some(Feature::Pattern {
            count,
            translate,
            rotate_deg,
        }) => {
            if *count != 4
                || (translate[0] - 2.0).abs() > 1e-6
                || translate[1].abs() > 1e-6
                || rotate_deg[2].abs() > 1e-6
            {
                return Err(format!(
                    "expected frozen pattern count=4 translate [2,0,0], got count={count} translate [{:.2},{:.2},{:.2}]",
                    translate[0], translate[1], translate[2]
                ));
            }
        }
        _ => return Err("expected pattern feature detail at index 2".to_string()),
    }
    Ok(())
}

fn verify_parameter_axis_binding(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume_between(run, 28.0, 28.6)?;
    expect_features(run, 1)?;
    expect_max_calls(run, 7)?;
    expect_tool_failure_count(run, 2)?;
    expect_tool_message_contains(run, "feature_bind", "binding_value: 2.000")?;
    expect_tool_message_contains(run, "parameter_set", "value: 1.000")?;
    expect_tool_message_contains(run, "feature_unbind", "value: 1.000")?;
    expect_tool_output_contains(run, "must evaluate to 1 (x), 2 (y), or 3 (z), got 4")?;
    expect_tool_output_contains(run, "must lie in the XY plane")?;
    expect_last_feature(run, "revolve", "around X on XY")?;
    expect_build_label_contains(run, "around X on XY")?;
    let history = run.executor.history_snapshot();
    if !history.bindings.is_empty() {
        return Err(format!(
            "expected bindings to be cleared, got {}",
            history.bindings.len()
        ));
    }
    let Some(ax) = history.parameters.iter().find(|item| item.name == "ax") else {
        return Err("parameter ax is missing".to_string());
    };
    if (ax.value - 1.0).abs() > 1e-6 {
        return Err(format!("expected ax = 1 after rollback, got {:.3}", ax.value));
    }
    match feature_detail(&history, 1) {
        Some(Feature::Revolve { axis, .. }) => {
            if *axis != RevolveAxis::X {
                return Err(format!("expected frozen axis X, got {}", axis.as_str()));
            }
        }
        _ => return Err("expected revolve feature detail at index 1".to_string()),
    }
    Ok(())
}

fn verify_recovery_parameter_integer(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_verified(run)?;
    expect_volume(run, 3.0, 0.05)?;
    expect_features(run, 2)?;
    expect_max_calls(run, 2)?;
    expect_tool_failure_count(run, 1)?;
    expect_tool_ok(run, "feature_bind")?;
    expect_tool_message_contains(run, "feature_bind", "binding_value: 3.000")?;
    expect_tool_output_contains(run, "must evaluate to an integer")?;
    expect_tool_output_contains(run, "wrap the expression with floor() or round()")?;
    expect_last_feature(run, "sweep", "Sweep steps=3")?;
    expect_build_label_contains(run, "sweep x3")?;
    let history = run.executor.history_snapshot();
    if history.bindings.len() != 1
        || history.bindings[0].feature != "F-002"
        || history.bindings[0].parameter != "steps"
        || history.bindings[0].expression != "floor(n / 2)"
    {
        return Err("expected F-002.steps binding to 'floor(n / 2)'".to_string());
    }
    match feature_detail(&history, 2) {
        Some(Feature::Sweep { steps, .. }) => {
            if *steps != 3 {
                return Err(format!("expected sweep steps = 3, got {steps}"));
            }
        }
        _ => return Err("expected sweep feature detail at index 2".to_string()),
    }
    Ok(())
}

pub(crate) fn parameter_scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            id: "parameter_expression_replay",
            title: "Drive feature dimensions with named parameter expressions and replay",
            prompts: vec!["Drive a box with parameters", "Tune and detach the parameter"],
            provider: scripted(vec![
                vec![
                    step(
                        "geometry_build_box",
                        json!({ "width": 4.0, "depth": 3.0, "height": 2.0 }),
                    ),
                    step("parameter_set", json!({ "name": "p1", "expression": "4 / 2" })),
                    step(
                        "parameter_set",
                        json!({ "name": "width", "expression": "p1 * 3" }),
                    ),
                    step(
                        "feature_bind",
                        json!({ "index": 1, "parameter": "width", "expression": "width" }),
                    ),
                ],
                vec![
                    step(
                        "parameter_set",
                        json!({ "name": "p1", "expression": "1.5" }),
                    ),
                    step("parameter_list", json!({})),
                    step(
                        "feature_unbind",
                        json!({ "index": 1, "parameter": "width" }),
                    ),
                    step("parameter_delete", json!({ "name": "width" })),
                ],
            ]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_parameter_expression_replay,
        },
        Scenario {
            id: "parameter_cycle_guard",
            title: "Reject parameter cycles, bound edits, unknown refs, and referenced deletes",
            prompts: vec![
                "Guard parameter expressions",
                "Exercise binding guards",
                "List guarded parameters",
            ],
            provider: scripted(vec![
                vec![
                    step(
                        "geometry_build_box",
                        json!({ "width": 4.0, "depth": 3.0, "height": 2.0 }),
                    ),
                    step("parameter_set", json!({ "name": "a", "expression": "2" })),
                    step("parameter_set", json!({ "name": "b", "expression": "a * 3" })),
                    step("parameter_set", json!({ "name": "a", "expression": "b + 1" })),
                ],
                vec![
                    step(
                        "feature_bind",
                        json!({ "index": 1, "parameter": "depth", "expression": "a" }),
                    ),
                    step("feature_edit", json!({ "index": 1, "depth": 9.0 })),
                    step(
                        "feature_bind",
                        json!({ "index": 1, "parameter": "width", "expression": "missing_param" }),
                    ),
                    step("parameter_delete", json!({ "name": "a" })),
                ],
                vec![step("parameter_list", json!({}))],
            ]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_parameter_cycle_guard,
        },
        Scenario {
            id: "recovery_parameter_bind",
            title: "Recover from an unknown parameter reference in a binding with a literal retry",
            prompts: vec!["Bind box width"],
            provider: ScenarioProvider::Recovery(RecoveryPlan {
                first: step(
                    "feature_bind",
                    json!({ "index": 1, "parameter": "width", "expression": "missing * 2" }),
                ),
                retry: step(
                    "feature_bind",
                    json!({ "index": 1, "parameter": "width", "expression": "6" }),
                ),
            }),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: Some(preload_box),
            recovery: true,
            verify: verify_recovery_parameter_bind,
        },
        Scenario {
            id: "project_parameter_roundtrip",
            title: "Save and reload a project with parameters and bindings, then recompute",
            prompts: vec![
                "Persist parameters in a project",
                "Reload the parameter project and tune it",
            ],
            provider: scripted(vec![
                vec![
                    step(
                        "geometry_build_box",
                        json!({ "width": 4.0, "depth": 3.0, "height": 2.0 }),
                    ),
                    step("parameter_set", json!({ "name": "scale", "expression": "2" })),
                    step(
                        "parameter_set",
                        json!({ "name": "w", "expression": "scale * 1.5" }),
                    ),
                    step(
                        "feature_bind",
                        json!({ "index": 1, "parameter": "width", "expression": "w" }),
                    ),
                ],
                vec![
                    step("project_save", json!({ "filename": "param_bench" })),
                    step(
                        "geometry_build_box",
                        json!({ "width": 1.0, "depth": 1.0, "height": 1.0 }),
                    ),
                    step("project_load", json!({ "filename": "param_bench" })),
                    step("parameter_set", json!({ "name": "scale", "expression": "4" })),
                    step("parameter_list", json!({})),
                ],
            ]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_project_parameter_roundtrip,
        },
        Scenario {
            id: "parameter_vector_binding",
            title: "Bind transform vector components to parameters and guard vector edits",
            prompts: vec![
                "Drive the transform offset and rotation with parameters",
                "Tune, unfreeze, and replay the transform",
            ],
            provider: scripted(vec![
                vec![
                    step(
                        "geometry_build_box",
                        json!({ "width": 4.0, "depth": 3.0, "height": 2.0 }),
                    ),
                    step(
                        "geometry_transform",
                        json!({ "translate": [1.0, 0.0, 0.0], "rotate_deg": [0.0, 0.0, 0.0] }),
                    ),
                    step("parameter_set", json!({ "name": "dx", "expression": "5" })),
                    step(
                        "feature_bind",
                        json!({ "index": 2, "parameter": "translate_x", "expression": "dx" }),
                    ),
                    step(
                        "feature_bind",
                        json!({ "index": 2, "parameter": "rotate_z", "expression": "dx * 6" }),
                    ),
                ],
                vec![
                    step(
                        "feature_edit",
                        json!({ "index": 2, "translate": [0.0, 0.0, 0.0] }),
                    ),
                    step("parameter_set", json!({ "name": "dx", "expression": "7" })),
                    step(
                        "feature_unbind",
                        json!({ "index": 2, "parameter": "translate_x" }),
                    ),
                    step("parameter_set", json!({ "name": "dx", "expression": "4" })),
                ],
            ]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_parameter_vector_binding,
        },
        Scenario {
            id: "parameter_pattern_count_binding",
            title: "Bind pattern count to a parameter and reject fractional counts",
            prompts: vec![
                "Bind pattern count to a parameter",
                "Reject a fractional count and adjust the pattern",
            ],
            provider: scripted(vec![
                vec![
                    step(
                        "geometry_build_box",
                        json!({ "width": 1.0, "depth": 1.0, "height": 1.0 }),
                    ),
                    step(
                        "geometry_pattern",
                        json!({ "count": 2, "translate": [2.0, 0.0, 0.0] }),
                    ),
                    step("parameter_set", json!({ "name": "n", "expression": "3" })),
                    step(
                        "feature_bind",
                        json!({ "index": 2, "parameter": "count", "expression": "n" }),
                    ),
                ],
                vec![
                    step("parameter_set", json!({ "name": "n", "expression": "2.5" })),
                    step("parameter_set", json!({ "name": "n", "expression": "4" })),
                    step(
                        "feature_unbind",
                        json!({ "index": 2, "parameter": "count" }),
                    ),
                ],
            ]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_parameter_pattern_count_binding,
        },
        Scenario {
            id: "parameter_axis_binding",
            title: "Bind a revolve axis selector and roll back invalid or off-plane axes",
            prompts: vec![
                "Drive the revolve axis with a parameter",
                "Exercise invalid axis selectors and return to X",
            ],
            provider: scripted(vec![
                vec![
                    step(
                        "geometry_revolve",
                        json!({
                            "plane": "xy",
                            "profile": [[1.0, 1.0], [4.0, 1.0], [4.0, 2.0], [1.0, 2.0]],
                            "axis": "x",
                            "angle_deg": 360.0,
                        }),
                    ),
                    step("parameter_set", json!({ "name": "ax", "expression": "2" })),
                    step(
                        "feature_bind",
                        json!({ "index": 1, "parameter": "axis", "expression": "ax" }),
                    ),
                ],
                vec![
                    step("parameter_set", json!({ "name": "ax", "expression": "4" })),
                    step("parameter_set", json!({ "name": "ax", "expression": "3" })),
                    step("parameter_set", json!({ "name": "ax", "expression": "1" })),
                    step(
                        "feature_unbind",
                        json!({ "index": 1, "parameter": "axis" }),
                    ),
                ],
            ]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_parameter_axis_binding,
        },
        Scenario {
            id: "recovery_parameter_integer",
            title: "Recover from a fractional sweep steps binding with floor()",
            prompts: vec!["Bind sweep steps"],
            provider: ScenarioProvider::Recovery(RecoveryPlan {
                first: step(
                    "feature_bind",
                    json!({ "index": 2, "parameter": "steps", "expression": "n / 2" }),
                ),
                retry: step(
                    "feature_bind",
                    json!({ "index": 2, "parameter": "steps", "expression": "floor(n / 2)" }),
                ),
            }),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: Some(preload_sweep),
            recovery: true,
            verify: verify_recovery_parameter_integer,
        },
    ]
}
