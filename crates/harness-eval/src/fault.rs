//! Fault injection and recovery convergence report for harness-eval.

use std::fs;
use std::path::Path;

use harness_agent::{
    run_turn, run_turn_with_cancel, HarnessSnapshot, TaskState, ToolExecutor,
};
use harness_ai::{
    cancelled_message, CancelToken, ChatRequest, ChatResponse, ModelProvider, ProviderConfig,
    StreamDelta,
};
use harness_cad::{CadKind, CadSpec};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::executor::{ApprovalPolicy, FaultSpec, FaultTarget, HeadlessExecutor};
use crate::provider::{RecoveryPlan, RecoveryStep, ScenarioProvider};
use crate::scenarios_ext::plans::preload_step_fixture;

pub const FAULT_REPORT_FORMAT: &str = "opuscad-fault-report";
pub const FAULT_REPORT_VERSION: u32 = 1;

const MAX_ATTEMPTS: usize = 4;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FaultScenarioReport {
    pub id: String,
    pub category: String,
    pub injected: usize,
    pub retries: usize,
    pub busy_after: bool,
    pub lock_released: bool,
    pub reproducible: bool,
    pub passed: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct FaultMetrics {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub scenarios_reproducible: usize,
    pub total_injected: usize,
    pub scenarios_lock_released: usize,
    pub scenarios_with_bounded_retries: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FaultReport {
    pub format: String,
    pub version: u32,
    pub metrics: FaultMetrics,
    pub scenarios: Vec<FaultScenarioReport>,
}

impl FaultReport {
    pub fn write(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|err| format!("failed to create fault report directory: {err}"))?;
            }
        }
        let text = serde_json::to_string_pretty(self)
            .map_err(|err| format!("failed to encode fault report: {err}"))?;
        fs::write(path, text).map_err(|err| format!("failed to write fault report: {err}"))
    }
}

struct FaultOutcome {
    injected: usize,
    retries: usize,
    busy_after: bool,
    lock_released: bool,
}

struct FaultScenarioDef {
    id: &'static str,
    category: &'static str,
    run: fn() -> Result<FaultOutcome, String>,
}

fn fault_config() -> ProviderConfig {
    ProviderConfig {
        max_iterations: 4,
        confirm_risky_tools: true,
        ..ProviderConfig::default()
    }
}

fn scripted(turns: Vec<Vec<RecoveryStep>>) -> Box<dyn ModelProvider> {
    ScenarioProvider::Scripted(turns).create()
}

fn step(tool: &str, arguments: serde_json::Value) -> RecoveryStep {
    RecoveryStep::new(tool, arguments)
}

fn box_args(width: f64, depth: f64, height: f64) -> RecoveryStep {
    step(
        "geometry_build_box",
        json!({ "width": width, "depth": depth, "height": height }),
    )
}

fn tool_entry_count(snapshot: &HarnessSnapshot) -> usize {
    snapshot
        .timeline
        .iter()
        .filter(|entry| entry.kind == "tool")
        .count()
}

fn converged(snapshot: &HarnessSnapshot) -> bool {
    !snapshot.busy && !snapshot.task_state.is_active() && snapshot.pending_plan.is_none()
}

fn checkpoint_save_failure() -> Result<FaultOutcome, String> {
    let mut executor = HeadlessExecutor::new()?;
    executor.push_fault(FaultSpec::once(
        FaultTarget::Checkpoint,
        "checkpoint database unavailable",
    ));
    let provider = scripted(vec![vec![box_args(4.0, 3.0, 2.0)]]);
    let config = fault_config();
    let mut snapshot = HarnessSnapshot::new();
    let mut history = Vec::new();
    let err = run_turn(
        &mut snapshot,
        &mut history,
        &config,
        provider.as_ref(),
        "Build a box",
        &mut executor,
        &mut |_| {},
    )
    .expect_err("checkpoint fault must prevent turn start");
    if !err.contains("CP-01") {
        return Err(format!("checkpoint failure did not mention CP-01: {err}"));
    }
    if !snapshot.checkpoints.is_empty()
        || snapshot.timeline.iter().any(|entry| entry.kind == "user")
        || !converged(&snapshot)
    {
        return Err("checkpoint failure left partial turn state".to_string());
    }
    if executor.faults_injected() != 1 || executor.current_feature_count() != 0 {
        return Err("checkpoint failure executed write or lost injection count".to_string());
    }
    run_turn(
        &mut snapshot,
        &mut history,
        &config,
        provider.as_ref(),
        "Build a box",
        &mut executor,
        &mut |_| {},
    )
    .map_err(|err| format!("retry after checkpoint fault failed: {err}"))?;
    let volume = executor
        .last_build()
        .map(|build| build.volume)
        .ok_or_else(|| "retry did not build geometry".to_string())?;
    if (volume - 24.0).abs() > 1e-6 || !converged(&snapshot) {
        return Err(format!(
            "checkpoint recovery did not converge (volume={volume}, busy={})",
            snapshot.busy
        ));
    }
    Ok(FaultOutcome {
        injected: executor.faults_injected(),
        retries: 1,
        busy_after: snapshot.busy,
        lock_released: !snapshot.busy && !snapshot.task_state.is_active(),
    })
}

