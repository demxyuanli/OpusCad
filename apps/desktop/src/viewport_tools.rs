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
    ImportFormat, LoftSection, MirrorPlane, Plane, RevolveAxis, SketchConstraint,
};
use harness_plugin::PluginRegistry;
use harness_viz::{parse_display_mode, SceneId, ViewportHost};

use crate::document::{DocumentState, HistoryDirection};

mod checkpoint;
mod state;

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

    fn set_parameter(
        &mut self,
        name: &str,
        expression: &str,
    ) -> Result<(CadBuild, String), String> {
        let mut next = self.current_document()?;
        let value = next.set_parameter(name, expression)?;
        let detail = harness_agent::tool_parameters::parameter_set_detail(
            name, expression, value, &next,
        );
        let build = self.commit_and_present(next)?;
        Ok((build, detail))
    }

    fn remove_parameter(&mut self, name: &str) -> Result<(CadBuild, String), String> {
        let mut next = self.current_document()?;
        next.remove_parameter(name)?;
        let detail = harness_agent::tool_parameters::parameter_delete_detail(name, &next);
        let build = self.commit_and_present(next)?;
        Ok((build, detail))
    }

    fn list_parameters(&self) -> Result<String, String> {
        let document = self.current_document()?;
        Ok(harness_agent::tool_parameters::parameters_report(&document))
    }

    fn bind_feature_parameter(
        &mut self,
        target: &FeatureTarget,
        parameter: &str,
        expression: &str,
    ) -> Result<(CadBuild, String), String> {
        let parameter = parameter.trim();
        let mut next = self.current_document()?;
        let index = next.bind_feature_parameter(target, parameter, expression)?;
        let feature_id = next
            .feature_ids()
            .get(index - 1)
            .cloned()
            .unwrap_or_default();
        let value = harness_agent::tool_parameters::binding_value(expression, &next)?;
        let detail = harness_agent::tool_parameters::binding_change_detail(
            index, &feature_id, parameter, expression.trim(), value, &next,
        );
        let build = self.commit_and_present(next)?;
        Ok((build, detail))
    }

    fn unbind_feature_parameter(
        &mut self,
        target: &FeatureTarget,
        parameter: &str,
    ) -> Result<(CadBuild, String), String> {
        let parameter = parameter.trim();
        let mut next = self.current_document()?;
        let index = next.resolve_feature(target)?;
        let feature_id = next
            .feature_ids()
            .get(index - 1)
            .cloned()
            .unwrap_or_default();
        let value = match next
            .bindings()
            .iter()
            .find(|item| item.feature == feature_id && item.parameter == parameter)
        {
            Some(binding) => harness_cad::expr::evaluate(
                &binding.expression,
                next.parameter_values(),
            )?,
            None => {
                return Err(format!(
                    "feature {feature_id} parameter '{parameter}' is not bound"
                ));
            }
        };
        next.unbind_feature_parameter(target, parameter)?;
        let detail = harness_agent::tool_parameters::unbind_detail(
            index, &feature_id, parameter, value, &next,
        );
        let build = self.commit_and_present(next)?;
        Ok((build, detail))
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

    fn extrude(
        &mut self,
        plane: Plane,
        profile: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        constraints: Vec<SketchConstraint>,
        operation: BooleanOp,
        height: f64,
        deflection: f64,
    ) -> Result<CadBuild, String> {
        if let Some(mut document) = self.documents.current()? {
            document.apply_extrude_with(plane, profile, holes, constraints, operation, height)?;
            return self.commit_and_present(document);
        }
        let document = CadDocument::from_extrude_with(
            plane, profile, holes, constraints, operation, height, deflection,
        )?;
        self.commit_and_present(document)
    }

    fn revolve(
        &mut self,
        plane: Plane,
        profile: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        constraints: Vec<SketchConstraint>,
        operation: BooleanOp,
        axis: RevolveAxis,
        angle_deg: f64,
        deflection: f64,
    ) -> Result<CadBuild, String> {
        if let Some(mut document) = self.documents.current()? {
            document.apply_revolve_with(
                plane, profile, holes, constraints, operation, axis, angle_deg,
            )?;
            return self.commit_and_present(document);
        }
        let document = CadDocument::from_revolve_with(
            plane,
            profile,
            holes,
            constraints,
            operation,
            axis,
            angle_deg,
            deflection,
        )?;
        self.commit_and_present(document)
    }

    fn loft(
        &mut self,
        plane: Plane,
        sections: Vec<LoftSection>,
        operation: BooleanOp,
        ruled: bool,
        deflection: f64,
    ) -> Result<CadBuild, String> {
        if let Some(mut document) = self.documents.current()? {
            document.apply_loft_with(plane, sections, operation, ruled)?;
            return self.commit_and_present(document);
        }
        let document =
            CadDocument::from_loft_with(plane, sections, operation, ruled, deflection)?;
        self.commit_and_present(document)
    }

    fn path_sweep(
        &mut self,
        plane: Plane,
        profile: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        constraints: Vec<SketchConstraint>,
        path: Vec<[f64; 2]>,
        operation: BooleanOp,
        ruled: bool,
        deflection: f64,
    ) -> Result<CadBuild, String> {
        if let Some(mut document) = self.documents.current()? {
            document.apply_path_sweep(
                plane, profile, holes, constraints, path, operation, ruled,
            )?;
            return self.commit_and_present(document);
        }
        let document = CadDocument::from_path_sweep_with(
            plane, profile, holes, constraints, path, operation, ruled, deflection,
        )?;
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
        state::state_summary(self)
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
