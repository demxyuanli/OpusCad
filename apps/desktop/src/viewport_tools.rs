//! Tool executor that forwards geometry and viewport actions to the render host.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
use harness_agent::tools::CaptureOutput;
use harness_agent::{ApprovalDecision, ApprovalRequest, ToolExecutor};
use harness_cad::{
    measure_shape, section_report, topology_report, BooleanOp, BooleanOperand, CadBuild,
    CadDocument, CadSpec, DocumentHistory, ExportFormat, FeatureEdit, FeatureTarget,
    ImportFormat, MirrorPlane, ProjectFile,
};
use harness_plugin::PluginRegistry;
use harness_viz::{parse_display_mode, SceneId, ViewportHost};
use serde::{Deserialize, Serialize};

use crate::document::{DocumentState, HistoryDirection};

const CHECKPOINT_FORMAT: &str = "3dexplorer-checkpoint";
const CHECKPOINT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct CheckpointFile {
    format: String,
    version: u32,
    checkpoint: String,
    document: Option<ProjectFile>,
}

/// Registry of pending approval waiters keyed by timeline entry id.
#[derive(Default)]
pub struct ApprovalRegistry {
    pending: Mutex<HashMap<u64, Sender<ApprovalDecision>>>,
}

impl ApprovalRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn resolve(&self, approval_id: u64, decision: ApprovalDecision) -> bool {
        let sender = match self.pending.lock() {
            Ok(mut map) => map.remove(&approval_id),
            Err(_) => return false,
        };
        match sender {
            Some(sender) => sender.send(decision).is_ok(),
            None => false,
        }
    }

    fn register(&self, approval_id: u64, sender: Sender<ApprovalDecision>) -> Result<(), String> {
        let mut map = self
            .pending
            .lock()
            .map_err(|_| "approval registry lock poisoned".to_string())?;
        map.insert(approval_id, sender);
        Ok(())
    }

    fn cancel(&self, approval_id: u64) {
        if let Ok(mut map) = self.pending.lock() {
            map.remove(&approval_id);
        }
    }
}

pub struct ViewportTools {
    host: Arc<Mutex<Option<ViewportHost>>>,
    documents: Arc<DocumentState>,
    sandbox_root: PathBuf,
    approvals: Arc<ApprovalRegistry>,
    plugins: PluginRegistry,
    capture_seq: u64,
}

impl ViewportTools {
    pub fn new(
        host: Arc<Mutex<Option<ViewportHost>>>,
        sandbox_root: PathBuf,
        approvals: Arc<ApprovalRegistry>,
        documents: Arc<DocumentState>,
    ) -> Self {
        let mut plugins = PluginRegistry::new();
        let _ = plugins.load_dir(&sandbox_root.join("plugins"));
        Self {
            host,
            documents,
            sandbox_root,
            approvals,
            plugins,
            capture_seq: 0,
        }
    }

    fn with_host<T>(
        &self,
        action: impl FnOnce(&ViewportHost) -> Result<T, String>,
    ) -> Result<T, String> {
        let guard = self
            .host
            .lock()
            .map_err(|_| "viewport state lock poisoned".to_string())?;
        let Some(host) = guard.as_ref() else {
            return Err("viewport host is not ready".to_string());
        };
        action(host)
    }

    fn present(&self, build: &CadBuild) -> Result<(), String> {
        self.with_host(|host| host.set_cad_build(Arc::new(build.clone())))
    }

    fn ensure_verified(build: &CadBuild) -> Result<(), String> {
        if build.verification.passed {
            Ok(())
        } else {
            Err(format!(
                "geometry verification failed: {}",
                build.verification.summary()
            ))
        }
    }

    fn present_verified(&self, build: &CadBuild) -> Result<(), String> {
        Self::ensure_verified(build)?;
        self.present(build)
    }

    fn commit_and_present(&self, document: CadDocument) -> Result<CadBuild, String> {
        let build = document.to_build()?;
        self.present_verified(&build)?;
        self.documents.commit(document)?;
        Ok(build)
    }

    fn current_document(&self) -> Result<CadDocument, String> {
        self.documents
            .current()?
            .ok_or_else(|| "no active CAD model; build or import a shape first".to_string())
    }

    fn ensure_sandbox(&self) -> Result<PathBuf, String> {
        for name in ["exports", "imports", "projects", "captures", "plugins", "sessions"] {
            let dir = self.sandbox_root.join(name);
            std::fs::create_dir_all(&dir)
                .map_err(|err| format!("failed to create sandbox directory '{name}': {err}"))?;
        }
        self.sandbox_root
            .canonicalize()
            .map_err(|err| format!("failed to resolve sandbox directory: {err}"))
    }