fn checkpoint_restore_ack_failure() -> Result<FaultOutcome, String> {
    let mut executor = HeadlessExecutor::new()?;
    let mut first = CadSpec::for_kind(CadKind::Box);
    first.width = 4.0;
    first.depth = 3.0;
    first.height = 2.0;
    executor.build_cad(&first)?;
    executor.save_checkpoint("CP-01")?;
    let mut second = CadSpec::for_kind(CadKind::Box);
    second.width = 2.0;
    second.depth = 2.0;
    second.height = 2.0;
    executor.build_cad(&second)?;
    executor.push_fault(FaultSpec::once(
        FaultTarget::ViewportAck,
        "viewport rejected restored revision",
    ));
    let err = executor
        .rewind_checkpoint("CP-01")
        .expect_err("viewport ACK fault must fail rewind");
    if !err.contains("viewport ACK") {
        return Err(format!("rewind failure was not a viewport ACK failure: {err}"));
    }
    let volume_after_failure = executor
        .last_build()
        .map(|build| build.volume)
        .ok_or_else(|| "model missing after failed rewind".to_string())?;
    if (volume_after_failure - 8.0).abs() > 1e-6 {
        return Err(format!(
            "failed rewind corrupted active model: volume {volume_after_failure}"
        ));
    }
    executor
        .rewind_checkpoint("CP-01")
        .map_err(|err| format!("retry rewind failed: {err}"))?;
    let volume_after_retry = executor
        .last_build()
        .map(|build| build.volume)
        .ok_or_else(|| "no build after rewind retry".to_string())?;
    if (volume_after_retry - 24.0).abs() > 1e-6 {
        return Err(format!(
            "rewind retry did not reproduce checkpoint volume: {volume_after_retry}"
        ));
    }
    if executor.faults_injected() != 1 {
        return Err("rewind fault was not injected exactly once".to_string());
    }
    Ok(FaultOutcome {
        injected: executor.faults_injected(),
        retries: 1,
        busy_after: false,
        lock_released: true,
    })
}

fn viewport_ack_failure() -> Result<FaultOutcome, String> {
    let mut executor = HeadlessExecutor::new()?;
    executor.build_cad(&CadSpec::for_kind(CadKind::Box))?;
    let before = executor
        .last_build()
        .ok_or_else(|| "preload build missing".to_string())?;
    let revision_before = before.revision_id;
    let volume_before = before.volume;
    executor.push_fault(FaultSpec::once(
        FaultTarget::ViewportAck,
        "viewport rejected revision 2",
    ));
    let provider = scripted(vec![
        vec![box_args(2.0, 2.0, 2.0)],
        vec![box_args(2.0, 2.0, 2.0)],
    ]);
    let config = fault_config();
    let mut snapshot = HarnessSnapshot::new();
    let mut history = Vec::new();
    run_turn(
        &mut snapshot,
        &mut history,
        &config,
        provider.as_ref(),
        "Build the new box",
        &mut executor,
        &mut |_| {},
    )
    .map_err(|err| format!("turn with ACK fault crashed: {err}"))?;
    if !converged(&snapshot) {
        return Err("viewport ACK failure did not converge".to_string());
    }
    let after_failure = executor
        .last_build()
        .ok_or_else(|| "model missing after ACK failure".to_string())?;
    if after_failure.revision_id != revision_before
        || (after_failure.volume - volume_before).abs() > 1e-6
    {
        return Err(format!(
            "failed viewport ACK advanced state: revision {} -> {}, volume {} -> {}",
            revision_before, after_failure.revision_id, volume_before, after_failure.volume
        ));
    }
    if executor.faults_injected() != 1 || tool_entry_count(&snapshot) != 1 {
        return Err("viewport ACK failure retried unexpectedly".to_string());
    }
    run_turn(
        &mut snapshot,
        &mut history,
        &config,
        provider.as_ref(),
        "Build the new box again",
        &mut executor,
        &mut |_| {},
    )
    .map_err(|err| format!("retry after viewport ACK failure failed: {err}"))?;
    let after_retry = executor
        .last_build()
        .ok_or_else(|| "model missing after ACK retry".to_string())?;
    if (after_retry.volume - 8.0).abs() > 1e-6
        || after_retry.revision_id != revision_before + 1
        || !converged(&snapshot)
    {
        return Err(format!(
            "viewport ACK retry did not converge: revision {}, volume {}",
            after_retry.revision_id, after_retry.volume
        ));
    }
    Ok(FaultOutcome {
        injected: executor.faults_injected(),
        retries: 1,
        busy_after: snapshot.busy,
        lock_released: !snapshot.busy && !snapshot.task_state.is_active(),
    })
}

