//! E2E scenario definitions and engineering-result verification.

use std::collections::BTreeMap;
use std::fs;

use harness_agent::HarnessSnapshot;
use harness_cad::{EvidenceBundle, IntentSpec};
use serde_json::json;

use crate::provider::RecoveryStep;

pub(super) struct E2eRun<'a> {
    pub(super) executor: &'a crate::executor::HeadlessExecutor,
    pub(super) snapshot: &'a HarnessSnapshot,
    pub(super) turn_error: Option<&'a str>,
}

pub(super) struct E2eScenarioDef {
    pub(super) id: &'static str,
    pub(super) prompt: &'static str,
    pub(super) assertions: &'static [&'static str],
    pub(super) intent: fn() -> Result<Option<IntentSpec>, String>,
    pub(super) script: fn() -> Vec<Vec<RecoveryStep>>,
    pub(super) verify: fn(&E2eRun<'_>) -> Result<BTreeMap<String, f64>, E2eFailure>,
}

#[derive(Clone, Debug)]
pub(super) struct E2eFailure {
    pub(super) category: &'static str,
    pub(super) message: String,
}

pub(super) fn failure(category: &'static str, message: impl Into<String>) -> E2eFailure {
    E2eFailure {
        category,
        message: message.into(),
    }
}

fn step(tool: &str, arguments: serde_json::Value) -> RecoveryStep {
    RecoveryStep::new(tool, arguments)
}

fn north_star_intent() -> Result<Option<IntentSpec>, String> {
    Ok(Some(IntentSpec::north_star()?))
}

fn parameter_intent() -> Result<Option<IntentSpec>, String> {
    let spec = IntentSpec::parse_json(
        r#"{
            "format": "opuscad-intent-spec",
            "version": 1,
            "task": "e2e-parameterized-plate",
            "unit": "mm",
            "assertions": [
                { "kind": "bounding_box", "name": "final_outline", "expected": [80.0, 40.0, 5.0], "tolerance": 0.5 },
                { "kind": "volume_range", "name": "final_volume", "min": 15900.0, "max": 16100.0 }
            ]
        }"#,
    )?;
    Ok(Some(spec))
}

fn north_star_script() -> Vec<Vec<RecoveryStep>> {
    vec![vec![
        step(
            "geometry_build_box",
            json!({ "width": 120.0, "depth": 80.0, "height": 10.0 }),
        ),
        step("geometry_fillet", json!({ "radius": 3.0, "edges": [0, 2, 4, 6] })),
        step(
            "geometry_boolean",
            json!({
                "operation": "cut",
                "operand_kind": "cylinder",
                "radius": 4.0,
                "height": 30.0,
                "translate": [20.0, 20.0, -10.0]
            }),
        ),
        step(
            "geometry_boolean",
            json!({
                "operation": "cut",
                "operand_kind": "cylinder",
                "radius": 4.0,
                "height": 30.0,
                "translate": [100.0, 20.0, -10.0]
            }),
        ),
        step(
            "geometry_boolean",
            json!({
                "operation": "cut",
                "operand_kind": "cylinder",
                "radius": 4.0,
                "height": 30.0,
                "translate": [20.0, 60.0, -10.0]
            }),
        ),
        step(
            "geometry_boolean",
            json!({
                "operation": "cut",
                "operand_kind": "cylinder",
                "radius": 4.0,
                "height": 30.0,
                "translate": [100.0, 60.0, -10.0]
            }),
        ),
        step("query_measure", json!({})),
        step(
            "file_export",
            json!({ "format": "step", "filename": "north_star_plate" }),
        ),
    ]]
}

fn parameter_script() -> Vec<Vec<RecoveryStep>> {
    vec![vec![
        step(
            "geometry_build_box",
            json!({ "width": 60.0, "depth": 40.0, "height": 5.0 }),
        ),
        step("parameter_set", json!({ "name": "w", "expression": "60" })),
        step(
            "feature_bind",
            json!({ "index": 1, "parameter": "width", "expression": "w" }),
        ),
        step("parameter_set", json!({ "name": "w", "expression": "80" })),
        step("query_measure", json!({})),
        step("project_save", json!({ "filename": "e2e_plate" })),
        step("file_export", json!({ "format": "step", "filename": "e2e_plate" })),
    ]]
}

