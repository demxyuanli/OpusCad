//! Parametric feature benchmark scenarios (chamfer, shell, wedge, pattern, mirror, sweep).

use serde_json::json;

use super::plans::{
    feature_edit_base, preload_box, recovery_chamfer_plan, recovery_mirror_plan,
    recovery_pattern_plan, recovery_shell_plan, recovery_sweep_plan, recovery_wedge_plan,
    scripted, step,
};
use crate::executor::ApprovalPolicy;
use crate::scenarios::Scenario;
use crate::verification::{
    verify_chamfer_edit_replay,
    verify_chamfer_feature,
    verify_chamfer_recovery,
    verify_mirror_edit_replay,
    verify_mirror_feature,
    verify_mirror_recovery,
    verify_named_feature_by_id,
    verify_pattern_edit_replay,
    verify_pattern_feature,
    verify_pattern_recovery,
    verify_shell_edit_replay,
    verify_shell_feature,
    verify_shell_recovery,
    verify_sweep_edit_replay,
    verify_sweep_feature,
    verify_sweep_recovery,
    verify_wedge_edit_replay,
    verify_wedge_feature,
    verify_wedge_recovery,
};

pub(super) fn feature_scenarios() -> Vec<Scenario> {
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
    ]
}