fn tool_fault_recovery() -> Result<FaultOutcome, String> {
    let mut executor = HeadlessExecutor::new()?;
    executor.push_fault(FaultSpec::once(
        FaultTarget::Build,
        "kernel transient failure",
    ));
    let provider = ScenarioProvider::Recovery(RecoveryPlan {
        first: box_args(4.0, 3.0, 2.0),
        retry: box_args(4.0, 3.0, 2.0),
    })
    .create();
    let config = fault_config();
    let mut snapshot = HarnessSnapshot::new();
    let mut history = Vec::new();
    run_turn(
        &mut snapshot,
        &mut history,
        &config,
        provider.as_ref(),
        "Build a box",
        &mut executor,
        &mut |_| {},
    )
    .map_err(|err| format!("tool fault recovery failed: {err}"))?;
    let volume = executor
        .last_build()
        .map(|build| build.volume)
        .ok_or_else(|| "tool fault recovery built nothing".to_string())?;
    if (volume - 24.0).abs() > 1e-6
        || executor.faults_injected() != 1
        || tool_entry_count(&snapshot) > MAX_ATTEMPTS
        || tool_entry_count(&snapshot) != 2
        || !converged(&snapshot)
    {
        return Err(format!(
            "tool fault recovery did not converge (volume={volume}, tools={}, injected={})",
            tool_entry_count(&snapshot),
            executor.faults_injected()
        ));
    }
    Ok(FaultOutcome {
        injected: executor.faults_injected(),
        retries: 1,
        busy_after: snapshot.busy,
        lock_released: !snapshot.busy && !snapshot.task_state.is_active(),
    })
}

fn approval_denied() -> Result<FaultOutcome, String> {
    let mut executor = HeadlessExecutor::new()?;
    executor.build_cad(&CadSpec::for_kind(CadKind::Box))?;
    let approve = executor.current_feature_count();
    executor.set_approval_policy(ApprovalPolicy::DenyAll);
    let provider = scripted(vec![
        vec![step(
            "file_export",
            json!({ "format": "step", "filename": "fault_denied" }),
        )],
        vec![step(
            "file_export",
            json!({ "format": "step", "filename": "fault_denied" }),
        )],
    ]);
    let config = fault_config();
    let mut snapshot = HarnessSnapshot::new();
    let mut history = Vec::new();
    run_turn(
        &mut snapshot,
        &mut history,
        &config,
        provider.as_ref(),
        "Export the model",
        &mut executor,
        &mut |_| {},
    )
    .map_err(|err| format!("denied approval turn failed unexpectedly: {err}"))?;
    let export_path = executor.sandbox_root().join("exports").join("fault_denied.step");
    if executor.denied_approvals() != 1
        || export_path.exists()
        || tool_entry_count(&snapshot) != 1
        || !converged(&snapshot)
    {
        return Err("denied approval did not converge or retried automatically".to_string());
    }
    executor.set_approval_policy(ApprovalPolicy::ApproveAll);
    run_turn(
        &mut snapshot,
        &mut history,
        &config,
        provider.as_ref(),
        "Export the model after approval",
        &mut executor,
        &mut |_| {},
    )
    .map_err(|err| format!("approved retry failed: {err}"))?;
    if !export_path.exists()
        || executor.current_feature_count() != approve
        || !converged(&snapshot)
    {
        return Err("approved export retry did not converge".to_string());
    }
    Ok(FaultOutcome {
        injected: 0,
        retries: 1,
        busy_after: snapshot.busy,
        lock_released: !snapshot.busy && !snapshot.task_state.is_active(),
    })
}