pub(super) fn scenario_defs() -> Vec<E2eScenarioDef> {
    vec![
        E2eScenarioDef {
            id: "north_star_plate",
            prompt: "Create a 120 x 80 x 10 mm mounting plate with four 8 mm diameter through holes at (20,20), (100,20), (20,60), (100,60), R3 fillets on the four vertical corners, then measure it and export a STEP file named north_star_plate.",
            assertions: &[
                "turn_completed_without_error",
                "geometry_verified",
                "intent_assertions_passed",
                "evidence_bound_to_final_revision",
                "export_artifact_present",
            ],
            intent: north_star_intent,
            script: north_star_script,
            verify: verify_north_star,
        },
        E2eScenarioDef {
            id: "parameterized_plate_export",
            prompt: "Create a 60 x 40 x 5 mm box, expose its width as parameter w, change w to 80, measure the result, save the project as e2e_plate, and export a STEP file named e2e_plate.",
            assertions: &[
                "turn_completed_without_error",
                "geometry_verified",
                "intent_assertions_passed",
                "parameter_binding_evaluated",
                "evidence_bound_to_final_revision",
                "project_artifact_present",
                "export_artifact_present",
            ],
            intent: parameter_intent,
            script: parameter_script,
            verify: verify_parameterized_plate,
        },
    ]
}

fn model_failure_message(snapshot: &HarnessSnapshot) -> Option<String> {
    snapshot
        .timeline
        .iter()
        .find(|entry| {
            entry.kind == "assistant"
                && (entry.body.starts_with("Model request failed")
                    || entry.body.starts_with("The model returned an empty response")
                    || entry.body.starts_with("Stopped after reaching"))
        })
        .map(|entry| entry.body.clone())
}

fn measurements_map(evidence: &EvidenceBundle) -> BTreeMap<String, f64> {
    let mut map = BTreeMap::new();
    for measurement in &evidence.measurements {
        map.insert(measurement.name.clone(), round3(measurement.value));
    }
    map
}

pub(super) fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

fn require_evidence(run: &E2eRun<'_>) -> Result<(harness_cad::CadBuild, EvidenceBundle), E2eFailure> {
    if let Some(err) = run.turn_error {
        return Err(failure("harness_error", format!("run_turn failed: {err}")));
    }
    if let Some(message) = model_failure_message(run.snapshot) {
        return Err(failure("model_failure", message));
    }
    let build = run
        .executor
        .last_build()
        .cloned()
        .ok_or_else(|| failure("missing_tool_use", "no geometry was built by the turn"))?;
    if !build.verification.passed {
        return Err(failure(
            "geometry_failed",
            format!("geometry verification failed: {}", build.verification.summary()),
        ));
    }
    let evidence = run
        .executor
        .active_evidence()
        .ok_or_else(|| failure("evidence_mismatch", "no evidence bundle bound to active revision"))?;
    if evidence.document_id != build.document_id || evidence.revision_id != build.revision_id {
        return Err(failure(
            "evidence_mismatch",
            format!(
                "evidence scope {}@{} does not match build {}@{}",
                evidence.document_id, evidence.revision_id, build.document_id, build.revision_id
            ),
        ));
    }
    Ok((build, evidence))
}

fn require_passing_intent(evidence: &EvidenceBundle) -> Result<(), E2eFailure> {
    let intent = evidence
        .intent
        .as_ref()
        .ok_or_else(|| failure("intent_failed", "intent report missing from evidence bundle"))?;
    if !intent.configured {
        return Err(failure("intent_failed", "intent assertions were not configured"));
    }
    if !intent.passed {
        let failed: Vec<String> = intent
            .assertions
            .iter()
            .filter(|assertion| !assertion.passed)
            .map(|assertion| {
                format!(
                    "{} expected {} got {}",
                    assertion.kind, assertion.expected, assertion.actual
                )
            })
            .collect();
        return Err(failure(
            "intent_failed",
            format!("intent assertions failed: {}", failed.join("; ")),
        ));
    }
    Ok(())
}

