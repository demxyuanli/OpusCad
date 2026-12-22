//! Extended benchmark scenarios covering parametric features, queries, viewport, and plugins.

use harness_agent::ToolExecutor;
use harness_cad::{CadKind, CadSpec};
use serde_json::json;

use crate::executor::{ApprovalPolicy, FaultSpec, FaultTarget, HeadlessExecutor};
use crate::provider::{RecoveryPlan, RecoveryStep, ScenarioProvider};
use crate::scenarios::Scenario;
use crate::verification::{
    verify_capture_front, verify_capture_iso, verify_capture_recovery,
    verify_chamfer_edit_replay, verify_chamfer_feature, verify_chamfer_recovery,
    verify_mirror_edit_replay, verify_mirror_feature, verify_mirror_recovery,
    verify_named_feature_by_id, verify_pattern_edit_replay, verify_pattern_feature,
    verify_pattern_recovery, verify_plugin_recovery, verify_plugin_tools,
    verify_query_inspection, verify_query_measure_recovery, verify_query_section_recovery,
    verify_query_topology_recovery, verify_shell_edit_replay, verify_shell_feature,
    verify_shell_recovery, verify_standard_view_recovery, verify_standard_views,
    verify_sweep_edit_replay, verify_sweep_feature, verify_sweep_recovery,
    verify_wedge_edit_replay, verify_wedge_feature, verify_wedge_recovery,
};

fn step(tool: &str, arguments: serde_json::Value) -> RecoveryStep {
    RecoveryStep::new(tool, arguments)
}

fn scripted(turns: Vec<Vec<RecoveryStep>>) -> ScenarioProvider {
    ScenarioProvider::Scripted(turns)
}

fn preload_box(executor: &mut HeadlessExecutor) -> Result<(), String> {
    let spec = CadSpec::for_kind(CadKind::Box);
    executor.build_cad(&spec).map(|_| ())
}

fn recovery(first: RecoveryStep, retry: RecoveryStep) -> ScenarioProvider {
    ScenarioProvider::Recovery(RecoveryPlan { first, retry })
}

