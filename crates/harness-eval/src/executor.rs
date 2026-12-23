//! Headless tool executor mirroring the desktop viewport tools without UI or GPU.

mod tools;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use harness_cad::{
    CadBuild, CadDocument, DocumentHistory, EvidenceBundle, IntentSpec, SelectionTarget,
};
use harness_plugin::{
    McpServerConfig, PluginManifest, PluginRegistry, PluginToolSpec, PLUGIN_FORMAT, RISK_AUTO,
};
use harness_viz::{ViewportHost, ViewportRect};
use serde::{Deserialize, Serialize};

const MAX_UNDO_DEPTH: usize = 64;

static NEXT_SANDBOX_ID: AtomicU64 = AtomicU64::new(0);

/// Operation targets that can receive a deterministic fault injection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultTarget {
    Build,
    Boolean,
    Transform,
    Fillet,
    EditFeature,
    SaveProject,
    LoadProject,
    Measure,
    Topology,
    Capture,
    Checkpoint,
    ViewportAck,
    Import,
    Approval,
}

/// One recorded viewport capture with explicit render provenance.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CaptureRecord {
    pub width: u32,
    pub height: u32,
    pub bytes: usize,
    pub render_mode: String,
    pub render_reason: String,
    pub capture_path: String,
}

/// One pending fault applied to the next matching executor operation.
#[derive(Clone, Debug)]
pub struct FaultSpec {
    pub target: FaultTarget,
    pub message: String,
    pub remaining: usize,
}

impl FaultSpec {
    pub fn once(target: FaultTarget, message: impl Into<String>) -> Self {
        Self {
            target,
            message: message.into(),
            remaining: 1,
        }
    }
}

/// Approval behavior used by the headless approval channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalPolicy {
    ApproveAll,
    DenyAll,
    /// Approve the first approval request then deny the second, used to verify
    /// secondary confirmation cannot be skipped for high-risk tools.
    DenySecondHighRisk,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HistoryDirection {
    Undo,
    Redo,
}

/// In-process CAD document and sandbox executor for benchmark scenarios.
pub struct HeadlessExecutor {
    root: PathBuf,
    owns_root: bool,
    current: Option<CadDocument>,
    undo_stack: Vec<CadDocument>,
    redo_stack: Vec<CadDocument>,
    last_build: Option<CadBuild>,
    faults: Vec<FaultSpec>,
    faults_injected: usize,
    verification_failures: usize,
    approval_policy: ApprovalPolicy,
    approval_requests: usize,
    denied_approvals: usize,
    plugins: PluginRegistry,
    checkpoints: BTreeMap<String, Option<CadDocument>>,
    capture_seq: u64,
    captures: Vec<CaptureRecord>,
    viewport_host: Option<ViewportHost>,
    viewport_error: Option<String>,
    intent_spec: Option<IntentSpec>,
    evidence: Option<EvidenceBundle>,
    selection: Option<SelectionTarget>,
}

fn builtin_eval_plugin() -> PluginManifest {
    PluginManifest {
        format: PLUGIN_FORMAT.to_string(),
        name: "eval-sandbox".to_string(),
        version: 1,
        description: "Deterministic sample plugin tools for harness evaluation".to_string(),
        capabilities: harness_plugin::PluginCapabilities::default(),
        tools: vec![
            PluginToolSpec {
                name: "plugin.echo".to_string(),
                description: "Echo a message from a schema-driven plugin tool.".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": { "message": { "type": "string" } },
                    "required": ["message"]
                }),
                risk: RISK_AUTO.to_string(),
                handler: "echo".to_string(),
            },
            PluginToolSpec {
                name: "plugin.sum".to_string(),
                description: "Sum a numeric array with a schema-driven plugin tool.".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "values": { "type": "array", "items": { "type": "number" } }
                    },
                    "required": ["values"]
                }),
                risk: RISK_AUTO.to_string(),
                handler: "sum".to_string(),
            },
        ],
    }
}