fn require_result_binding(run: &E2eRun<'_>, evidence: &EvidenceBundle) -> Result<(), E2eFailure> {
    let result = run
        .snapshot
        .timeline
        .iter()
        .rev()
        .find(|entry| entry.kind == "result")
        .ok_or_else(|| failure("evidence_mismatch", "turn did not emit a result entry"))?;
    if result.status != "done" {
        return Err(failure(
            "evidence_mismatch",
            format!("turn result status is '{}'", result.status),
        ));
    }
    let bound = result
        .evidence
        .as_ref()
        .ok_or_else(|| failure("evidence_mismatch", "result entry has no evidence bundle"))?;
    if bound.document_id != evidence.document_id
        || bound.revision_id != evidence.revision_id
        || bound.id != evidence.id
    {
        return Err(failure(
            "evidence_mismatch",
            "result entry evidence is not bound to the final active revision",
        ));
    }
    Ok(())
}

fn require_artifact(run: &E2eRun<'_>, relative_path: &str) -> Result<(), E2eFailure> {
    let path = run.executor.sandbox_root().join(relative_path);
    let metadata = fs::metadata(&path).map_err(|err| {
        failure(
            "artifact_missing",
            format!("artifact '{relative_path}' missing: {err}"),
        )
    })?;
    if !metadata.is_file() || metadata.len() == 0 {
        return Err(failure(
            "artifact_missing",
            format!("artifact '{relative_path}' is empty or not a file"),
        ));
    }
    Ok(())
}

fn verify_north_star(run: &E2eRun<'_>) -> Result<BTreeMap<String, f64>, E2eFailure> {
    let (_build, evidence) = require_evidence(run)?;
    require_passing_intent(&evidence)?;
    require_result_binding(run, &evidence)?;
    require_artifact(run, "exports/north_star_plate.step")?;
    let measurements = measurements_map(&evidence);
    for required in ["volume", "bbox_x", "bbox_y", "bbox_z", "hole_count", "hole_diameter", "fillet_radius"] {
        if !measurements.contains_key(required) {
            return Err(failure(
                "measurement_mismatch",
                format!("expected measurement '{required}' missing from evidence"),
            ));
        }
    }
    Ok(measurements)
}

fn verify_parameterized_plate(run: &E2eRun<'_>) -> Result<BTreeMap<String, f64>, E2eFailure> {
    let (_build, evidence) = require_evidence(run)?;
    require_passing_intent(&evidence)?;
    require_result_binding(run, &evidence)?;
    let history = run.executor.history_snapshot();
    let parameter_ok = history
        .parameters
        .iter()
        .any(|parameter| parameter.name == "w" && (parameter.value - 80.0).abs() < 1e-6);
    let binding_ok = history
        .bindings
        .iter()
        .any(|binding| binding.parameter == "width" && binding.expression == "w");
    if !parameter_ok || !binding_ok {
        return Err(failure(
            "measurement_mismatch",
            format!(
                "parameter binding not evaluated as requested: parameters={:?} bindings={:?}",
                history.parameters, history.bindings
            ),
        ));
    }
    require_artifact(run, "projects/e2e_plate.opuscad")?;
    require_artifact(run, "exports/e2e_plate.step")?;
    let measurements = measurements_map(&evidence);
    for required in ["volume", "bbox_x", "bbox_y", "bbox_z"] {
        if !measurements.contains_key(required) {
            return Err(failure(
                "measurement_mismatch",
                format!("expected measurement '{required}' missing from evidence"),
            ));
        }
    }
    Ok(measurements)
}

