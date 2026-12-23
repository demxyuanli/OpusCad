//! Trust-contract regressions: read-only mode boundaries and checkpoint fail-closed.

use std::sync::atomic::{AtomicUsize, Ordering};

use harness_ai::{
    ChatRequest, ChatResponse, ModelProvider, ProviderConfig, StreamDelta, ToolCall,
};
use harness_cad::{
    BooleanOp, BooleanOperand, CadBuild, CadSpec, DocumentHistory, ExportFormat, FeatureEdit,
    FeatureTarget, ImportFormat,
};

use crate::mode::{mode_denies_tool, read_only_mode_switch_hint, AgentMode};
use crate::policy::{ApprovalDecision, ApprovalRequest};
use crate::runner::run_turn;
use crate::session::HarnessSnapshot;
use crate::tools::ToolExecutor;

const WRITE_PROMPT: &str = "Create a box 4 x 3 x 2";
const WRITE_TOOL: &str = "geometry_build_box";
const WRITE_ARGS: &str = "{\"width\":4,\"depth\":3,\"height\":2}";

struct RecordingExecutor {
    writes: usize,
    checkpoint_error: Option<&'static str>,
}

impl RecordingExecutor {
    fn new() -> Self {
        Self {
            writes: 0,
            checkpoint_error: None,
        }
    }

    fn unexpected(&mut self) -> String {
        self.writes += 1;
        "write tool reached the executor".to_string()
    }
}

impl ToolExecutor for RecordingExecutor {
    fn build_cad(&mut self, _spec: &CadSpec) -> Result<CadBuild, String> {
        Err(self.unexpected())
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
        Err(self.unexpected())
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
        Ok(ApprovalDecision::Approved)
    }
    fn save_checkpoint(&mut self, id: &str) -> Result<(), String> {
        match self.checkpoint_error {
            Some(err) => Err(format!("checkpoint '{id}' save failed: {err}")),
            None => Ok(()),
        }
    }
}

struct WriteCallProvider {
    calls: AtomicUsize,
    arguments: String,
}

impl ModelProvider for WriteCallProvider {
    fn describe(&self) -> String {
        "scripted provider".to_string()
    }