impl HeadlessExecutor {
    pub fn new() -> Result<Self, String> {
        let id = NEXT_SANDBOX_ID.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "opuscad-eval-{}-{}",
            std::process::id(),
            id
        ));
        let _ = fs::remove_dir_all(&root);
        Self::with_sandbox(root, true)
    }

    pub fn with_sandbox(root: PathBuf, owns_root: bool) -> Result<Self, String> {
        for dir in ["exports", "imports", "projects", "plugins", "captures"] {
            fs::create_dir_all(root.join(dir))
                .map_err(|err| format!("failed to create sandbox directory '{dir}': {err}"))?;
        }
        let root = root
            .canonicalize()
            .map_err(|err| format!("failed to resolve sandbox directory: {err}"))?;
        let mut plugins = PluginRegistry::new();
        let _ = plugins.load_dir(&root.join("plugins"));
        let _ = plugins.register_manifest(&builtin_eval_plugin());
        let mut viewport_host = None;
        let mut viewport_error = None;
        if let Some(raw) = std::env::var("OPUSCAD_EVAL_CAPTURE_HWND")
            .ok()
            .filter(|value| !value.trim().is_empty())
        {
            match raw.trim().parse::<isize>() {
                Ok(hwnd) => match ViewportHost::new(hwnd) {
                    Ok(host) => {
                        if let Err(err) = host.set_rect(&ViewportRect {
                            x: 0.0,
                            y: 0.0,
                            width: 320.0,
                            height: 240.0,
                            visible: true,
                        }) {
                            viewport_error = Some(err);
                        } else {
                            viewport_host = Some(host);
                        }
                    }
                    Err(err) => viewport_error = Some(err),
                },
                Err(_) => {
                    viewport_error = Some(format!(
                        "OPUSCAD_EVAL_CAPTURE_HWND is not a valid window handle: {raw}"
                    ))
                }
            }
        }
        Ok(Self {
            root,
            owns_root,
            current: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            last_build: None,
            faults: Vec::new(),
            faults_injected: 0,
            verification_failures: 0,
            approval_policy: ApprovalPolicy::ApproveAll,
            approval_requests: 0,
            denied_approvals: 0,
            plugins,
            checkpoints: BTreeMap::new(),
            capture_seq: 0,
            captures: Vec::new(),
            viewport_host,
            viewport_error,
            intent_spec: None,
            evidence: None,
            selection: None,
        })
    }

    pub fn set_selection_target(&mut self, target: Option<SelectionTarget>) {
        self.selection = target;
    }

    pub fn selection_target(&self) -> Option<SelectionTarget> {
        self.selection.clone()
    }

    pub fn plugin_registry(&self) -> &PluginRegistry {
        &self.plugins
    }

    pub fn register_plugin(&mut self, manifest: &PluginManifest) -> Result<(), String> {
        self.plugins.register_manifest(manifest)
    }

    pub fn register_mcp_server(&mut self, config: &McpServerConfig) -> Result<usize, String> {
        self.plugins.register_mcp_server(config)
    }

    pub fn load_plugin_dir(&mut self) -> Result<usize, String> {
        self.plugins.load_dir(&self.root.join("plugins"))
    }

    pub fn set_approval_policy(&mut self, policy: ApprovalPolicy) {
        self.approval_policy = policy;
    }

    pub fn set_intent_spec(&mut self, spec: Option<IntentSpec>) {
        self.intent_spec = spec;
        if let Some(build) = self.last_build.clone() {
            self.refresh_evidence(&build);
        }
    }

    pub fn active_evidence(&self) -> Option<EvidenceBundle> {
        self.evidence.clone()
    }

    fn refresh_evidence(&mut self, build: &CadBuild) {
        self.refresh_evidence_with_target(build, None, &[]);
    }

    fn refresh_evidence_with_target(
        &mut self,
        build: &CadBuild,
        target: Option<&SelectionTarget>,
        extra_measurements: &[harness_cad::Measurement],
    ) {
        self.last_build = Some(build.clone());
        let mut bundle = EvidenceBundle::from_build_with_intent(
            build,
            self.intent_spec.as_ref(),
            "e2e-session",
            "e2e-tab",
            harness_cad::EVIDENCE_SOURCE_RECOMPUTED,
        )
        .with_target(target.map(SelectionTarget::as_evidence_target));
        bundle.measurements.extend(extra_measurements.iter().cloned());
        self.evidence = Some(bundle);
    }

    pub fn push_fault(&mut self, fault: FaultSpec) {
        self.faults.push(fault);
    }

    pub fn capture_records(&self) -> &[CaptureRecord] {
        &self.captures
    }

    pub fn viewport_error(&self) -> Option<&str> {
        self.viewport_error.as_deref()
    }

    pub fn sandbox_root(&self) -> &Path {
        &self.root
    }

    pub fn last_build(&self) -> Option<&CadBuild> {
        self.last_build.as_ref()
    }

    pub fn verification_failures(&self) -> usize {
        self.verification_failures
    }

    pub fn faults_injected(&self) -> usize {
        self.faults_injected
    }

    pub fn approval_requests(&self) -> usize {
        self.approval_requests
    }

    pub fn denied_approvals(&self) -> usize {
        self.denied_approvals
    }

    pub fn current_feature_count(&self) -> usize {
        self.current
            .as_ref()
            .map(|document| document.features().len())
            .unwrap_or(0)
    }

    pub fn history_snapshot(&self) -> DocumentHistory {
        let document = self.current.as_ref();
        DocumentHistory {
            can_undo: !self.undo_stack.is_empty(),
            can_redo: !self.redo_stack.is_empty(),
            features: document
                .map(|document| document.history_entries())
                .unwrap_or_default(),
            parameters: document
                .map(|document| document.parameter_infos())
                .unwrap_or_default(),
            bindings: document
                .map(|document| document.bindings().to_vec())
                .unwrap_or_default(),
        }
    }

    fn take_fault(&mut self, target: FaultTarget) -> Option<String> {
        for fault in self.faults.iter_mut() {
            if fault.target == target && fault.remaining > 0 {
                fault.remaining -= 1;
                self.faults_injected += 1;
                return Some(format!("injected fault: {}", fault.message));
            }
        }
        None
    }

    fn commit(&mut self, document: CadDocument) {
        if let Some(previous) = self.current.replace(document) {
            self.undo_stack.push(previous);
            if self.undo_stack.len() > MAX_UNDO_DEPTH {
                self.undo_stack.remove(0);
            }
        }
        self.redo_stack.clear();
    }

    fn commit_and_present(&mut self, document: CadDocument) -> Result<CadBuild, String> {
        self.commit_and_present_with_target(document, None, &[])
    }

    fn commit_and_present_with_target(
        &mut self,
        mut document: CadDocument,
        target: Option<SelectionTarget>,
        extra_measurements: &[harness_cad::Measurement],
    ) -> Result<CadBuild, String> {
        let identity = match &self.current {
            Some(current) => (
                Some(current.document_id().to_string()),
                current.revision_id().saturating_add(1),
            ),
            None => (None, document.revision_id().max(1)),
        };
        document.set_identity(identity.0, identity.1);
        let build = document.to_build()?;
        if !build.verification.passed {
            self.verification_failures += 1;
            return Err(format!(
                "geometry verification failed: {}",
                build.verification.summary()
            ));
        }
        if let Some(message) = self.take_fault(FaultTarget::ViewportAck) {
            return Err(format!("viewport ACK rejected revision: {message}"));
        }
        self.commit(document);
        self.selection = None;
        self.refresh_evidence_with_target(&build, target.as_ref(), extra_measurements);
        Ok(build)
    }

    fn current_document(&self) -> Result<CadDocument, String> {
        self.current
            .clone()
            .ok_or_else(|| "no active CAD model; build or import a shape first".to_string())
    }

    fn shift(&mut self, direction: HistoryDirection) -> Result<CadDocument, String> {
        let next = match direction {
            HistoryDirection::Undo => self.undo_stack.pop(),
            HistoryDirection::Redo => self.redo_stack.pop(),
        };
        let Some(next) = next else {
            return Err(match direction {
                HistoryDirection::Undo => "nothing to undo".to_string(),
                HistoryDirection::Redo => "nothing to redo".to_string(),
            });
        };
        if let Some(current) = self.current.replace(next.clone()) {
            match direction {
                HistoryDirection::Undo => self.redo_stack.push(current),
                HistoryDirection::Redo => self.undo_stack.push(current),
            }
        }
        Ok(next)
    }

    fn step_history(&mut self, direction: HistoryDirection) -> Result<CadBuild, String> {
        let document = self.shift(direction)?;
        let opposite = match direction {
            HistoryDirection::Undo => HistoryDirection::Redo,
            HistoryDirection::Redo => HistoryDirection::Undo,
        };
        let build = match document.to_build() {
            Ok(build) if build.verification.passed => build,
            Ok(build) => {
                self.verification_failures += 1;
                let _ = self.shift(opposite);
                return Err(format!(
                    "geometry verification failed: {}",
                    build.verification.summary()
                ));
            }
            Err(err) => {
                let _ = self.shift(opposite);
                return Err(err);
            }
        };
        self.selection = None;
        self.refresh_evidence(&build);
        Ok(build)
    }

    fn resolve_sandbox_file(&self, raw: &str) -> Result<PathBuf, String> {
        harness_agent::path_policy::resolve_import_file(&self.root, raw)
    }

    fn resolve_project_path(&self, raw: &str) -> Result<PathBuf, String> {
        harness_agent::path_policy::resolve_project_file(&self.root, raw)
    }
}

impl Drop for HeadlessExecutor {
    fn drop(&mut self) {
        self.plugins.shutdown_mcp_servers();
        if self.owns_root {
            let _ = fs::remove_dir_all(&self.root);
        }
    }
}