fn recovery_chamfer_plan() -> ScenarioProvider {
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

fn recovery_shell_plan() -> ScenarioProvider {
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

fn recovery_wedge_plan() -> ScenarioProvider {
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

fn recovery_pattern_plan() -> ScenarioProvider {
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

fn recovery_mirror_plan() -> ScenarioProvider {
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

fn recovery_sweep_plan() -> ScenarioProvider {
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

fn recovery_query_plan(tool: &str, arguments: serde_json::Value) -> ScenarioProvider {
    recovery(step(tool, arguments.clone()), step(tool, arguments))
}

fn recovery_standard_view_plan() -> ScenarioProvider {
    recovery(
        step("viewport_set_standard_view", json!({ "view": "bad" })),
        step("viewport_set_standard_view", json!({ "view": "iso" })),
    )
}

fn recovery_capture_plan() -> ScenarioProvider {
    recovery(
        step("viewport_capture", json!({ "width": 320, "height": 240 })),
        step("viewport_capture", json!({ "width": 320, "height": 240 })),
    )
}

fn recovery_plugin_plan() -> ScenarioProvider {
    recovery(
        step("plugin_sum", json!({})),
        step("plugin_sum", json!({ "values": [2.0, 3.0, 4.0] })),
    )
}

fn query_scenario_script() -> Vec<Vec<RecoveryStep>> {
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

fn query_feature_script() -> Vec<Vec<RecoveryStep>> {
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

fn capture_script(view: &str, width: u32, height: u32) -> Vec<Vec<RecoveryStep>> {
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

fn feature_edit_base() -> Vec<RecoveryStep> {
    vec![
        step(
            "geometry_build_box",
            json!({ "width": 4.0, "depth": 3.0, "height": 2.0 }),
        ),
    ]
}

pub(crate) fn extended_scenarios() -> Vec<Scenario> {
    let mut chamfer = feature_edit_base();
    chamfer.push(step(
        "geometry_chamfer",
        json!({ "distance": 0.2, "edges": [0] }),
    ));
    let mut chamfer_edit = chamfer.clone();
    chamfer_edit.push(step(
        "feature_edit",
        json!({ "index": 2, "distance": 0.4, "edges": [0] }),
    ));
    let mut shell = feature_edit_base();
    shell.push(step(
        "geometry_shell",
        json!({ "thickness": 0.2, "opening_faces": [0] }),
    ));
    let mut shell_edit = shell.clone();
    shell_edit.push(step(
        "feature_edit",
        json!({ "index": 2, "thickness": 0.3, "opening_faces": [0] }),
    ));
    let mut pattern = feature_edit_base();
    pattern.push(step(
        "geometry_pattern",
        json!({ "count": 2, "translate": [5.0, 0.0, 0.0] }),
    ));
    let mut pattern_edit = pattern.clone();
    pattern_edit.push(step("feature_edit", json!({ "index": 2, "count": 3 })));
    let mut mirror = feature_edit_base();
    mirror.push(step(
        "geometry_mirror",
        json!({ "plane": "yz", "keep_original": false }),
    ));
    let mut mirror_edit = mirror.clone();
    mirror_edit.push(step(
        "feature_edit",
        json!({ "index": 2, "keep_original": true }),
    ));
    let mut sweep = feature_edit_base();
    sweep.push(step(
        "geometry_sweep",
        json!({ "steps": 2, "translate": [0.0, 0.0, 2.0] }),
    ));
    let mut sweep_edit = sweep.clone();
    sweep_edit.push(step("feature_edit", json!({ "index": 2, "steps": 3 })));
    let mut named = chamfer.clone();
    named.push(step(
        "feature_edit",
        json!({ "id": "F-002", "name": "Outer chamfer" }),
    ));

    vec![
        Scenario {
            id: "feature_chamfer",
            title: "Append a chamfer feature on a box edge",
            prompts: vec!["Chamfer edge 0"],
            provider: scripted(vec![chamfer]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_chamfer_feature,
        },
        Scenario {
            id: "feature_chamfer_edit",
            title: "Edit a chamfer distance and replay the feature history",
            prompts: vec!["Edit chamfer distance"],
            provider: scripted(vec![chamfer_edit]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_chamfer_edit_replay,
        },
        Scenario {
            id: "recovery_chamfer_edge",
            title: "Recover from an invalid chamfer edge index with a valid retry",
            prompts: vec!["Chamfer edge"],
            provider: recovery_chamfer_plan(),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: Some(preload_box),
            recovery: true,
            verify: verify_chamfer_recovery,
        },
        Scenario {
            id: "feature_shell",
            title: "Hollow a box with a shell feature opening one face",
            prompts: vec!["Shell face 0"],
            provider: scripted(vec![shell]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_shell_feature,
        },
        Scenario {
            id: "feature_shell_edit",
            title: "Edit shell thickness and replay the feature history",
            prompts: vec!["Edit shell thickness"],
            provider: scripted(vec![shell_edit]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_shell_edit_replay,
        },
        Scenario {
            id: "recovery_shell_face",
            title: "Recover from an invalid shell opening face with a valid retry",
            prompts: vec!["Shell face"],
            provider: recovery_shell_plan(),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: Some(preload_box),
            recovery: true,
            verify: verify_shell_recovery,
        },
        Scenario {
            id: "feature_wedge",
            title: "Build a right-angular wedge primitive",
            prompts: vec!["Build a wedge"],
            provider: scripted(vec![vec![step(
                "geometry_build_wedge",
                json!({ "dx": 4.0, "dy": 3.0, "dz": 2.0, "ltx": 2.0 }),
            )]]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_wedge_feature,
        },
        Scenario {
            id: "feature_wedge_edit",
            title: "Edit the wedge length parameter and replay the history",
            prompts: vec!["Edit wedge ltx"],
            provider: scripted(vec![vec![
                step(
                    "geometry_build_wedge",
                    json!({ "dx": 4.0, "dy": 3.0, "dz": 2.0, "ltx": 2.0 }),
                ),
                step("feature_edit", json!({ "index": 1, "ltx": 1.0 })),
            ]]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_wedge_edit_replay,
        },
        Scenario {
            id: "recovery_wedge_invalid",
            title: "Recover from an invalid wedge dimension with a valid retry",
            prompts: vec!["Build a wedge"],
            provider: recovery_wedge_plan(),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: true,
            verify: verify_wedge_recovery,
        },
        Scenario {
            id: "feature_pattern",
            title: "Pattern the active box along X with a fused copy",
            prompts: vec!["Pattern the box"],
            provider: scripted(vec![pattern]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_pattern_feature,
        },
        Scenario {
            id: "feature_pattern_edit",
            title: "Edit pattern count and replay the feature history",
            prompts: vec!["Edit pattern count"],
            provider: scripted(vec![pattern_edit]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_pattern_edit_replay,
        },
        Scenario {
            id: "recovery_pattern_count",
            title: "Recover from an invalid pattern count with a valid retry",
            prompts: vec!["Pattern the box"],
            provider: recovery_pattern_plan(),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: Some(preload_box),
            recovery: true,
            verify: verify_pattern_recovery,
        },
        Scenario {
            id: "feature_mirror",
            title: "Mirror the active box across the YZ plane",
            prompts: vec!["Mirror the box"],
            provider: scripted(vec![mirror]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_mirror_feature,
        },
        Scenario {
            id: "feature_mirror_edit",
            title: "Edit mirror keep_original and replay the feature history",
            prompts: vec!["Keep the original while mirroring"],
            provider: scripted(vec![mirror_edit]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_mirror_edit_replay,
        },
        Scenario {
            id: "recovery_mirror_plane",
            title: "Recover from an invalid mirror plane with a valid retry",
            prompts: vec!["Mirror the box"],
            provider: recovery_mirror_plan(),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: Some(preload_box),
            recovery: true,
            verify: verify_mirror_recovery,
        },
        Scenario {
            id: "feature_sweep",
            title: "Sweep a copy of the box upward along Z",
            prompts: vec!["Sweep the box"],
            provider: scripted(vec![sweep]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_sweep_feature,
        },
        Scenario {
            id: "feature_sweep_edit",
            title: "Edit sweep step count and replay the feature history",
            prompts: vec!["Edit sweep steps"],
            provider: scripted(vec![sweep_edit]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_sweep_edit_replay,
        },
        Scenario {
            id: "recovery_sweep_steps",
            title: "Recover from an invalid sweep step count with a valid retry",
            prompts: vec!["Sweep the box"],
            provider: recovery_sweep_plan(),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: Some(preload_box),
            recovery: true,
            verify: verify_sweep_recovery,
        },
        Scenario {
            id: "feature_named_edit_by_id",
            title: "Rename a chamfer feature by its stable feature id",
            prompts: vec!["Name feature F-002"],
            provider: scripted(vec![named]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_named_feature_by_id,
        },
        Scenario {
            id: "query_inspection_box",
            title: "Measure, inspect topology, and section a box without edits",
            prompts: vec!["Inspect the box"],
            provider: scripted(query_scenario_script()),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_query_inspection,
        },
        Scenario {
            id: "query_inspection_feature",
            title: "Run read-only queries on a chamfered solid",
            prompts: vec!["Inspect the chamfered box"],
            provider: scripted(query_feature_script()),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_query_inspection,
        },
        Scenario {
            id: "recovery_query_measure",
            title: "Recover from a transient measure query failure with a retry",
            prompts: vec!["Measure the model"],
            provider: recovery_query_plan("query_measure", json!({})),
            approval: ApprovalPolicy::ApproveAll,
            faults: vec![FaultSpec::once(
                FaultTarget::Measure,
                "kernel transient measure failure",
            )],
            preload: Some(preload_box),
            recovery: true,
            verify: verify_query_measure_recovery,
        },
        Scenario {
            id: "recovery_query_topology",
            title: "Recover from a transient topology query failure with a retry",
            prompts: vec!["List topology"],
            provider: recovery_query_plan("query_topology", json!({ "limit": 12 })),
            approval: ApprovalPolicy::ApproveAll,
            faults: vec![FaultSpec::once(
                FaultTarget::Topology,
                "kernel transient topology failure",
            )],
            preload: Some(preload_box),
            recovery: true,
            verify: verify_query_topology_recovery,
        },
        Scenario {
            id: "recovery_query_section",
            title: "Recover from an invalid section axis with a retry",
            prompts: vec!["Section the model"],
            provider: recovery(
                step("query_section", json!({ "axis": "q", "position": 1.0 })),
                step("query_section", json!({ "axis": "z", "position": 1.0 })),
            ),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: Some(preload_box),
            recovery: true,
            verify: verify_query_section_recovery,
        },
        Scenario {
            id: "viewport_standard_views",
            title: "Switch the camera through standard view presets",
            prompts: vec!["Set iso and front views"],
            provider: scripted(vec![vec![
                step(
                    "geometry_build_box",
                    json!({ "width": 4.0, "depth": 3.0, "height": 2.0 }),
                ),
                step("viewport_set_standard_view", json!({ "view": "iso" })),
                step("viewport_set_standard_view", json!({ "view": "front" })),
            ]]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_standard_views,
        },
        Scenario {
            id: "viewport_capture_iso",
            title: "Capture an isometric viewport image into the session history",
            prompts: vec!["Show and capture iso"],
            provider: scripted(capture_script("iso", 320, 240)),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_capture_iso,
        },
        Scenario {
            id: "viewport_capture_front",
            title: "Capture a front standard view into the session history",
            prompts: vec!["Show and capture front"],
            provider: scripted(capture_script("front", 160, 120)),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_capture_front,
        },
        Scenario {
            id: "recovery_standard_view",
            title: "Recover from an invalid standard view name with a retry",
            prompts: vec!["Set iso view"],
            provider: recovery_standard_view_plan(),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: true,
            verify: verify_standard_view_recovery,
        },
        Scenario {
            id: "recovery_capture",
            title: "Recover from a transient viewport capture failure with a retry",
            prompts: vec!["Capture the viewport"],
            provider: recovery_capture_plan(),
            approval: ApprovalPolicy::ApproveAll,
            faults: vec![FaultSpec::once(
                FaultTarget::Capture,
                "renderer transient capture failure",
            )],
            preload: Some(preload_box),
            recovery: true,
            verify: verify_capture_recovery,
        },
        Scenario {
            id: "plugin_tools",
            title: "Invoke schema-driven plugin tools from the agent loop",
            prompts: vec!["Run plugin tools"],
            provider: scripted(vec![vec![
                step("plugin_echo", json!({ "message": "hello" })),
                step("plugin_sum", json!({ "values": [1.0, 2.0, 3.0] })),
            ]]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_plugin_tools,
        },
        Scenario {
            id: "plugin_tools_second",
            title: "Invoke plugin tools with a second input payload",
            prompts: vec!["Run plugin tools again"],
            provider: scripted(vec![vec![
                step("plugin_echo", json!({ "message": "hello" })),
                step("plugin_sum", json!({ "values": [1.0, 2.0, 3.0] })),
            ]]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_plugin_tools,
        },
        Scenario {
            id: "recovery_plugin_args",
            title: "Recover from missing plugin arguments with a valid retry",
            prompts: vec!["Echo through plugin"],
            provider: recovery_plugin_plan(),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: true,
            verify: verify_plugin_recovery,
        },
    ]
}
