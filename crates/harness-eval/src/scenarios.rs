//! Built-in benchmark scenarios covering modeling, history, persistence, and recovery.

use harness_agent::{run_turn, HarnessSnapshot, ToolExecutor};
use harness_ai::{ChatMessage, ProviderConfig};
use harness_cad::{CadKind, CadSpec};
use serde_json::json;

use crate::executor::{ApprovalPolicy, FaultSpec, FaultTarget, HeadlessExecutor};
use crate::provider::{RecoveryPlan, RecoveryStep, ScenarioProvider};
use crate::report::{round3, BenchmarkReport, ScenarioResult, VisualTag};
use crate::advanced_sketch_scenarios::advanced_sketch_scenarios;
use crate::mcp_scenarios::mcp_scenarios;
use crate::parameter_scenarios::parameter_scenarios;
use crate::scenarios_ext::extended_scenarios;
use crate::session_archive::session_archive_scenarios;
use crate::sketch_scenarios::sketch_scenarios;
use crate::verification::{
    verify_boolean_cut, verify_denied_export_blocked, verify_export_step_roundtrip,
    verify_failed_edit_rollback, verify_failed_fillet_edit_rollback, verify_feature_edit_replay,
    verify_fillet_edit_replay, verify_fillet_feature, verify_geometry_transform,
    verify_import_project_replay, verify_legacy_project_v1_migration, verify_primitive_box,
    verify_project_save_load,
    verify_recovery_boolean_empty_cut, verify_recovery_fillet_fault,
    verify_recovery_injected_build_fault, verify_recovery_invalid_radius, verify_undo_redo_cycle,
};

const BENCHMARK_MAX_ITERATIONS: u32 = 6;

/// One runnable benchmark scenario.
pub struct Scenario {
    pub id: &'static str,
    pub title: &'static str,
    pub prompts: Vec<&'static str>,
    pub provider: ScenarioProvider,
    pub approval: ApprovalPolicy,
    pub faults: Vec<FaultSpec>,
    pub preload: Option<fn(&mut HeadlessExecutor) -> Result<(), String>>,
    pub recovery: bool,
    pub verify: fn(&ScenarioRun<'_>) -> Result<(), String>,
}

/// Read-only state handed to a scenario verification function.
pub struct ScenarioRun<'a> {
    pub executor: &'a HeadlessExecutor,
    pub snapshot: &'a HarnessSnapshot,
    pub history: &'a [ChatMessage],
    pub tool_calls: usize,
    pub tool_failures: usize,
    pub denied_calls: usize,
}

/// Run every built-in scenario and aggregate the results.
pub fn run_benchmark() -> BenchmarkReport {
    let scenarios = all_scenarios();
    let results: Vec<ScenarioResult> = scenarios.iter().map(run_scenario).collect();
    BenchmarkReport::from_results(results)
}

/// Run one scenario and capture its result and diagnostics.
pub fn run_scenario(scenario: &Scenario) -> ScenarioResult {
    match execute_scenario(scenario) {
        Ok(result) => result,
        Err(err) => ScenarioResult {
            id: scenario.id.to_string(),
            title: scenario.title.to_string(),
            passed: false,
            verification_passed: false,
            recovery: scenario.recovery,
            recovered: false,
            tool_calls: 0,
            tool_failures: 0,
            feature_count: 0,
            final_shape: String::new(),
            final_volume: 0.0,
            error: Some(err),
            visual: None,
        },
    }
}

fn benchmark_config() -> ProviderConfig {
    let mut config = ProviderConfig {
        max_iterations: BENCHMARK_MAX_ITERATIONS,
        confirm_risky_tools: true,
        ..ProviderConfig::default()
    };
    // Benchmark capture scenarios verify the image-injection path explicitly.
    config.egress.include_screenshots = true;
    config
}

