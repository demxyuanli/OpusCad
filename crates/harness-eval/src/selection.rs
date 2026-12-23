//! Face-level select->act end-to-end suite: CPU pick, selection context,
//! face tools, stale/missing selection rejection, and evidence target binding.

use std::fs;
use std::path::Path;

use harness_agent::ToolExecutor;
use harness_cad::{
    resolve_face_selection, CadBuild, CadKind, CadSpec, SelectionTarget,
};
use serde::{Deserialize, Serialize};

use crate::executor::{ApprovalPolicy, HeadlessExecutor};

pub const SELECTION_REPORT_FORMAT: &str = "opuscad-selection-report";
pub const SELECTION_REPORT_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SelectionScenarioReport {
    pub id: String,
    pub passed: bool,
    pub assertions: Vec<String>,
    #[serde(default)]
    pub failure_category: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub selection_id: Option<String>,
    #[serde(default)]
    pub face_id: Option<u32>,
    #[serde(default)]
    pub revision_id: Option<u64>,
    #[serde(default)]
    pub evidence_target_face_id: Option<u32>,
    #[serde(default)]
    pub evidence_target_revision: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct SelectionMetrics {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub stale_rejections: usize,
    pub missing_rejections: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SelectionReport {
    pub format: String,
    pub version: u32,
    pub metrics: SelectionMetrics,
    pub scenarios: Vec<SelectionScenarioReport>,
}

impl SelectionReport {
    pub fn write(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|err| format!("failed to create selection report directory: {err}"))?;
            }
        }
        let text = serde_json::to_string_pretty(self)
            .map_err(|err| format!("failed to encode selection report: {err}"))?;
        fs::write(path, text).map_err(|err| format!("failed to write selection report: {err}"))
    }
}

#[derive(Default)]
struct SelectionOutcome {
    assertions: Vec<String>,
    selection_id: Option<String>,
    face_id: Option<u32>,
    revision_id: Option<u64>,
    evidence_target_face_id: Option<u32>,
    evidence_target_revision: Option<u64>,
    stale_rejections: usize,
    missing_rejections: usize,
}

struct SelectionScenarioDef {
    id: &'static str,
    run: fn() -> Result<SelectionOutcome, String>,
}

fn ensure(condition: bool, message: impl Into<String>) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

fn box_spec() -> CadSpec {
    let mut spec = CadSpec::for_kind(CadKind::Box);
    spec.width = 40.0;
    spec.depth = 30.0;
    spec.height = 20.0;
    spec.deflection = 0.5;
    spec
}

fn build_box(executor: &mut HeadlessExecutor) -> Result<CadBuild, String> {
    let build = executor.build_cad(&box_spec())?;
    ensure(
        build.verification.passed,
        format!("box build failed verification: {}", build.verification.summary()),
    )?;
    Ok(build)
}