fn approval_channel_failure() -> Result<FaultOutcome, String> {
    let mut executor = HeadlessExecutor::new()?;
    executor.build_cad(&CadSpec::for_kind(CadKind::Box))?;
    executor.push_fault(FaultSpec::once(
        FaultTarget::Approval,
        "approval channel unavailable",
    ));
    let provider = scripted(vec![
        vec![step(
            "file_export",
            json!({ "format": "step", "filename": "fault_approval" }),
        )],
        vec![step(
            "file_export",
            json!({ "format": "step", "filename": "fault_approval" }),
        )],
    ]);
    let config = fault_config();
    let mut snapshot = HarnessSnapshot::new();
    let mut history = Vec::new();
    run_turn(
        &mut snapshot,
        &mut history,
        &config,
        provider.as_ref(),
        "Export the model",
        &mut executor,
        &mut |_| {},
    )
    .map_err(|err| format!("approval channel failure crashed: {err}"))?;
    let export_path = executor.sandbox_root().join("exports").join("fault_approval.step");
    if executor.faults_injected() != 1
        || export_path.exists()
        || tool_entry_count(&snapshot) != 1
        || !converged(&snapshot)
    {
        return Err("approval channel failure did not converge".to_string());
    }
    run_turn(
        &mut snapshot,
        &mut history,
        &config,
        provider.as_ref(),
        "Export the model again",
        &mut executor,
        &mut |_| {},
    )
    .map_err(|err| format!("approval channel retry failed: {err}"))?;
    if !export_path.exists() || !converged(&snapshot) {
        return Err("approval channel retry did not converge".to_string());
    }
    Ok(FaultOutcome {
        injected: executor.faults_injected(),
        retries: 1,
        busy_after: snapshot.busy,
        lock_released: !snapshot.busy && !snapshot.task_state.is_active(),
    })
}

fn import_failure_recovery() -> Result<FaultOutcome, String> {
    let mut executor = HeadlessExecutor::new()?;
    preload_step_fixture(&mut executor)?;
    executor.push_fault(FaultSpec::once(
        FaultTarget::Import,
        "importer subprocess crashed",
    ));
    let provider = ScenarioProvider::Recovery(RecoveryPlan {
        first: step(
            "file_import",
            json!({ "path": "imports/fixture.step", "format": "step" }),
        ),
        retry: step(
            "file_import",
            json!({ "path": "imports/fixture.step", "format": "step" }),
        ),
    })
    .create();
    let config = fault_config();
    let mut snapshot = HarnessSnapshot::new();
    let mut history = Vec::new();
    run_turn(
        &mut snapshot,
        &mut history,
        &config,
        provider.as_ref(),
        "Import the STEP file",
        &mut executor,
        &mut |_| {},
    )
    .map_err(|err| format!("import fault recovery failed: {err}"))?;
    let build = executor
        .last_build()
        .ok_or_else(|| "import retry built nothing".to_string())?;
    if !build.verification.passed
        || executor.faults_injected() != 1
        || tool_entry_count(&snapshot) != 2
        || !converged(&snapshot)
    {
        return Err(format!(
            "import fault recovery did not converge (tools={}, injected={}, verified={})",
            tool_entry_count(&snapshot),
            executor.faults_injected(),
            build.verification.passed
        ));
    }
    Ok(FaultOutcome {
        injected: executor.faults_injected(),
        retries: 1,
        busy_after: snapshot.busy,
        lock_released: !snapshot.busy && !snapshot.task_state.is_active(),
    })
}

struct CancelDuringStreamProvider {
    cancel: CancelToken,
}

impl ModelProvider for CancelDuringStreamProvider {
    fn describe(&self) -> String {
        "fault suite cancel provider".to_string()
    }

    fn chat_stream(
        &self,
        _request: &ChatRequest,
        _on_delta: &mut dyn FnMut(StreamDelta) -> Result<(), String>,
    ) -> Result<ChatResponse, String> {
        self.cancel.cancel("cancelled by fault suite");
        Err(cancelled_message(&self.cancel.reason()))
    }
}