fn execute_scenario(scenario: &Scenario) -> Result<ScenarioResult, String> {
    let mut executor = HeadlessExecutor::new()?;
    executor.set_approval_policy(scenario.approval);
    for fault in &scenario.faults {
        executor.push_fault(fault.clone());
    }
    if let Some(preload) = scenario.preload {
        preload(&mut executor)?;
    }
    let provider = scenario.provider.create();
    let config = benchmark_config();
    let mut snapshot = HarnessSnapshot::new();
    let mut history: Vec<ChatMessage> = Vec::new();
    let mut turn_error: Option<String> = None;
    for prompt in &scenario.prompts {
        if let Err(err) = run_turn(
            &mut snapshot,
            &mut history,
            &config,
            provider.as_ref(),
            prompt,
            &mut executor,
            &mut |_| {},
        ) {
            turn_error = Some(err);
            break;
        }
    }
    let model_failure = model_failure_message(&snapshot);
    let (tool_calls, tool_failures, denied_calls) = count_tools(&snapshot);
    let last_build = executor.last_build().cloned();
    let verification_passed = last_build
        .as_ref()
        .map(|build| build.verification.passed)
        .unwrap_or(false)
        && executor.verification_failures() == 0;
    let feature_count = executor.current_feature_count();
    let (final_shape, final_volume) = last_build
        .as_ref()
        .map(|build| (build.label.clone(), round3(build.volume)))
        .unwrap_or_else(|| (String::new(), 0.0));
    let verify_result = if let Some(err) = turn_error {
        Err(format!("run_turn failed: {err}"))
    } else if let Some(err) = model_failure {
        Err(err)
    } else {
        let run = ScenarioRun {
            executor: &executor,
            snapshot: &snapshot,
            history: &history,
            tool_calls,
            tool_failures,
            denied_calls,
        };
        (scenario.verify)(&run)
    };
    let (passed, error) = match verify_result {
        Ok(()) => (true, None),
        Err(err) => (false, Some(err)),
    };
    let visual = executor.capture_records().last().map(|record| VisualTag {
        render_mode: record.render_mode.clone(),
        reason: record.render_reason.clone(),
        width: record.width,
        height: record.height,
    });
    Ok(ScenarioResult {
        id: scenario.id.to_string(),
        title: scenario.title.to_string(),
        passed,
        verification_passed,
        recovery: scenario.recovery,
        recovered: scenario.recovery && passed,
        tool_calls,
        tool_failures,
        feature_count,
        final_shape,
        final_volume,
        error,
        visual,
    })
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

fn count_tools(snapshot: &HarnessSnapshot) -> (usize, usize, usize) {
    let mut calls = 0;
    let mut failures = 0;
    let mut denied = 0;
    for entry in &snapshot.timeline {
        if entry.kind != "tool" || entry.tool.is_empty() {
            continue;
        }
        calls += 1;
        match entry.status.as_str() {
            "error" => failures += 1,
            "denied" => {
                denied += 1;
                failures += 1;
            }
            _ => {}
        }
    }
    (calls, failures, denied)
}

fn preload_box(executor: &mut HeadlessExecutor) -> Result<(), String> {
    let spec = CadSpec::for_kind(CadKind::Box);
    executor.build_cad(&spec).map(|_| ())
}

fn preload_legacy_project_v1(executor: &mut HeadlessExecutor) -> Result<(), String> {
    let projects = executor.sandbox_root().join("projects");
    std::fs::create_dir_all(&projects)
        .map_err(|err| format!("failed to create projects directory: {err}"))?;
    let project = json!({
        "format": "3dexplorer-cad-project",
        "version": 1,
        "deflection": 0.05,
        "features": [
            {
                "op": "primitive",
                "spec": {
                    "kind": "box",
                    "width": 4.0,
                    "depth": 3.0,
                    "height": 2.0,
                    "radius": 1.0,
                    "top_radius": 0.5,
                    "major_radius": 1.6,
                    "minor_radius": 0.4,
                    "hole_radius": 0.5,
                    "deflection": 0.05
                }
            }
        ]
    });
    let text = serde_json::to_string_pretty(&project)
        .map_err(|err| format!("failed to encode legacy project: {err}"))?;
    std::fs::write(projects.join("legacy.3dxproj"), text)
        .map_err(|err| format!("failed to write legacy project: {err}"))
}

fn recovery_invalid_radius_plan() -> RecoveryPlan {
    RecoveryPlan {
        first: RecoveryStep::new(
            "geometry_build_cylinder",
            json!({ "radius": 0.0, "height": 3.0 }),
        ),
        retry: RecoveryStep::new(
            "geometry_build_cylinder",
            json!({ "radius": 1.0, "height": 3.0 }),
        ),
    }
}

fn recovery_build_fault_plan() -> RecoveryPlan {
    RecoveryPlan {
        first: RecoveryStep::new(
            "geometry_build_box",
            json!({ "width": 2.0, "depth": 2.0, "height": 2.0 }),
        ),
        retry: RecoveryStep::new(
            "geometry_build_box",
            json!({ "width": 2.0, "depth": 2.0, "height": 2.0 }),
        ),
    }
}

fn recovery_fillet_fault_plan() -> RecoveryPlan {
    RecoveryPlan {
        first: RecoveryStep::new(
            "geometry_fillet",
            json!({ "radius": 0.2, "edges": [0] }),
        ),
        retry: RecoveryStep::new(
            "geometry_fillet",
            json!({ "radius": 0.3, "edges": [0] }),
        ),
    }
}

fn recovery_boolean_plan() -> RecoveryPlan {
    RecoveryPlan {
        first: RecoveryStep::new(
            "geometry_boolean",
            json!({
                "operation": "cut",
                "operand_kind": "box",
                "width": 10.0,
                "depth": 10.0,
                "height": 10.0,
                "translate": [-3.0, -3.0, -3.0]
            }),
        ),
        retry: RecoveryStep::new(
            "geometry_boolean",
            json!({
                "operation": "cut",
                "operand_kind": "cylinder",
                "radius": 0.8,
                "height": 4.0,
                "translate": [2.0, 1.5, 0.0]
            }),
        ),
    }
}

/// All built-in benchmark scenarios.
pub fn all_scenarios() -> Vec<Scenario> {
    let box_prompt = "Create a box 4 x 3 x 2";
    let cut_prompt = "Cut a cylinder radius 0.8 height 4 offset 2 1.5 0";
    let fillet_prompt = "Fillet edge 0 radius 0.2";
    let mut scenarios = vec![
        Scenario {
            id: "primitive_box",
            title: "Build a box primitive from a natural language prompt",
            prompts: vec![box_prompt],
            provider: ScenarioProvider::Local,
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_primitive_box,
        },
        Scenario {
            id: "boolean_cut",
            title: "Cut a cylinder from the active box with a boolean feature",
            prompts: vec![box_prompt, cut_prompt],
            provider: ScenarioProvider::Local,
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_boolean_cut,
        },
        Scenario {
            id: "fillet_feature",
            title: "Append a fillet feature on a box edge and verify the blended solid",
            prompts: vec![box_prompt, fillet_prompt],
            provider: ScenarioProvider::Local,
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_fillet_feature,
        },
        Scenario {
            id: "fillet_edit_replay",
            title: "Edit a fillet feature radius and edge list then replay the history",
            prompts: vec![
                box_prompt,
                fillet_prompt,
                "Edit feature 2 radius 0.3 edges 0",
            ],
            provider: ScenarioProvider::Local,
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_fillet_edit_replay,
        },
        Scenario {
            id: "failed_fillet_edit_rollback",
            title: "Reject an invalid fillet radius edit without changing the document",
            prompts: vec![box_prompt, fillet_prompt, "Edit feature 2 radius 0"],
            provider: ScenarioProvider::Local,
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_failed_fillet_edit_rollback,
        },
        Scenario {
            id: "feature_edit_replay",
            title: "Edit an early feature and replay the downstream chain",
            prompts: vec![box_prompt, cut_prompt, "Edit feature 1 height 5"],
            provider: ScenarioProvider::Local,
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_feature_edit_replay,
        },
        Scenario {
            id: "failed_edit_rollback",
            title: "Reject an invalid feature edit without changing the document",
            prompts: vec![
                box_prompt,
                cut_prompt,
                "Edit feature 1 height 5",
                "Edit feature 2 radius 0",
            ],
            provider: ScenarioProvider::Local,
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_failed_edit_rollback,
        },
        Scenario {
            id: "project_save_load",
            title: "Save a feature history project and replay it after replacing the model",
            prompts: vec![
                box_prompt,
                cut_prompt,
                "Save project as bench",
                "Create a sphere radius 1",
                "Load project bench",
            ],
            provider: ScenarioProvider::Local,
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_project_save_load,
        },
        Scenario {
            id: "legacy_project_v1_migration",
            title: "Load a version 1 project and save it back with the version 4 schema",
            prompts: vec!["Load project legacy", "Save project as upgraded"],
            provider: ScenarioProvider::Local,
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: Some(preload_legacy_project_v1),
            recovery: false,
            verify: verify_legacy_project_v1_migration,
        },
        Scenario {
            id: "import_project_replay",
            title: "Save an imported STEP project and replay it after replacing the model",
            prompts: vec![
                box_prompt,
                "Export STEP as model",
                "Import exports/model.step",
                "Save project as imported",
                "Create a sphere radius 1",
                "Load project imported",
            ],
            provider: ScenarioProvider::Local,
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_import_project_replay,
        },
        Scenario {
            id: "export_step_roundtrip",
            title: "Export STEP into the sandbox and import it back as a verified shape",
            prompts: vec![box_prompt, "Export STEP as model", "Import exports/model.step"],
            provider: ScenarioProvider::Local,
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_export_step_roundtrip,
        },
        Scenario {
            id: "denied_export_blocked",
            title: "Denied approval prevents the export from running",
            prompts: vec![box_prompt, "Export STEP as model"],
            provider: ScenarioProvider::Local,
            approval: ApprovalPolicy::DenyAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_denied_export_blocked,
        },
        Scenario {
            id: "geometry_transform",
            title: "Translate and rotate the active model with transform features",
            prompts: vec![box_prompt, "Translate by 1 2 3", "Rotate 0 0 45"],
            provider: ScenarioProvider::Local,
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_geometry_transform,
        },
        Scenario {
            id: "undo_redo_cycle",
            title: "Undo the last feature and redo it back to the cut solid",
            prompts: vec![box_prompt, cut_prompt, "Undo", "Redo"],
            provider: ScenarioProvider::Local,
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_undo_redo_cycle,
        },
        Scenario {
            id: "recovery_invalid_radius",
            title: "Recover from an invalid radius error with a corrected retry",
            prompts: vec!["Build a cylinder"],
            provider: ScenarioProvider::Recovery(recovery_invalid_radius_plan()),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: true,
            verify: verify_recovery_invalid_radius,
        },
        Scenario {
            id: "recovery_injected_build_fault",
            title: "Recover from an injected kernel fault with a retry",
            prompts: vec!["Build a box"],
            provider: ScenarioProvider::Recovery(recovery_build_fault_plan()),
            approval: ApprovalPolicy::ApproveAll,
            faults: vec![FaultSpec::once(
                FaultTarget::Build,
                "kernel transient failure",
            )],
            preload: None,
            recovery: true,
            verify: verify_recovery_injected_build_fault,
        },
        Scenario {
            id: "recovery_fillet_fault",
            title: "Recover from an injected fillet fault with a corrected radius retry",
            prompts: vec!["Fillet edge 0"],
            provider: ScenarioProvider::Recovery(recovery_fillet_fault_plan()),
            approval: ApprovalPolicy::ApproveAll,
            faults: vec![FaultSpec::once(
                FaultTarget::Fillet,
                "kernel transient fillet failure",
            )],
            preload: Some(preload_box),
            recovery: true,
            verify: verify_recovery_fillet_fault,
        },
        Scenario {
            id: "recovery_boolean_empty_cut",
            title: "Recover from an empty boolean cut result with a corrected operand",
            prompts: vec!["Cut the active box"],
            provider: ScenarioProvider::Recovery(recovery_boolean_plan()),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: Some(preload_box),
            recovery: true,
            verify: verify_recovery_boolean_empty_cut,
        },
    ];
    scenarios.extend(extended_scenarios());
    scenarios.extend(parameter_scenarios());
    scenarios.extend(sketch_scenarios());
    scenarios.extend(advanced_sketch_scenarios());
    scenarios.extend(session_archive_scenarios());
    scenarios.extend(mcp_scenarios());
    scenarios
}