fn bounds(build: &CadBuild) -> Result<([f64; 3], [f64; 3]), String> {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for position in &build.mesh.positions {
        for axis in 0..3 {
            let value = position[axis] as f64;
            if !value.is_finite() {
                continue;
            }
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    }
    ensure(
        min.iter().all(|value| value.is_finite()) && max.iter().all(|value| value.is_finite()),
        "build mesh has no finite bounds",
    )?;
    Ok((min, max))
}

fn pick_face_from_top(build: &CadBuild) -> Result<SelectionTarget, String> {
    let (min, max) = bounds(build)?;
    let origin = [
        (min[0] + max[0]) * 0.5,
        (min[1] + max[1]) * 0.5,
        max[2] + 25.0,
    ];
    resolve_face_selection(build, "node:document", origin, [0.0, 0.0, -1.0])
        .ok_or_else(|| "top-down CPU raycast missed the box".to_string())
}

fn pick_face_from_side(build: &CadBuild) -> Result<SelectionTarget, String> {
    let (min, max) = bounds(build)?;
    let origin = [
        max[0] + 25.0,
        (min[1] + max[1]) * 0.5,
        (min[2] + max[2]) * 0.5,
    ];
    resolve_face_selection(build, "node:document", origin, [-1.0, 0.0, 0.0])
        .ok_or_else(|| "side CPU raycast missed the box".to_string())
}

fn measure_value(measurements: &[harness_cad::Measurement], name: &str) -> Option<f64> {
    measurements
        .iter()
        .find(|item| item.name == name)
        .map(|item| item.value)
}

fn pick_measure_shell() -> Result<SelectionOutcome, String> {
    let mut executor = HeadlessExecutor::new()?;
    executor.set_approval_policy(ApprovalPolicy::ApproveAll);
    let build = build_box(&mut executor)?;
    let initial_revision = build.revision_id;
    ensure(initial_revision >= 1, "initial revision must be positive")?;

    let target = pick_face_from_top(&build)?;
    let repeat = pick_face_from_top(&build)?;
    ensure(
        repeat.face_id == target.face_id,
        format!(
            "repeated pick on the same face returned face {} then {}",
            target.face_id, repeat.face_id
        ),
    )?;
    let side = pick_face_from_side(&build)?;
    ensure(
        side.face_id != target.face_id,
        format!("side pick unexpectedly mapped to top face {}", target.face_id),
    )?;
    ensure(
        target.document_id == build.document_id && target.revision_id == build.revision_id,
        "selection target is not stamped with the active document revision",
    )?;
    ensure(
        target.selection_id
            == SelectionTarget::face_selection_id(
                &build.document_id,
                build.revision_id,
                &target.node_id,
                target.face_id,
            ),
        "selection_id does not follow the documented sel:<doc>:<rev>:<node>:<face> format",
    )?;

    let missed = resolve_face_selection(
        &build,
        "node:document",
        [1000.0, 1000.0, 1000.0],
        [0.0, 0.0, -1.0],
    );
    ensure(missed.is_none(), "ray that misses the model must not resolve a selection")?;

    executor.set_selection_target(Some(target.clone()));
    let measure = executor.face_measure(Some(&target.selection_id), None)?;
    ensure(
        measure.contains("face_measure: ok"),
        "face_measure did not report success",
    )?;
    ensure(
        measure.contains(&format!("target_face_id: {}", target.face_id)),
        "face_measure report does not echo the targeted face id",
    )?;
    let measured_bundle = executor
        .active_evidence()
        .ok_or_else(|| "face_measure produced no evidence bundle".to_string())?;
    let measured_target = measured_bundle
        .target
        .as_ref()
        .ok_or_else(|| "face_measure evidence bundle has no target".to_string())?;
    ensure(
        measured_target.face_id == target.face_id
            && measured_target.selection_id == target.selection_id
            && measured_target.revision_id == target.revision_id,
        "face_measure evidence target does not match the selected face and revision",
    )?;
    let face_area = measure_value(&measured_bundle.measurements, "face_area")
        .ok_or_else(|| "face_measure evidence is missing face_area".to_string())?;
    ensure(
        (face_area - 800.0).abs() <= 1.0,
        format!(
            "picked render -Z face area {face_area} does not match width 40 x height 20 = 800"
        ),
    )?;

    let (shell_build, returned_target) =
        executor.face_shell(Some(&target.selection_id), None, 2.0)?;
    ensure(
        returned_target.face_id == target.face_id && returned_target.selection_id == target.selection_id,
        "face_shell resolved a different target than the active selection",
    )?;
    ensure(
        shell_build.revision_id == target.revision_id + 1,
        format!(
            "face_shell did not advance revision: expected {}, got {}",
            target.revision_id + 1,
            shell_build.revision_id
        ),
    )?;
    ensure(
        shell_build.verification.passed,
        format!(
            "shelled build failed verification: {}",
            shell_build.verification.summary()
        ),
    )?;
    let bundle = executor
        .active_evidence()
        .ok_or_else(|| "face_shell produced no evidence bundle".to_string())?;
    ensure(
        bundle.revision_id == shell_build.revision_id,
        "evidence bundle is not bound to the post-shell revision",
    )?;
    let evidence_target = bundle
        .target
        .as_ref()
        .ok_or_else(|| "face_shell evidence bundle has no target".to_string())?;
    ensure(
        evidence_target.face_id == target.face_id
            && evidence_target.selection_id == target.selection_id
            && evidence_target.revision_id == target.revision_id,
        "face_shell evidence target does not record the source face/revision",
    )?;
    let before_face_area = measure_value(&bundle.measurements, "before_face_area")
        .ok_or_else(|| "face_shell evidence is missing before_face_area".to_string())?;
    let before_volume = measure_value(&bundle.measurements, "before_volume")
        .ok_or_else(|| "face_shell evidence is missing before_volume".to_string())?;
    let after_volume = measure_value(&bundle.measurements, "after_volume")
        .ok_or_else(|| "face_shell evidence is missing after_volume".to_string())?;
    let after_area = measure_value(&bundle.measurements, "after_surface_area")
        .ok_or_else(|| "face_shell evidence is missing after_surface_area".to_string())?;
    ensure(
        (before_face_area - face_area).abs() <= 1.0,
        "before_face_area in shell evidence drifted from the measured face area",
    )?;
    ensure(
        after_volume > 0.0 && after_volume < before_volume * 0.9,
        format!("shelling did not hollow the solid: before={before_volume}, after={after_volume}"),
    )?;
    ensure(
        after_area > face_area,
        format!("shelled surface area {after_area} should exceed the single face area {face_area}"),
    )?;
    ensure(
        executor.selection_target().is_none(),
        "selection must be invalidated after a mutating face operation",
    )?;

    let stale = executor
        .face_measure(Some(&target.selection_id), None)
        .expect_err("reusing the pre-shell selection_id must fail closed");
    ensure(
        stale.contains("stale_selection"),
        format!("expected stale_selection after mutation, got: {stale}"),
    )?;

    Ok(SelectionOutcome {
        assertions: vec![
            "raycast_pick_maps_stable_face_id".to_string(),
            "multi_face_and_miss_rays_classified".to_string(),
            "selection_id_bound_to_document_revision".to_string(),
            "face_measure_evidence_records_target".to_string(),
            "face_shell_opens_selected_face_and_verifies".to_string(),
            "face_shell_evidence_records_before_after_measurements".to_string(),
            "selection_invalidated_after_mutation".to_string(),
        ],
        selection_id: Some(target.selection_id),
        face_id: Some(target.face_id),
        revision_id: Some(shell_build.revision_id),
        evidence_target_face_id: Some(evidence_target.face_id),
        evidence_target_revision: Some(evidence_target.revision_id),
        stale_rejections: 1,
        missing_rejections: 0,
    })
}

fn missing_selection() -> Result<SelectionOutcome, String> {
    let mut executor = HeadlessExecutor::new()?;
    let build = build_box(&mut executor)?;
    let before_revision = build.revision_id;

    let measure_err = executor
        .face_measure(None, None)
        .expect_err("face_measure without a selection must fail closed");
    ensure(
        measure_err.contains("missing_selection"),
        format!("expected missing_selection for face_measure, got: {measure_err}"),
    )?;
    let shell_err = executor
        .face_shell(None, None, 2.0)
        .expect_err("face_shell without a selection must fail closed");
    ensure(
        shell_err.contains("missing_selection"),
        format!("expected missing_selection for face_shell, got: {shell_err}"),
    )?;
    let current_revision = executor
        .last_build()
        .map(|item| item.revision_id)
        .unwrap_or(0);
    ensure(
        current_revision == before_revision,
        "rejected face operations must not advance the document revision",
    )?;

    Ok(SelectionOutcome {
        assertions: vec![
            "face_measure_rejects_missing_selection".to_string(),
            "face_shell_rejects_missing_selection".to_string(),
            "rejected_operations_leave_revision_unchanged".to_string(),
        ],
        revision_id: Some(current_revision),
        missing_rejections: 2,
        ..Default::default()
    })
}

fn stale_selection() -> Result<SelectionOutcome, String> {
    let mut executor = HeadlessExecutor::new()?;
    let build = build_box(&mut executor)?;
    let target = pick_face_from_top(&build)?;
    executor.set_selection_target(Some(target.clone()));

    let moved = executor.transform([5.0, 0.0, 0.0], [0.0, 0.0, 0.0])?;
    ensure(
        moved.revision_id == target.revision_id + 1,
        "transform did not advance the revision",
    )?;
    ensure(
        executor.selection_target().is_none(),
        "mutating tools must revoke the active selection",
    )?;

    let stale_without_selection = executor
        .face_shell(Some(&target.selection_id), None, 2.0)
        .expect_err("old selection_id without an active selection must fail");
    ensure(
        stale_without_selection.contains("stale_selection"),
        format!(
            "expected stale_selection for old selection_id, got: {stale_without_selection}"
        ),
    )?;

    executor.set_selection_target(Some(target.clone()));
    let stale_active = executor
        .face_measure(Some(&target.selection_id), None)
        .expect_err("old revision selection must fail even if still active");
    ensure(
        stale_active.contains("stale_selection"),
        format!("expected stale_selection for old revision, got: {stale_active}"),
    )?;
    let revision_before = executor
        .last_build()
        .map(|item| item.revision_id)
        .unwrap_or(0);
    let stale_shell = executor
        .face_shell(Some(&target.selection_id), None, 2.0)
        .expect_err("face_shell must reject stale revision selection");
    ensure(
        stale_shell.contains("stale_selection"),
        format!("expected stale_selection for face_shell, got: {stale_shell}"),
    )?;
    let revision_after = executor
        .last_build()
        .map(|item| item.revision_id)
        .unwrap_or(0);
    ensure(
        revision_before == revision_after,
        "stale selection rejection must not mutate the document",
    )?;

    let refreshed_build = executor
        .last_build()
        .cloned()
        .ok_or_else(|| "missing build after transform".to_string())?;
    let refreshed = pick_face_from_top(&refreshed_build)?;
    ensure(
        refreshed.revision_id == refreshed_build.revision_id && refreshed.selection_id != target.selection_id,
        "re-picking after a mutation must produce a new revision-scoped selection_id",
    )?;
    executor.set_selection_target(Some(refreshed.clone()));
    let mismatch = executor
        .face_measure(Some(&target.selection_id), None)
        .expect_err("mismatched old selection_id must fail");
    ensure(
        mismatch.contains("stale_selection"),
        format!("expected stale_selection for mismatched id, got: {mismatch}"),
    )?;
    let fresh_report = executor.face_measure(Some(&refreshed.selection_id), None)?;
    ensure(
        fresh_report.contains("face_measure: ok"),
        "fresh selection on the new revision should succeed",
    )?;
    let evidence = executor.active_evidence();
    let evidence_target_revision = evidence
        .as_ref()
        .and_then(|bundle| bundle.target.as_ref())
        .map(|item| item.revision_id);
    ensure(
        evidence_target_revision == Some(refreshed.revision_id),
        "fresh selection evidence target does not match the current revision",
    )?;

    Ok(SelectionOutcome {
        assertions: vec![
            "mutation_revokes_active_selection".to_string(),
            "old_selection_id_rejected_without_active_selection".to_string(),
            "old_revision_selection_rejected_even_when_active".to_string(),
            "stale_rejection_leaves_revision_unchanged".to_string(),
            "repick_generates_new_revision_scoped_selection_id".to_string(),
            "fresh_selection_succeeds_after_repick".to_string(),
        ],
        selection_id: Some(refreshed.selection_id),
        face_id: Some(refreshed.face_id),
        revision_id: Some(refreshed.revision_id),
        evidence_target_face_id: evidence
            .as_ref()
            .and_then(|bundle| bundle.target.as_ref())
            .map(|item| item.face_id),
        evidence_target_revision,
        stale_rejections: 4,
        missing_rejections: 0,
    })
}

fn face_id_fallback() -> Result<SelectionOutcome, String> {
    let mut executor = HeadlessExecutor::new()?;
    let build = build_box(&mut executor)?;
    let target = pick_face_from_top(&build)?;

    let report = executor.face_measure(None, Some(target.face_id))?;
    ensure(
        report.contains("face_measure: ok") && report.contains("target_face_id:"),
        "explicit face_id face_measure did not succeed",
    )?;
    let bad = executor
        .face_measure(None, Some(9999))
        .expect_err("out-of-range face_id must fail");
    ensure(
        bad.contains("out of range"),
        format!("expected out-of-range face error, got: {bad}"),
    )?;
    let (shell_build, shell_target) = executor.face_shell(None, Some(target.face_id), 2.0)?;
    ensure(
        shell_target.face_id == target.face_id && shell_build.verification.passed,
        "explicit face_id face_shell targeted the wrong face or failed verification",
    )?;
    let evidence = executor.active_evidence();
    let evidence_target_face_id = evidence
        .as_ref()
        .and_then(|bundle| bundle.target.as_ref())
        .map(|item| item.face_id);
    ensure(
        evidence_target_face_id == Some(target.face_id),
        "face_id fallback evidence did not record the targeted face",
    )?;

    Ok(SelectionOutcome {
        assertions: vec![
            "explicit_face_id_measure_supported".to_string(),
            "invalid_face_id_rejected".to_string(),
            "explicit_face_id_shell_records_target".to_string(),
        ],
        face_id: Some(target.face_id),
        revision_id: Some(shell_build.revision_id),
        evidence_target_face_id,
        evidence_target_revision: Some(target.revision_id),
        ..Default::default()
    })
}

fn scenario_defs() -> Vec<SelectionScenarioDef> {
    vec![
        SelectionScenarioDef {
            id: "pick_measure_shell",
            run: pick_measure_shell,
        },
        SelectionScenarioDef {
            id: "missing_selection",
            run: missing_selection,
        },
        SelectionScenarioDef {
            id: "stale_selection",
            run: stale_selection,
        },
        SelectionScenarioDef {
            id: "face_id_fallback",
            run: face_id_fallback,
        },
    ]
}

pub fn run_selection_suite() -> SelectionReport {
    let defs = scenario_defs();
    let mut scenarios = Vec::with_capacity(defs.len());
    let mut metrics = SelectionMetrics::default();
    for def in &defs {
        let report = match (def.run)() {
            Ok(outcome) => {
                metrics.passed += 1;
                metrics.stale_rejections += outcome.stale_rejections;
                metrics.missing_rejections += outcome.missing_rejections;
                SelectionScenarioReport {
                    id: def.id.to_string(),
                    passed: true,
                    assertions: outcome.assertions,
                    failure_category: None,
                    error: None,
                    selection_id: outcome.selection_id,
                    face_id: outcome.face_id,
                    revision_id: outcome.revision_id,
                    evidence_target_face_id: outcome.evidence_target_face_id,
                    evidence_target_revision: outcome.evidence_target_revision,
                }
            }
            Err(err) => {
                metrics.failed += 1;
                SelectionScenarioReport {
                    id: def.id.to_string(),
                    passed: false,
                    assertions: Vec::new(),
                    failure_category: Some("selection_failed".to_string()),
                    error: Some(err),
                    selection_id: None,
                    face_id: None,
                    revision_id: None,
                    evidence_target_face_id: None,
                    evidence_target_revision: None,
                }
            }
        };
        metrics.total += 1;
        scenarios.push(report);
    }
    SelectionReport {
        format: SELECTION_REPORT_FORMAT.to_string(),
        version: SELECTION_REPORT_VERSION,
        metrics,
        scenarios,
    }
}
