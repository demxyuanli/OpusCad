//! Trust-contract regressions: cancellation token, budgets, and wrap-up summaries.

use std::time::Duration;

use harness_ai::{
    CancelToken, ChatRequest, ChatResponse, ModelProvider, ProviderConfig, StreamDelta, ToolCall,
};
use harness_cad::{
    BooleanOp, BooleanOperand, CadBuild, CadSpec, DocumentHistory, ExportFormat, FeatureEdit,
    FeatureTarget, ImportFormat,
};

use crate::policy::{ApprovalDecision, ApprovalRequest};
use crate::runner::{run_turn_with_budget, run_turn_with_cancel, TurnBudget};
use crate::session::HarnessSnapshot;
use crate::task_state::TaskState;
use crate::tools::ToolExecutor;

const PROMPT: &str = "Create a box 4 x 3 x 2";

struct CancelDuringStreamProvider {
    cancel: CancelToken,
}

impl ModelProvider for CancelDuringStreamProvider {
    fn describe(&self) -> String {
        "cancel during stream".to_string()
    }

    fn chat_stream(
        &self,
        _request: &ChatRequest,
        on_delta: &mut dyn FnMut(StreamDelta) -> Result<(), String>,
    ) -> Result<ChatResponse, String> {
        let call = ToolCall {
            id: "call_1".to_string(),
            name: "geometry_build_box".to_string(),
            arguments: "{\"width\":4,\"depth\":3,\"height\":2}".to_string(),
            index: 0,
        };
        on_delta(StreamDelta::Text("Working on it".to_string()))?;
        on_delta(StreamDelta::ToolCall {
            index: 0,
            id: Some(call.id.clone()),
            name: Some(call.name.clone()),
            arguments: Some(call.arguments.clone()),
        })?;
        self.cancel.cancel("user pressed stop");
        Ok(ChatResponse {
            content: "Working on it".to_string(),
            tool_calls: vec![call],
            finish_reason: Some("tool_calls".to_string()),
            ..Default::default()
        })
    }
}

struct TwoCallProvider;

impl ModelProvider for TwoCallProvider {
    fn describe(&self) -> String {
        "two call provider".to_string()
    }

    fn chat_stream(
        &self,
        request: &ChatRequest,
        on_delta: &mut dyn FnMut(StreamDelta) -> Result<(), String>,
    ) -> Result<ChatResponse, String> {
        let has_tool_result = request.messages.iter().any(|message| {
            matches!(message, harness_ai::ChatMessage::Tool { .. })
        });
        if has_tool_result {
            return Ok(ChatResponse {
                content: "Done.".to_string(),
                finish_reason: Some("stop".to_string()),
                ..Default::default()
            });
        }
        let calls = vec![
            ToolCall {
                id: "call_1".to_string(),
                name: "geometry_build_box".to_string(),
                arguments: "{\"width\":4,\"depth\":3,\"height\":2}".to_string(),
                index: 0,
            },
            ToolCall {
                id: "call_2".to_string(),
                name: "geometry_build_cylinder".to_string(),
                arguments: "{\"radius\":1,\"height\":3}".to_string(),
                index: 1,
            },
        ];
        on_delta(StreamDelta::ToolCall {
            index: 0,
            id: Some(calls[0].id.clone()),
            name: Some(calls[0].name.clone()),
            arguments: Some(calls[0].arguments.clone()),
        })?;
        on_delta(StreamDelta::ToolCall {
            index: 1,
            id: Some(calls[1].id.clone()),
            name: Some(calls[1].name.clone()),
            arguments: Some(calls[1].arguments.clone()),
        })?;
        Ok(ChatResponse {
            tool_calls: calls,
            finish_reason: Some("tool_calls".to_string()),
            ..Default::default()
        })
    }
}

struct CancelOnApprovalProvider;

impl ModelProvider for CancelOnApprovalProvider {
    fn describe(&self) -> String {
        "cancel on approval provider".to_string()
    }

    fn chat_stream(
        &self,
        _request: &ChatRequest,
        on_delta: &mut dyn FnMut(StreamDelta) -> Result<(), String>,
    ) -> Result<ChatResponse, String> {
        let call = ToolCall {
            id: "call_1".to_string(),
            name: "file_export".to_string(),
            arguments: "{\"format\":\"step\",\"filename\":\"model\"}".to_string(),
            index: 0,
        };
        on_delta(StreamDelta::ToolCall {
            index: 0,
            id: Some(call.id.clone()),
            name: Some(call.name.clone()),
            arguments: Some(call.arguments.clone()),
        })?;
        Ok(ChatResponse {
            tool_calls: vec![call],
            finish_reason: Some("tool_calls".to_string()),
            ..Default::default()
        })
    }
}