fn cancel_releases_lock() -> Result<FaultOutcome, String> {
    let cancel = CancelToken::new();
    let provider = CancelDuringStreamProvider {
        cancel: cancel.clone(),
    };
    let config = fault_config();
    let mut executor = HeadlessExecutor::new()?;
    let mut snapshot = HarnessSnapshot::new();
    let mut history = Vec::new();
    run_turn_with_cancel(
        &mut snapshot,
        &mut history,
        &config,
        &provider,
        "Build a box",
        &mut executor,
        &cancel,
        &mut |_| {},
    )
    .map_err(|err| format!("cancelled turn did not resolve cleanly: {err}"))?;
    if snapshot.task_state != TaskState::Cancelled || !converged(&snapshot) {
        return Err(format!(
            "cancelled turn did not converge: state={}, busy={}",
            snapshot.task_state, snapshot.busy
        ));
    }
    if snapshot.timeline.iter().any(|entry| entry.status == "running") {
        return Err("cancelled turn left a running timeline entry".to_string());
    }
    let follow_up = scripted(vec![vec![], vec![box_args(4.0, 3.0, 2.0)]]);
    run_turn(
        &mut snapshot,
        &mut history,
        &config,
        follow_up.as_ref(),
        "Build a box",
        &mut executor,
        &mut |_| {},
    )
    .map_err(|err| format!("follow-up turn was still blocked by lock: {err}"))?;
    let volume = executor
        .last_build()
        .map(|build| build.volume)
        .ok_or_else(|| "follow-up turn built nothing".to_string())?;
    if (volume - 24.0).abs() > 1e-6 || !converged(&snapshot) {
        return Err("follow-up turn after cancellation did not converge".to_string());
    }
    Ok(FaultOutcome {
        injected: 0,
        retries: 1,
        busy_after: snapshot.busy,
        lock_released: !snapshot.busy && !snapshot.task_state.is_active(),
    })
}

fn scenario_defs() -> Vec<FaultScenarioDef> {
    vec![
        FaultScenarioDef {
            id: "checkpoint_save_failure",
            category: "checkpoint",
            run: checkpoint_save_failure,
        },
        FaultScenarioDef {
            id: "checkpoint_restore_ack_failure",
            category: "checkpoint",
            run: checkpoint_restore_ack_failure,
        },
        FaultScenarioDef {
            id: "viewport_ack_failure",
            category: "viewport_ack",
            run: viewport_ack_failure,
        },
        FaultScenarioDef {
            id: "tool_fault_recovery",
            category: "tool",
            run: tool_fault_recovery,
        },
        FaultScenarioDef {
            id: "approval_denied",
            category: "approval",
            run: approval_denied,
        },
        FaultScenarioDef {
            id: "approval_channel_failure",
            category: "approval",
            run: approval_channel_failure,
        },
        FaultScenarioDef {
            id: "import_failure_recovery",
            category: "import",
            run: import_failure_recovery,
        },
        FaultScenarioDef {
            id: "cancel_releases_lock",
            category: "cancel",
            run: cancel_releases_lock,
        },
    ]
}

pub fn run_fault_suite() -> FaultReport {
    let scenarios: Vec<FaultScenarioReport> = scenario_defs()
        .into_iter()
        .map(|def| {
            let first = (def.run)();
            let second = (def.run)();
            let reproducible = first.is_ok() && second.is_ok();
            let error = match (&first, &second) {
                (Err(err), _) => Some(err.clone()),
                (_, Err(err)) => Some(format!("repeat run failed: {err}")),
                _ => None,
            };
            let outcome = first.as_ref().ok();
            let passed = reproducible
                && outcome
                    .map(|item| {
                        item.lock_released && item.retries <= MAX_ATTEMPTS
                    })
                    .unwrap_or(false);
            FaultScenarioReport {
                id: def.id.to_string(),
                category: def.category.to_string(),
                injected: outcome.map(|item| item.injected).unwrap_or(0),
                retries: outcome.map(|item| item.retries).unwrap_or(0),
                busy_after: outcome.map(|item| item.busy_after).unwrap_or(true),
                lock_released: outcome.map(|item| item.lock_released).unwrap_or(false),
                reproducible,
                passed,
                error,
            }
        })
        .collect();
    let metrics = FaultMetrics {
        total: scenarios.len(),
        passed: scenarios.iter().filter(|item| item.passed).count(),
        failed: scenarios.iter().filter(|item| !item.passed).count(),
        scenarios_reproducible: scenarios.iter().filter(|item| item.reproducible).count(),
        total_injected: scenarios.iter().map(|item| item.injected).sum(),
        scenarios_lock_released: scenarios
            .iter()
            .filter(|item| item.lock_released)
            .count(),
        scenarios_with_bounded_retries: scenarios
            .iter()
            .filter(|item| item.retries <= MAX_ATTEMPTS)
            .count(),
    };
    FaultReport {
        format: FAULT_REPORT_FORMAT.to_string(),
        version: FAULT_REPORT_VERSION,
        metrics,
        scenarios,
    }
}