    fn resolve_import_path(&self, raw: &str) -> Result<PathBuf, String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("import path is empty".to_string());
        }
        let root = self.ensure_sandbox()?;
        let candidate = Path::new(trimmed);
        let joined = if candidate.is_absolute() {
            candidate.to_path_buf()
        } else {
            if candidate.components().any(|component| {
                matches!(
                    component,
                    Component::ParentDir | Component::RootDir | Component::Prefix(_)
                )
            }) {
                return Err(format!(
                    "import path must be relative to the sandbox root: {trimmed}"
                ));
            }
            root.join(candidate)
        };
        let canon = joined.canonicalize().map_err(|err| {
            format!("failed to access import file '{trimmed}' inside the sandbox: {err}")
        })?;
        if !canon.starts_with(&root) {
            return Err(format!("import path escapes the sandbox: {trimmed}"));
        }
        if !canon.is_file() {
            return Err(format!("import path is not a file: {trimmed}"));
        }
        Ok(canon)
    }

    fn checkpoint_path(&self, id: &str) -> Result<PathBuf, String> {
        if id.is_empty()
            || id.contains('/')
            || id.contains('\\')
            || id.contains("..")
            || id.contains(':')
        {
            return Err(format!("invalid checkpoint id '{id}'"));
        }
        Ok(self
            .sandbox_root
            .join("sessions")
            .join("checkpoints")
            .join(format!("{id}.json")))
    }

    fn persist_checkpoint(&self, id: &str, document: &Option<CadDocument>) -> Result<(), String> {
        let path = self.checkpoint_path(id)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("failed to create checkpoint directory: {err}"))?;
        }
        let file = CheckpointFile {
            format: CHECKPOINT_FORMAT.to_string(),
            version: CHECKPOINT_VERSION,
            checkpoint: id.to_string(),
            document: document.as_ref().map(|doc| doc.to_project()),
        };
        let text = serde_json::to_string_pretty(&file)
            .map_err(|err| format!("failed to encode checkpoint '{id}': {err}"))?;
        std::fs::write(&path, text)
            .map_err(|err| format!("failed to write checkpoint '{id}': {err}"))
    }

    fn load_checkpoint(&self, id: &str) -> Result<Option<CadDocument>, String> {
        let path = self.checkpoint_path(id)?;
        if !path.is_file() {
            return Err(format!("checkpoint '{id}' was not saved"));
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|err| format!("failed to read checkpoint '{id}': {err}"))?;
        let file: CheckpointFile = serde_json::from_str(&text)
            .map_err(|err| format!("invalid checkpoint '{id}': {err}"))?;
        if file.format != CHECKPOINT_FORMAT {
            return Err(format!("unsupported checkpoint format: {}", file.format));
        }
        if file.version > CHECKPOINT_VERSION {
            return Err(format!("unsupported checkpoint version: {}", file.version));
        }
        match file.document {
            Some(project) => {
                let document = CadDocument::from_project(project, Some(&self.sandbox_root))?;
                Ok(Some(document))
            }
            None => Ok(None),
        }
    }
}

impl ToolExecutor for ViewportTools {
    fn build_cad(&mut self, spec: &CadSpec) -> Result<CadBuild, String> {
        let document = CadDocument::from_spec(*spec)?;
        self.commit_and_present(document)
    }

    fn set_display_mode(&mut self, mode: &str) -> Result<String, String> {
        let parsed =
            parse_display_mode(mode).ok_or_else(|| format!("unknown display mode: {mode}"))?;
        self.with_host(|host| host.set_display_mode(parsed))?;
        Ok(format!("Display mode set to {mode}."))
    }

    fn reset_camera(&mut self) -> Result<String, String> {
        self.with_host(|host| host.reset_camera())?;
        Ok("Camera framing reset.".to_string())
    }

    fn load_example(&mut self, scene: &str) -> Result<String, String> {
        let scene_id = SceneId::parse(scene).ok_or_else(|| format!("unknown scene: {scene}"))?;
        self.with_host(|host| host.set_scene(scene_id))?;
        Ok(format!("Loaded example scene '{}'.", scene_id.as_str()))
    }

    fn boolean(&mut self, op: BooleanOp, operand: &BooleanOperand) -> Result<CadBuild, String> {
        let mut next = self.current_document()?;
        next.apply_boolean(op, operand)?;
        self.commit_and_present(next)
    }

