//! Shared scripted and recovery plans for extended benchmark scenarios.

use harness_agent::ToolExecutor;
use harness_cad::{CadKind, CadSpec};
use serde_json::json;

use crate::executor::HeadlessExecutor;
use crate::provider::{RecoveryPlan, RecoveryStep, ScenarioProvider};

pub(super) fn step(tool: &str, arguments: serde_json::Value) -> RecoveryStep {
    RecoveryStep::new(tool, arguments)
}

pub(super) fn scripted(turns: Vec<Vec<RecoveryStep>>) -> ScenarioProvider {
    ScenarioProvider::Scripted(turns)
}

pub(super) fn preload_box(executor: &mut HeadlessExecutor) -> Result<(), String> {
    let spec = CadSpec::for_kind(CadKind::Box);
    executor.build_cad(&spec).map(|_| ())
}

pub(super) fn preload_step_fixture(executor: &mut HeadlessExecutor) -> Result<(), String> {
    let target = executor.sandbox_root().join("imports").join("fixture.step");
    let fixture =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/occ/ATU01038.step");
    let usable = match std::fs::read(&fixture) {
        Ok(bytes) => {
            bytes.len() > 1024
                && !bytes.starts_with(b"version https://git-lfs.github.com/spec/v1")
        }
        Err(_) => false,
    };
    if usable {
        std::fs::copy(&fixture, &target)
            .map_err(|err| format!("failed to stage STEP fixture: {err}"))?;
        return Ok(());
    }
    let spec = CadSpec::for_kind(CadKind::Box);
    let build = harness_cad::build(&spec)?;
    harness_cad::export_shape(
        &build.shape,
        harness_cad::ExportFormat::Step,
        &target,
        0.05,
        "external",
    )
    .map(|_| ())
}

pub(super) fn recovery(first: RecoveryStep, retry: RecoveryStep) -> ScenarioProvider {
    ScenarioProvider::Recovery(RecoveryPlan { first, retry })
}

pub(super) fn recovery_chamfer_plan() -> ScenarioProvider {
    recovery(
        step(
            "geometry_chamfer",
            json!({ "distance": 0.2, "edges": [999] }),
        ),
        step(
            "geometry_chamfer",
            json!({ "distance": 0.2, "edges": [0] }),
        ),
    )
}

pub(super) fn recovery_shell_plan() -> ScenarioProvider {
    recovery(
        step(
            "geometry_shell",
            json!({ "thickness": 0.2, "opening_faces": [999] }),
        ),
        step(
            "geometry_shell",
            json!({ "thickness": 0.2, "opening_faces": [0] }),
        ),
    )
}

pub(super) fn recovery_wedge_plan() -> ScenarioProvider {
    recovery(
        step(
            "geometry_build_wedge",
            json!({ "dx": 0.0, "dy": 3.0, "dz": 2.0, "ltx": 2.0 }),
        ),
        step(
            "geometry_build_wedge",
            json!({ "dx": 4.0, "dy": 3.0, "dz": 2.0, "ltx": 2.0 }),
        ),
    )
}

pub(super) fn recovery_pattern_plan() -> ScenarioProvider {
    recovery(
        step(
            "geometry_pattern",
            json!({ "count": 1, "translate": [5.0, 0.0, 0.0] }),
        ),
        step(
            "geometry_pattern",
            json!({ "count": 2, "translate": [5.0, 0.0, 0.0] }),
        ),
    )
}

pub(super) fn recovery_mirror_plan() -> ScenarioProvider {
    recovery(
        step(
            "geometry_mirror",
            json!({ "plane": "bad", "keep_original": false }),
        ),
        step(
            "geometry_mirror",
            json!({ "plane": "yz", "keep_original": false }),
        ),
    )
}

pub(super) fn recovery_sweep_plan() -> ScenarioProvider {
    recovery(
        step(
            "geometry_sweep",
            json!({ "steps": 1, "translate": [0.0, 0.0, 2.0] }),
        ),
        step(
            "geometry_sweep",
            json!({ "steps": 2, "translate": [0.0, 0.0, 2.0] }),
        ),
    )
}

pub(super) fn recovery_query_plan(tool: &str, arguments: serde_json::Value) -> ScenarioProvider {
    recovery(step(tool, arguments.clone()), step(tool, arguments))
}

pub(super) fn recovery_standard_view_plan() -> ScenarioProvider {
    recovery(
        step("viewport_set_standard_view", json!({ "view": "bad" })),
        step("viewport_set_standard_view", json!({ "view": "iso" })),
    )
}

pub(super) fn recovery_capture_plan() -> ScenarioProvider {
    recovery(
        step("viewport_capture", json!({ "width": 320, "height": 240 })),
        step("viewport_capture", json!({ "width": 320, "height": 240 })),
    )
}

pub(super) fn recovery_plugin_plan() -> ScenarioProvider {
    recovery(
        step("plugin_sum", json!({})),
        step("plugin_sum", json!({ "values": [2.0, 3.0, 4.0] })),
    )
}

pub(super) fn query_scenario_script() -> Vec<Vec<RecoveryStep>> {
    vec![vec![
        step(
            "geometry_build_box",
            json!({ "width": 4.0, "depth": 3.0, "height": 2.0 }),
        ),
        step("query_measure", json!({})),
        step("query_topology", json!({ "limit": 16 })),
        step("query_section", json!({ "axis": "z", "position": 1.0 })),
    ]]
}

pub(super) fn query_feature_script() -> Vec<Vec<RecoveryStep>> {
    vec![vec![
        step(
            "geometry_build_box",
            json!({ "width": 4.0, "depth": 3.0, "height": 2.0 }),
        ),
        step(
            "geometry_chamfer",
            json!({ "distance": 0.2, "edges": [0] }),
        ),
        step("query_measure", json!({})),
        step("query_topology", json!({ "limit": 16 })),
        step("query_section", json!({ "axis": "z", "position": 1.0 })),
    ]]
}

pub(super) fn capture_script(view: &str, width: u32, height: u32) -> Vec<Vec<RecoveryStep>> {
    vec![vec![
        step(
            "geometry_build_box",
            json!({ "width": 4.0, "depth": 3.0, "height": 2.0 }),
        ),
        step("viewport_set_standard_view", json!({ "view": view })),
        step(
            "viewport_capture",
            json!({ "width": width, "height": height }),
        ),
    ]]
}

pub(super) fn feature_edit_base() -> Vec<RecoveryStep> {
    vec![
        step(
            "geometry_build_box",
            json!({ "width": 4.0, "depth": 3.0, "height": 2.0 }),
        ),
    ]
}