    fn chat_stream(
        &self,
        _request: &ChatRequest,
        on_delta: &mut dyn FnMut(StreamDelta) -> Result<(), String>,
    ) -> Result<ChatResponse, String> {
        let call_count = self.calls.fetch_add(1, Ordering::SeqCst);
        if call_count > 0 {
            return Ok(ChatResponse {
                content: "Done.".to_string(),
                finish_reason: Some("stop".to_string()),
                ..Default::default()
            });
        }
        let call = ToolCall {
            id: "call_1".to_string(),
            name: WRITE_TOOL.to_string(),
            arguments: self.arguments.clone(),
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

fn run(mode: AgentMode, prompt: &str) -> (HarnessSnapshot, usize) {
    run_with(mode, prompt, WRITE_ARGS)
}

fn run_with(mode: AgentMode, prompt: &str, arguments: &str) -> (HarnessSnapshot, usize) {
    let mut snapshot = HarnessSnapshot::new();
    snapshot.mode = mode;
    let mut history = Vec::new();
    let config = ProviderConfig::default();
    let provider = WriteCallProvider {
        calls: AtomicUsize::new(0),
        arguments: arguments.to_string(),
    };
    let mut executor = RecordingExecutor::new();
    run_turn(
        &mut snapshot,
        &mut history,
        &config,
        &provider,
        prompt,
        &mut executor,
        &mut |_: &HarnessSnapshot| {},
    )
    .expect("run_turn should complete");
    (snapshot, executor.writes)
}

#[test]
fn ask_mode_blocks_write_tools_and_stays_ask() {
    let (snapshot, writes) = run(AgentMode::Ask, WRITE_PROMPT);
    assert_eq!(writes, 0);
    assert_eq!(snapshot.mode, AgentMode::Ask);
    assert!(!snapshot.busy);
    assert!(snapshot
        .timeline
        .iter()
        .any(|entry| entry.status == "denied" && entry.meta == "denied by mode"));
    assert!(snapshot
        .timeline
        .iter()
        .any(|entry| entry.meta == "mode unchanged"));
    assert!(snapshot
        .timeline
        .iter()
        .any(|entry| entry.output.contains("switch to Build or Plan mode")));
}

#[test]
fn inspect_mode_blocks_write_tools_and_stays_inspect() {
    let (snapshot, writes) = run(AgentMode::Inspect, WRITE_PROMPT);
    assert_eq!(writes, 0);
    assert_eq!(snapshot.mode, AgentMode::Inspect);
    assert!(!snapshot.busy);
    assert!(snapshot
        .timeline
        .iter()
        .any(|entry| entry.status == "denied" && entry.meta == "denied by mode"));
    assert!(snapshot
        .timeline
        .iter()
        .any(|entry| entry.meta == "mode unchanged"));
}

#[test]
fn build_mode_still_executes_the_same_tool() {
    let (snapshot, writes) = run(AgentMode::Build, WRITE_PROMPT);
    assert_eq!(snapshot.mode, AgentMode::Build);
    assert_eq!(writes, 1);
    assert!(!snapshot
        .timeline
        .iter()
        .any(|entry| entry.meta == "mode unchanged"));
    assert!(!snapshot
        .timeline
        .iter()
        .any(|entry| entry.meta == "denied by mode"));
}

#[test]
fn read_only_policy_is_explicit_and_hint_never_grants_access() {
    assert!(mode_denies_tool(AgentMode::Ask, WRITE_TOOL));
    assert!(mode_denies_tool(AgentMode::Inspect, WRITE_TOOL));
    assert!(mode_denies_tool(AgentMode::Ask, "file_export"));
    assert!(mode_denies_tool(AgentMode::Inspect, "document_undo"));
    assert!(!mode_denies_tool(AgentMode::Ask, "query_measure"));
    assert!(!mode_denies_tool(
        AgentMode::Inspect,
        "viewport_set_display_mode"
    ));
    assert!(!mode_denies_tool(AgentMode::Build, WRITE_TOOL));
    assert!(!mode_denies_tool(AgentMode::Plan, WRITE_TOOL));

    for mode in [AgentMode::Ask, AgentMode::Inspect] {
        let hint = read_only_mode_switch_hint(mode, WRITE_PROMPT)
            .expect("write-looking prompt should produce a hint");
        assert!(hint.contains("switch to Build or Plan mode"));
        assert!(hint.contains(mode.as_str()));
    }
    assert!(read_only_mode_switch_hint(AgentMode::Build, WRITE_PROMPT).is_none());
    assert!(read_only_mode_switch_hint(AgentMode::Ask, "How to create a box?").is_none());
    assert!(read_only_mode_switch_hint(AgentMode::Inspect, "What are the dimensions?").is_none());
}

#[test]
fn failed_checkpoint_save_prevents_turn_start() {
    let mut snapshot = HarnessSnapshot::new();
    let mut history = Vec::new();
    let config = ProviderConfig::default();
    let provider = WriteCallProvider {
        calls: AtomicUsize::new(0),
        arguments: WRITE_ARGS.to_string(),
    };
    let mut executor = RecordingExecutor {
        writes: 0,
        checkpoint_error: Some("database unavailable"),
    };
    let result = run_turn(
        &mut snapshot,
        &mut history,
        &config,
        &provider,
        WRITE_PROMPT,
        &mut executor,
        &mut |_: &HarnessSnapshot| {},
    );
    let err = result.expect_err("turn must not start without a checkpoint");
    assert!(err.contains("CP-01"));
    assert!(err.contains("database unavailable"));
    assert!(snapshot.checkpoints.is_empty());
    assert!(snapshot.timeline.iter().all(|entry| entry.kind != "user"));
    assert!(snapshot
        .timeline
        .iter()
        .all(|entry| entry.kind != "checkpoint"));
    assert_eq!(executor.writes, 0);
    assert_eq!(snapshot.prompt_count, 0);
    assert_eq!(history.len(), 0);
}

#[test]
fn invalid_arguments_are_rejected_before_execution() {
    let (snapshot, writes) = run_with(
        AgentMode::Build,
        WRITE_PROMPT,
        r#"{"width":4,"depth":3}"#,
    );
    assert_eq!(writes, 0);
    assert!(snapshot
        .timeline
        .iter()
        .any(|entry| entry.meta == "invalid arguments"));
    assert!(snapshot
        .timeline
        .iter()
        .any(|entry| entry.output.contains("missing required field 'height'")));
}

#[test]
fn unknown_argument_field_is_rejected_before_execution() {
    let (snapshot, writes) = run_with(
        AgentMode::Build,
        WRITE_PROMPT,
        r#"{"width":4,"depth":3,"height":2,"unexpected":1}"#,
    );
    assert_eq!(writes, 0);
    assert!(snapshot
        .timeline
        .iter()
        .any(|entry| entry.output.contains("unknown field 'unexpected'")));
}

#[test]
fn cjk_write_prompt_does_not_escalate_read_only_mode() {
    let prompt = "\u{521b}\u{5efa}\u{4e00}\u{4e2a}\u{76d2}\u{5b50}";
    assert!(read_only_mode_switch_hint(AgentMode::Inspect, prompt).is_some());
    let (snapshot, writes) = run(AgentMode::Inspect, prompt);
    assert_eq!(snapshot.mode, AgentMode::Inspect);
    assert_eq!(writes, 0);
    assert!(snapshot
        .timeline
        .iter()
        .any(|entry| entry.meta == "denied by mode"));
    assert!(!snapshot
        .timeline
        .iter()
        .any(|entry| entry.meta == "mode switched"));
}