    fn transform(
        &mut self,
        translate: [f64; 3],
        rotate_deg: [f64; 3],
    ) -> Result<CadBuild, String> {
        let mut next = self.current_document()?;
        next.apply_transform(translate, rotate_deg)?;
        self.commit_and_present(next)
    }

    fn fillet(&mut self, radius: f64, edges: &[usize]) -> Result<CadBuild, String> {
        let mut next = self.current_document()?;
        next.apply_fillet(radius, edges)?;
        self.commit_and_present(next)
    }

    fn export_file(
        &mut self,
        format: ExportFormat,
        filename: &str,
        deflection: f64,
    ) -> Result<String, String> {
        let document = self
            .documents
            .current()?
            .ok_or_else(|| "no active CAD model to export".to_string())?;
        let root = self.ensure_sandbox()?;
        let base = sanitize_filename(filename)?;
        let suffix = format!(".{}", format.extension());
        let file_name = if base.to_ascii_lowercase().ends_with(&suffix) {
            base
        } else {
            format!("{base}{suffix}")
        };
        let path = root.join("exports").join(&file_name);
        let info = document.export(format, &path, deflection)?;
        Ok(format!(
            "exported: {}\nformat: {}\npath: exports/{}\nbytes: {}",
            file_name,
            info.format,
            file_name,
            info.bytes
        ))
    }

    fn import_file(
        &mut self,
        path: &str,
        format: Option<ImportFormat>,
        deflection: f64,
    ) -> Result<CadBuild, String> {
        let root = self.ensure_sandbox()?;
        let resolved = self.resolve_import_path(path)?;
        let format = format
            .or_else(|| ImportFormat::from_path(&resolved))
            .ok_or_else(|| {
                "cannot infer import format from the file extension; use .step, .stp, or .brep"
                    .to_string()
            })?;
        let stored_path = resolved
            .strip_prefix(&root)
            .ok()
            .map(|relative| relative.to_string_lossy().replace('\\', "/"));
        let imported = harness_cad::import_shape(&resolved, Some(format))?;
        let document =
            CadDocument::from_import(imported, deflection, stored_path, Some(format))?;
        self.commit_and_present(document)
    }

    fn history(&self) -> Result<DocumentHistory, String> {
        self.documents.history()
    }

    fn undo(&mut self) -> Result<CadBuild, String> {
        self.documents.step_with(HistoryDirection::Undo, |build| {
            self.present(build)
        })
    }

    fn redo(&mut self) -> Result<CadBuild, String> {
        self.documents.step_with(HistoryDirection::Redo, |build| {
            self.present(build)
        })
    }

    fn edit_feature(
        &mut self,
        target: &FeatureTarget,
        edit: &FeatureEdit,
    ) -> Result<(usize, CadBuild), String> {
        let mut next = self.current_document()?;
        let index = next.edit_feature_target(target, edit)?;
        let build = self.commit_and_present(next)?;
        Ok((index, build))
    }

    fn build_wedge(
        &mut self,
        dx: f64,
        dy: f64,
        dz: f64,
        ltx: f64,
        deflection: f64,
    ) -> Result<CadBuild, String> {
        let document = CadDocument::from_wedge(dx, dy, dz, ltx, deflection)?;
        self.commit_and_present(document)
    }

    fn chamfer(&mut self, distance: f64, edges: &[usize]) -> Result<CadBuild, String> {
        let mut next = self.current_document()?;
        next.apply_chamfer(distance, edges)?;
        self.commit_and_present(next)
    }

    fn shell(&mut self, thickness: f64, opening_faces: &[usize]) -> Result<CadBuild, String> {
        let mut next = self.current_document()?;
        next.apply_shell(thickness, opening_faces)?;
        self.commit_and_present(next)
    }

    fn pattern(
        &mut self,
        count: u32,
        translate: [f64; 3],
        rotate_deg: [f64; 3],
    ) -> Result<CadBuild, String> {
        let mut next = self.current_document()?;
        next.apply_pattern(count, translate, rotate_deg)?;
        self.commit_and_present(next)
    }

    fn mirror(&mut self, plane: MirrorPlane, keep_original: bool) -> Result<CadBuild, String> {
        let mut next = self.current_document()?;
        next.apply_mirror(plane, keep_original)?;
        self.commit_and_present(next)
    }

    fn sweep(
        &mut self,
        steps: u32,
        translate: [f64; 3],
        rotate_deg: [f64; 3],
    ) -> Result<CadBuild, String> {
        let mut next = self.current_document()?;
        next.apply_sweep(steps, translate, rotate_deg)?;
        self.commit_and_present(next)
    }