struct CancelExecutor {
    cancel: CancelToken,
    calls: usize,
    cancel_on_approval: bool,
    export_calls: usize,
}

impl CancelExecutor {
    fn new(cancel: CancelToken) -> Self {
        Self {
            cancel,
            calls: 0,
            cancel_on_approval: false,
            export_calls: 0,
        }
    }

    fn unexpected(&mut self) -> String {
        self.calls += 1;
        "unexpected write reached executor".to_string()
    }
}

impl ToolExecutor for CancelExecutor {
    fn build_cad(&mut self, _spec: &CadSpec) -> Result<CadBuild, String> {
        self.calls += 1;
        self.cancel.cancel("cancelled during tool execution");
        Err("interrupted while executing".to_string())
    }
    fn set_display_mode(&mut self, _mode: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn reset_camera(&mut self) -> Result<String, String> {
        Ok(String::new())
    }
    fn load_example(&mut self, _scene: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn boolean(&mut self, _op: BooleanOp, _operand: &BooleanOperand) -> Result<CadBuild, String> {
        Err(self.unexpected())
    }
    fn transform(&mut self, _t: [f64; 3], _r: [f64; 3]) -> Result<CadBuild, String> {
        Err(self.unexpected())
    }
    fn fillet(&mut self, _radius: f64, _edges: &[usize]) -> Result<CadBuild, String> {
        Err(self.unexpected())
    }
    fn export_file(
        &mut self,
        _format: ExportFormat,
        _filename: &str,
        _deflection: f64,
    ) -> Result<String, String> {
        self.export_calls += 1;
        Err("export must not run after cancellation".to_string())
    }
    fn import_file(
        &mut self,
        _path: &str,
        _format: Option<ImportFormat>,
        _deflection: f64,
    ) -> Result<CadBuild, String> {
        Err(self.unexpected())
    }
    fn history(&self) -> Result<DocumentHistory, String> {
        Ok(DocumentHistory::default())
    }
    fn undo(&mut self) -> Result<CadBuild, String> {
        Err(self.unexpected())
    }
    fn redo(&mut self) -> Result<CadBuild, String> {
        Err(self.unexpected())
    }
    fn edit_feature(
        &mut self,
        _target: &FeatureTarget,
        _edit: &FeatureEdit,
    ) -> Result<(usize, CadBuild), String> {
        Err(self.unexpected())
    }
    fn save_project(&mut self, _filename: &str) -> Result<String, String> {
        Err(self.unexpected())
    }
    fn load_project(&mut self, _filename: &str) -> Result<CadBuild, String> {
        Err(self.unexpected())
    }
    fn request_approval(&mut self, _request: &ApprovalRequest) -> Result<ApprovalDecision, String> {
        if self.cancel_on_approval {
            self.cancel.cancel("cancelled while awaiting approval");
            return Ok(ApprovalDecision::deny("cancelled while awaiting approval"));
        }
        Ok(ApprovalDecision::Approved)
    }
    fn save_checkpoint(&mut self, _id: &str) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn cancel_during_stream_stops_before_tools_and_writes_summary() {
    let cancel = CancelToken::new();
    let provider = CancelDuringStreamProvider {
        cancel: cancel.clone(),
    };
    let mut executor = CancelExecutor::new(cancel.clone());
    let config = ProviderConfig::default();
    let mut snapshot = HarnessSnapshot::new();
    let mut history = Vec::new();
    run_turn_with_cancel(
        &mut snapshot,
        &mut history,
        &config,
        &provider,
        PROMPT,
        &mut executor,
        &cancel,
        &mut |_| {},
    )
    .expect("cancelled turn resolves cleanly");

    assert_eq!(executor.calls, 0);
    assert!(!snapshot.busy);
    assert_eq!(snapshot.task_state, TaskState::Cancelled);
    assert!(snapshot.pending_plan.is_none());
    assert!(snapshot
        .timeline
        .iter()
        .any(|entry| entry.kind == "assistant"
            && entry.status == "cancelled"
            && entry.body.contains("user pressed stop")
            && entry.body.contains("Completed tools: 0")));
    assert!(snapshot
        .timeline
        .iter()
        .any(|entry| entry.kind == "plan" && entry.status == "cancelled"));
    assert!(snapshot
        .timeline
        .iter()
        .any(|entry| entry.kind == "tool" && entry.status == "cancelled"));
    assert!(history
        .last()
        .map(|message| matches!(message, harness_ai::ChatMessage::Assistant { .. }))
        .unwrap_or(false));
    assert_eq!(
        snapshot
            .timeline
            .iter()
            .filter(|entry| entry.kind == "tool" && entry.status == "done")
            .count(),
        0
    );
}

#[test]
fn cancel_during_tool_execution_skips_remaining_calls() {
    let cancel = CancelToken::new();
    let provider = TwoCallProvider;
    let mut executor = CancelExecutor::new(cancel.clone());
    let config = ProviderConfig::default();
    let mut snapshot = HarnessSnapshot::new();
    let mut history = Vec::new();
    run_turn_with_cancel(
        &mut snapshot,
        &mut history,
        &config,
        &provider,
        PROMPT,
        &mut executor,
        &cancel,
        &mut |_| {},
    )
    .expect("cancelled turn resolves cleanly");

    assert_eq!(executor.calls, 1);
    assert_eq!(snapshot.task_state, TaskState::Cancelled);
    assert!(!snapshot.busy);
    let tools: Vec<&crate::session::TimelineEntry> = snapshot
        .timeline
        .iter()
        .filter(|entry| entry.kind == "tool")
        .collect();
    assert_eq!(tools.len(), 2);
    assert_eq!(tools[0].status, "cancelled");
    assert_eq!(tools[0].meta, "cancelled");
    assert_eq!(tools[1].status, "skipped");
    assert_eq!(tools[1].meta, "cancelled");
    assert!(snapshot
        .timeline
        .iter()
        .any(|entry| entry.kind == "assistant"
            && entry.status == "cancelled"
            && entry.body.contains("cancelled during tool execution")));
}

#[test]
fn cancel_while_awaiting_approval_never_executes_tool() {
    let cancel = CancelToken::new();
    let provider = CancelOnApprovalProvider;
    let mut executor = CancelExecutor::new(cancel.clone());
    executor.cancel_on_approval = true;
    let config = ProviderConfig {
        confirm_risky_tools: true,
        ..ProviderConfig::default()
    };
    let mut snapshot = HarnessSnapshot::new();
    let mut history = Vec::new();
    run_turn_with_cancel(
        &mut snapshot,
        &mut history,
        &config,
        &provider,
        PROMPT,
        &mut executor,
        &cancel,
        &mut |_| {},
    )
    .expect("cancelled turn resolves cleanly");

    assert_eq!(executor.export_calls, 0);
    assert_eq!(snapshot.task_state, TaskState::Cancelled);
    assert!(!snapshot.busy);
    let tool = snapshot
        .timeline
        .iter()
        .find(|entry| entry.kind == "tool")
        .expect("tool timeline entry exists");
    assert_eq!(tool.status, "cancelled");
    assert_eq!(tool.meta, "cancelled");
    assert_eq!(tool.output, "Cancelled while awaiting approval.");
    assert_eq!(tool.approval_id, 0);
    assert!(snapshot
        .timeline
        .iter()
        .any(|entry| entry.kind == "assistant"
            && entry.status == "cancelled"
            && entry.body.contains("cancelled while awaiting approval")));
}

#[test]
fn exhausted_turn_budget_converges_to_cancelled_with_summary() {
    let cancel = CancelToken::new();
    let provider = TwoCallProvider;
    let mut executor = CancelExecutor::new(cancel.clone());
    let config = ProviderConfig::default();
    let mut snapshot = HarnessSnapshot::new();
    let mut history = Vec::new();
    let budget = TurnBudget {
        turn_timeout: Duration::from_millis(0),
        step_timeout: Duration::from_secs(1),
    };
    run_turn_with_budget(
        &mut snapshot,
        &mut history,
        &config,
        &provider,
        PROMPT,
        &mut executor,
        &cancel,
        budget,
        &mut |_| {},
    )
    .expect("budget timeout converges cleanly");

    assert_eq!(executor.calls, 0);
    assert_eq!(snapshot.task_state, TaskState::Cancelled);
    assert!(!snapshot.busy);
    assert!(snapshot
        .timeline
        .iter()
        .any(|entry| entry.kind == "assistant"
            && entry.status == "cancelled"
            && entry.body.contains("turn timeout budget exceeded")));
}

#[test]
fn pre_cancelled_token_rejects_turn_before_checkpoint_or_history() {
    let cancel = CancelToken::new();
    cancel.cancel("already stopped");
    let provider = TwoCallProvider;
    let mut executor = CancelExecutor::new(cancel.clone());
    let config = ProviderConfig::default();
    let mut snapshot = HarnessSnapshot::new();
    let mut history = Vec::new();
    let calls_before = snapshot.timeline.len();
    let result = run_turn_with_cancel(
        &mut snapshot,
        &mut history,
        &config,
        &provider,
        PROMPT,
        &mut executor,
        &cancel,
        &mut |_| {},
    );
    let err = result.expect_err("pre-cancelled turn is rejected");
    assert!(err.contains("cancelled: already stopped"));
    assert_eq!(executor.calls, 0);
    assert_eq!(snapshot.prompt_count, 0);
    assert_eq!(snapshot.timeline.len(), calls_before);
    assert!(history.is_empty());
    assert!(!snapshot.busy);
}