    fn measure(&mut self) -> Result<String, String> {
        let document = self.current_document()?;
        measure_shape(document.shape(), document.deflection(), document.meta())
    }

    fn topology(&mut self, limit: usize) -> Result<String, String> {
        let document = self.current_document()?;
        Ok(topology_report(document.shape(), limit))
    }

    fn section(&self, axis: &str, position: f64) -> Result<String, String> {
        let document = self.current_document()?;
        section_report(document.shape(), axis, position)
    }

    fn set_standard_view(&mut self, view: &str) -> Result<String, String> {
        let key = view.trim().to_ascii_lowercase();
        self.with_host(|host| host.set_standard_view(&key))?;
        Ok(format!("Standard view set to {key}."))
    }

    fn capture_viewport(&mut self, width: u32, height: u32) -> Result<CaptureOutput, String> {
        let frame = self.with_host(|host| host.capture_png(width, height))?;
        let root = self.ensure_sandbox()?;
        self.capture_seq += 1;
        let filename = format!("capture-{:03}.png", self.capture_seq);
        let path = root.join("captures").join(&filename);
        std::fs::write(&path, &frame.png)
            .map_err(|err| format!("failed to write capture image: {err}"))?;
        let encoded = base64::engine::general_purpose::STANDARD.encode(&frame.png);
        Ok(CaptureOutput {
            output: format!(
                "captured: yes\nwidth: {}\nheight: {}\ncapture_path: captures/{}\nformat: png\nbytes: {}",
                frame.width,
                frame.height,
                filename,
                frame.png.len()
            ),
            image_data_url: Some(format!("data:image/png;base64,{encoded}")),
        })
    }

    fn plugins(&self) -> PluginRegistry {
        self.plugins.clone()
    }

    fn save_checkpoint(&mut self, id: &str) -> Result<(), String> {
        self.documents.save_checkpoint(id)?;
        let document = self.documents.current()?;
        self.persist_checkpoint(id, &document)
    }

    fn rewind_checkpoint(&mut self, id: &str) -> Result<Option<CadBuild>, String> {
        let restored = match self.documents.restore_checkpoint(id) {
            Ok(snapshot) => snapshot,
            Err(_) => {
                let snapshot = self.load_checkpoint(id)?;
                self.documents.set_checkpoint(id, snapshot.clone())?;
                self.documents.restore_checkpoint(id)?
            }
        };
        match restored {
            Some(document) => {
                let build = document.to_build()?;
                self.present_verified(&build)?;
                Ok(Some(build))
            }
            None => {
                self.with_host(|host| host.clear_cad())?;
                Ok(None)
            }
        }
    }

    fn session_root(&self) -> Option<PathBuf> {
        Some(self.sandbox_root.join("sessions"))
    }

    fn selection_summary(&self) -> String {
        if let Ok(guard) = self.host.lock() {
            if let Some(host) = guard.as_ref() {
                return host.status().selection;
            }
        }
        String::new()
    }

    fn save_project(&mut self, filename: &str) -> Result<String, String> {
        let document = self.current_document()?;
        let root = self.ensure_sandbox()?;
        let file_name = crate::sandbox::project_file_name(filename)?;
        let projects = root.join("projects");
        std::fs::create_dir_all(&projects)
            .map_err(|err| format!("failed to create projects directory: {err}"))?;
        let info = document.save_project(&projects.join(&file_name))?;
        Ok(format!(
            "saved_project: {}\npath: projects/{}\nfeatures: {}\nbytes: {}",
            file_name, file_name, info.feature_count, info.bytes
        ))
    }

    fn load_project(&mut self, filename: &str) -> Result<CadBuild, String> {
        let root = self.ensure_sandbox()?;
        let resolved = crate::sandbox::resolve_project_path(&root, filename)?;
        let document = CadDocument::load_project(&resolved, Some(&root))?;
        self.commit_and_present(document)
    }

    fn request_approval(&mut self, request: &ApprovalRequest) -> Result<ApprovalDecision, String> {
        let (sender, receiver) = mpsc::channel();
        self.approvals.register(request.id, sender)?;
        let timeout = Duration::from_secs(request.timeout_secs.max(1));
        match receiver.recv_timeout(timeout) {
            Ok(decision) => Ok(decision),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                self.approvals.cancel(request.id);
                Ok(ApprovalDecision::deny(format!(
                    "approval timed out after {} seconds",
                    timeout.as_secs()
                )))
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                self.approvals.cancel(request.id);
                Ok(ApprovalDecision::deny("approval channel closed"))
            }
        }
    }

    fn state_summary(&self) -> String {
        let mut lines: Vec<String> = Vec::new();
        if let Ok(workspace) = self.documents.workspace() {
            lines.push(format!("document_tabs: {} open, active_id={}", workspace.tabs.len(), workspace.active_id));
            for tab in &workspace.tabs {
                let active = if tab.active { " (active)" } else { "" };
                lines.push(format!(
                    "  tab {} \"{}\"{}: has_model={}, features={}, can_undo={}, can_redo={}",
                    tab.id, tab.title, active, tab.has_document, tab.feature_count, tab.can_undo, tab.can_redo
                ));
            }
        }
        match self.documents.current() {
            Ok(Some(document)) => {
                let meta = document.meta();
                lines.push(format!(
                    "active_model: {} (kind: {}, source: {})",
                    meta.label, meta.kind, meta.source
                ));
                lines.push(format!("active_deflection: {}", document.deflection()));
            }
            Ok(None) => lines.push("active_model: none (the active tab has no CAD model)".to_string()),
            Err(err) => lines.push(format!("active_model: unavailable ({err})")),
        }
        if let Ok(history) = self.documents.history() {
            if history.features.is_empty() {
                lines.push("feature_history: none".to_string());
            } else {
                lines.push(format!("feature_history: {} feature(s)", history.features.len()));
                for feature in history.features.iter().take(40) {
                    let marker = if feature.editable { " (editable)" } else { "" };
                    lines.push(format!(
                        "  {}. [{}] {}{}",
                        feature.index, feature.kind, feature.label, marker
                    ));
                }
                if history.features.len() > 40 {
                    lines.push(format!("  ... {} more feature(s)", history.features.len() - 40));
                }
            }
        }
        if let Ok(guard) = self.host.lock() {
            if let Some(host) = guard.as_ref() {
                let status = host.status();
                lines.push(format!(
                    "viewport: scene={} ({}), display_mode={}, selection={}",
                    status.scene, status.scene_title, status.display_mode, status.selection
                ));
                if status.cad.active {
                    lines.push(format!(
                        "viewport_model: shape={}, volume={:.3}, mesh_area={:.3}, bbox={}, topology={}, mesh={}",
                        status.cad.shape,
                        status.cad.volume,
                        status.cad.surface_area,
                        status.cad.bbox,
                        status.cad.topology,
                        status.cad.mesh
                    ));
                } else {
                    lines.push("viewport_model: none".to_string());
                }
                if let Some(error) = status.error {
                    lines.push(format!("viewport_error: {error}"));
                }
            } else {
                lines.push("viewport: not ready".to_string());
            }
        }
        lines.push(format!("sandbox_root: {}", self.sandbox_root.display()));
        for dir in ["imports", "projects", "exports"] {
            let path = self.sandbox_root.join(dir);
            match std::fs::read_dir(&path) {
                Ok(entries) => {
                    let mut names: Vec<String> = entries
                        .filter_map(|entry| entry.ok())
                        .filter(|entry| entry.path().is_file())
                        .filter_map(|entry| entry.file_name().into_string().ok())
                        .collect();
                    names.sort();
                    if names.is_empty() {
                        lines.push(format!("sandbox_{dir}: empty"));
                    } else {
                        let shown: Vec<String> = names.iter().take(20).cloned().collect();
                        let more = if names.len() > 20 {
                            format!(" (+{} more)", names.len() - 20)
                        } else {
                            String::new()
                        };
                        lines.push(format!("sandbox_{dir}: {}{}", shown.join(", "), more));
                    }
                }
                Err(_) => lines.push(format!("sandbox_{dir}: unavailable")),
            }
        }
        lines.join("\n")
    }
}

fn sanitize_filename(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("export filename is empty".to_string());
    }
    let invalid = |c: char| {
        c.is_control()
            || matches!(
                c,
                '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'
            )
    };
    if trimmed.chars().any(invalid) {
        return Err(format!(
            "export filename contains invalid characters: {trimmed}"
        ));
    }
    let name = trimmed.trim_end_matches(['.', ' ']).to_string();
    if name.is_empty() || name == "." || name == ".." {
        return Err(format!("export filename is invalid: {trimmed}"));
    }
    let base = name
        .split('.')
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit());
    if reserved {
        return Err(format!("export filename is a reserved device name: {trimmed}"));
    }
    Ok(name)
}
