//! Tool executor that forwards geometry and viewport actions to the render host.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine as _;
use harness_agent::tools::CaptureOutput;
use harness_agent::{ApprovalDecision, ApprovalRequest, ToolExecutor};
use harness_ai::CancelToken;
use harness_cad::{
    face_measurements, face_report, measure_shape, section_report, topology_report, BooleanOp,
    BooleanOperand,
    CadBuild, CadDocument, CadSpec, DocumentHistory, EvidenceTarget, ExportFormat, FeatureEdit,
    FeatureTarget, ImportFormat, LocalFrame, LoftSection, Measurement, MirrorPlane, Plane,
    RevolveAxis, SelectionTarget, SketchConstraint, SketchEntity,
};
use harness_plugin::PluginRegistry;
use harness_viz::{parse_display_mode, SceneId, ViewportHost};

use crate::document::{stale_revision_message, DocumentState, HistoryDirection};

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
    /// Expected active document identity captured at the start of a model
    /// iteration; `None` disables the stale check (direct UI or rewind paths).
    expected_identity: Option<Option<(String, u64)>>,
    cancel: Option<CancelToken>,
    egress: harness_ai::EgressPolicy,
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
            expected_identity: None,
            cancel: None,
            egress: harness_ai::EgressPolicy::default(),
        }
    }

    pub fn set_egress(&mut self, egress: harness_ai::EgressPolicy) {
        self.egress = egress;
    }

    fn check_cancel(&self) -> Result<(), String> {
        match &self.cancel {
            Some(token) => token.check(),
            None => Ok(()),
        }
    }

    fn check_expected_identity(&self) -> Result<(), String> {
        let Some(expected) = self.expected_identity.as_ref() else {
            return Ok(());
        };
        let current = self.documents.active_identity()?;
        if expected != &current {
            return Err(stale_revision_message(expected.as_ref(), current.as_ref()));
        }
        Ok(())
    }

    /// Run a document write transaction: validate expected_revision, hold the
    /// operation lock only for the prepare -> verify -> present -> commit
    /// window, then refresh the expected identity for the next tool call.
    fn mutation<T>(
        &mut self,
        action: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        self.check_cancel()?;
        self.check_expected_identity()?;
        let documents = Arc::clone(&self.documents);
        let _op = documents.lock_operation();
        self.check_cancel()?;
        self.check_expected_identity()?;
        let result = action(self);
        drop(_op);
        if result.is_ok() && self.expected_identity.is_some() {
            if let Ok(current) = self.documents.active_identity() {
                self.expected_identity = Some(current);
            }
        }
        result
    }

    fn with_host<T>(
        &self,
        action: impl FnOnce(&ViewportHost) -> Result<T, String>,
    ) -> Result<T, String> {
        let guard = self
            .host
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(host) = guard.as_ref() else {
            return Err("viewport host is not ready".to_string());
        };
        action(host)
    }

    fn present(&self, build: &CadBuild) -> Result<(), String> {
        self.with_host(|host| host.set_cad_build(Arc::new(build.clone())))
    }

    fn present_to_host(
        host: &Arc<Mutex<Option<ViewportHost>>>,
        build: &CadBuild,
    ) -> Result<(), String> {
        let guard = host
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(host) = guard.as_ref() else {
            return Err("viewport host is not ready".to_string());
        };
        host.set_cad_build(Arc::new(build.clone()))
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
        self.commit_and_present_with_source(document, harness_cad::EVIDENCE_SOURCE_STORED)
    }

    fn commit_and_present_with_source(
        &self,
        document: CadDocument,
        source: &str,
    ) -> Result<CadBuild, String> {
        self.check_cancel()?;
        self.documents
            .commit_transaction_with_source(document, source, |build| {
                self.check_cancel()?;
                self.present_verified(build)
            })
    }

    fn commit_and_present_target(
        &self,
        document: CadDocument,
        target: EvidenceTarget,
        extra_measurements: &[Measurement],
    ) -> Result<CadBuild, String> {
        self.check_cancel()?;
        self.documents
            .commit_transaction_with_target(
                document,
                harness_cad::EVIDENCE_SOURCE_STORED,
                target,
                extra_measurements,
                |build| {
                    self.check_cancel()?;
                    self.present_verified(build)
                },
            )
    }

    fn active_selection(&self) -> Option<SelectionTarget> {
        self.host
            .lock()
            .ok()
            .and_then(|guard| guard.as_ref().map(|host| host.selection_target()))
            .flatten()
    }

    fn resolve_face_target(
        &self,
        selection_id: Option<&str>,
        face_id: Option<u32>,
    ) -> Result<SelectionTarget, String> {
        let document = self.current_document()?;
        let document_id = document.document_id().to_string();
        let revision_id = document.revision_id();
        let active = self.active_selection();
        if let Some(requested) = selection_id.map(str::trim).filter(|id| !id.is_empty()) {
            let Some(target) = active else {
                return Err(format!(
                    "stale_selection: selection '{requested}' is no longer active in the viewport; click the face again on revision {revision_id}"
                ));
            };
            if target.selection_id != requested {
                return Err(format!(
                    "stale_selection: selection_id '{requested}' does not match the active viewport selection '{}'",
                    target.selection_id
                ));
            }
            if !target.matches_scope(&document_id, revision_id) {
                return Err(format!(
                    "stale_selection: selection '{}' targets {}@{} but the active document is {}@{}; click the face again",
                    target.selection_id, target.document_id, target.revision_id, document_id, revision_id
                ));
            }
            if let Some(explicit) = face_id {
                if explicit != target.face_id {
                    return Err(format!(
                        "stale_selection: face_id {explicit} does not match selected face {}",
                        target.face_id
                    ));
                }
            }
            return Ok(target);
        }
        if let Some(explicit) = face_id {
            face_report(document.shape(), explicit as usize, document.deflection())?;
            let build = document.to_build()?;
            let centroid = harness_cad::face_mesh_metrics(&build.mesh, &build.parts, explicit)
                .map(|(_, centroid, _)| centroid)
                .unwrap_or([0.0; 3]);
            return Ok(SelectionTarget::face(
                &document_id,
                revision_id,
                "document",
                explicit,
                centroid,
                [0.0; 3],
                None,
            ));
        }
        match active {
            Some(target) if target.matches_scope(&document_id, revision_id) => Ok(target),
            Some(target) => Err(format!(
                "stale_selection: active selection '{}' targets {}@{} but the active document is {}@{}; click the face again",
                target.selection_id, target.document_id, target.revision_id, document_id, revision_id
            )),
            None => Err(format!(
                "missing_selection: no face is selected on {}@{revision_id}; click a face in the viewport or pass face_id",
                document_id
            )),
        }
    }

    fn restore_checkpoint_present(&self, id: &str) -> Result<Option<CadBuild>, String> {
        let previous = self.documents.current().ok().flatten();
        let mut build = None;
        let result = self
            .documents
            .restore_checkpoint_with(id, |restored| match restored {
                Some(document) => {
                    let restored_build = document.to_build()?;
                    self.present_verified(&restored_build)?;
                    build = Some(restored_build);
                    Ok(())
                }
                None => {
                    self.with_host(|host| host.clear_cad())?;
                    Ok(())
                }
            });
        if let Err(err) = result {
            if let Some(previous) = previous {
                if let Ok(previous_build) = previous.to_build() {
                    let _ = self.present_verified(&previous_build);
                }
            }
            return Err(err);
        }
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
        let spec = *spec;
        self.mutation(move |tools| {
            let document = CadDocument::from_spec(spec)?;
            tools.commit_and_present(document)
        })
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
        let operand = operand.clone();
        self.mutation(move |tools| {
            let mut next = tools.current_document()?;
            next.apply_boolean(op, &operand)?;
            tools.commit_and_present(next)
        })
    }

    fn transform(
        &mut self,
        translate: [f64; 3],
        rotate_deg: [f64; 3],
    ) -> Result<CadBuild, String> {
        self.mutation(move |tools| {
            let mut next = tools.current_document()?;
            next.apply_transform(translate, rotate_deg)?;
            tools.commit_and_present(next)
        })
    }

    fn fillet(&mut self, radius: f64, edges: &[usize]) -> Result<CadBuild, String> {
        let edges = edges.to_vec();
        self.mutation(move |tools| {
            let mut next = tools.current_document()?;
            next.apply_fillet(radius, &edges)?;
            tools.commit_and_present(next)
        })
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
        let file_name = crate::sandbox::export_file_name(filename, format.extension())?;
        let path = crate::sandbox::resolve_export_path(&root, &file_name)?;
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
        self.check_cancel()?;
        self.check_expected_identity()?;
        let path = path.to_string();
        let root = self.ensure_sandbox()?;
        let resolved = self.resolve_import_path(&path)?;
        let format = format
            .or_else(|| ImportFormat::from_path(&resolved))
            .ok_or_else(|| {
                "format_error: cannot infer import format from the file extension; use .step, .stp, or .brep"
                    .to_string()
            })?;
        let stored_path = resolved
            .strip_prefix(&root)
            .ok()
            .map(|relative| relative.to_string_lossy().replace('\\', "/"));
        let source_label = stored_path.clone().unwrap_or_else(|| path.clone());
        self.documents.begin_import_task(
            &source_label,
            crate::document::import_state::DEFAULT_IMPORT_TIMEOUT_MS,
        )?;
        let result = (|| -> Result<CadBuild, String> {
            self.documents.update_import_task(
                crate::document::import_state::IMPORT_STATE_IMPORTING,
                "read",
                0.1,
                "Reading STEP/BREP geometry",
            )?;
            self.check_cancel()?;
            self.documents.check_import_abort()?;
            let docs = Arc::clone(&self.documents);
            let abort_docs = Arc::clone(&docs);
            let cancel = self.cancel.clone();
            let worker_result = docs.import_via_kernel_worker(
                &resolved,
                Some(format),
                harness_cad::Unit::Millimeter,
                deflection,
                || {
                    if let Some(token) = cancel.as_ref() {
                        token.check()?;
                    }
                    abort_docs.check_import_abort()
                },
            )?;
            self.documents.update_import_task(
                crate::document::import_state::IMPORT_STATE_IMPORTING,
                "convert",
                0.45,
                "Converting imported B-Rep shape",
            )?;
            self.check_cancel()?;
            self.documents.check_import_abort()?;
            let document = worker_result.to_document(stored_path, Some(format))?;
            self.documents.update_import_task(
                crate::document::import_state::IMPORT_STATE_MESHING,
                "mesh",
                0.65,
                "Tessellating and verifying geometry",
            )?;
            self.check_cancel()?;
            self.documents.check_import_abort()?;
            self.check_expected_identity()?;
            let documents = Arc::clone(&self.documents);
            let _op = documents.lock_operation();
            self.check_expected_identity()?;
            documents.update_import_task(
                crate::document::import_state::IMPORT_STATE_MESHING,
                "verify",
                0.85,
                "Publishing to viewport",
            )?;
            let host = Arc::clone(&self.host);
            let cancel = self.cancel.clone();
            let abort_documents = Arc::clone(&documents);
            let build = documents.commit_transaction_with_source(
                document,
                harness_cad::EVIDENCE_SOURCE_STORED,
                |build| {
                    if let Some(token) = cancel.as_ref() {
                        token.check()?;
                    }
                    abort_documents.check_import_abort()?;
                    Self::present_to_host(&host, build)
                },
            )?;
            drop(_op);
            if self.expected_identity.is_some() {
                if let Ok(current) = self.documents.active_identity() {
                    self.expected_identity = Some(current);
                }
            }
            Ok(build)
        })();
        match result {
            Ok(build) => {
                self.documents.finish_import_task(
                    crate::document::import_state::IMPORT_STATE_READY,
                    "Import ready",
                    None,
                );
                Ok(build)
            }
            Err(err) => {
                let cancelled = harness_ai::is_cancelled_message(&err)
                    || self.documents.import_state().state
                        == crate::document::import_state::IMPORT_STATE_CANCELLED;
                if cancelled {
                    self.documents.finish_import_task(
                        crate::document::import_state::IMPORT_STATE_CANCELLED,
                        "Import cancelled",
                        Some(&err),
                    );
                } else {
                    self.documents.finish_import_task(
                        crate::document::import_state::IMPORT_STATE_FAILED,
                        &err,
                        Some(&err),
                    );
                }
                Err(err)
            }
        }
    }

    fn history(&self) -> Result<DocumentHistory, String> {
        self.documents.history()
    }

    fn undo(&mut self) -> Result<CadBuild, String> {
        self.mutation(|tools| {
            tools
                .documents
                .step_with(HistoryDirection::Undo, |build| tools.present(build))
        })
    }

    fn redo(&mut self) -> Result<CadBuild, String> {
        self.mutation(|tools| {
            tools
                .documents
                .step_with(HistoryDirection::Redo, |build| tools.present(build))
        })
    }

    fn edit_feature(
        &mut self,
        target: &FeatureTarget,
        edit: &FeatureEdit,
    ) -> Result<(usize, CadBuild), String> {
        let target = target.clone();
        let edit = edit.clone();
        self.mutation(move |tools| {
            let mut next = tools.current_document()?;
            let index = next.edit_feature_target(&target, &edit)?;
            let build = tools.commit_and_present(next)?;
            Ok((index, build))
        })
    }

    fn set_parameter(
        &mut self,
        name: &str,
        expression: &str,
    ) -> Result<(CadBuild, String), String> {
        let name = name.to_string();
        let expression = expression.to_string();
        self.mutation(move |tools| {
            let mut next = tools.current_document()?;
            let value = next.set_parameter(&name, &expression)?;
            let detail = harness_agent::tool_parameters::parameter_set_detail(
                &name, &expression, value, &next,
            );
            let build = tools.commit_and_present(next)?;
            Ok((build, detail))
        })
    }

    fn remove_parameter(&mut self, name: &str) -> Result<(CadBuild, String), String> {
        let name = name.to_string();
        self.mutation(move |tools| {
            let mut next = tools.current_document()?;
            next.remove_parameter(&name)?;
            let detail = harness_agent::tool_parameters::parameter_delete_detail(&name, &next);
            let build = tools.commit_and_present(next)?;
            Ok((build, detail))
        })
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
        let target = target.clone();
        let parameter = parameter.trim().to_string();
        let expression = expression.to_string();
        self.mutation(move |tools| {
            let mut next = tools.current_document()?;
            let index = next.bind_feature_parameter(&target, &parameter, &expression)?;
            let feature_id = next
                .feature_ids()
                .get(index - 1)
                .cloned()
                .unwrap_or_default();
            let value = harness_agent::tool_parameters::binding_value(&expression, &next)?;
            let detail = harness_agent::tool_parameters::binding_change_detail(
                index,
                &feature_id,
                &parameter,
                expression.trim(),
                value,
                &next,
            );
            let build = tools.commit_and_present(next)?;
            Ok((build, detail))
        })
    }

    fn unbind_feature_parameter(
        &mut self,
        target: &FeatureTarget,
        parameter: &str,
    ) -> Result<(CadBuild, String), String> {
        let target = target.clone();
        let parameter = parameter.trim().to_string();
        self.mutation(move |tools| {
            let mut next = tools.current_document()?;
            let index = next.resolve_feature(&target)?;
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
            next.unbind_feature_parameter(&target, &parameter)?;
            let detail = harness_agent::tool_parameters::unbind_detail(
                index, &feature_id, &parameter, value, &next,
            );
            let build = tools.commit_and_present(next)?;
            Ok((build, detail))
        })
    }

    fn build_wedge(
        &mut self,
        dx: f64,
        dy: f64,
        dz: f64,
        ltx: f64,
        deflection: f64,
    ) -> Result<CadBuild, String> {
        self.mutation(move |tools| {
            let document = CadDocument::from_wedge(dx, dy, dz, ltx, deflection)?;
            tools.commit_and_present(document)
        })
    }

    fn extrude(
        &mut self,
        plane: Plane,
        profile: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        constraints: Vec<SketchConstraint>,
        entities: Vec<SketchEntity>,
        hole_entities: Vec<Vec<SketchEntity>>,
        frame: Option<LocalFrame>,
        operation: BooleanOp,
        height: f64,
        deflection: f64,
    ) -> Result<CadBuild, String> {
        self.mutation(move |tools| {
            if let Some(mut document) = tools.documents.current()? {
                document.apply_extrude_sketch(
                    plane, profile, holes, constraints, entities, hole_entities, frame,
                    operation, height,
                )?;
                return tools.commit_and_present(document);
            }
            let document = CadDocument::from_extrude_sketch(
                plane, profile, holes, constraints, entities, hole_entities, frame, operation,
                height, deflection,
            )?;
            tools.commit_and_present(document)
        })
    }

    fn revolve(
        &mut self,
        plane: Plane,
        profile: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        constraints: Vec<SketchConstraint>,
        entities: Vec<SketchEntity>,
        hole_entities: Vec<Vec<SketchEntity>>,
        frame: Option<LocalFrame>,
        operation: BooleanOp,
        axis: RevolveAxis,
        angle_deg: f64,
        deflection: f64,
    ) -> Result<CadBuild, String> {
        self.mutation(move |tools| {
            if let Some(mut document) = tools.documents.current()? {
                document.apply_revolve_sketch(
                    plane, profile, holes, constraints, entities, hole_entities, frame,
                    operation, axis, angle_deg,
                )?;
                return tools.commit_and_present(document);
            }
            let document = CadDocument::from_revolve_sketch(
                plane,
                profile,
                holes,
                constraints,
                entities,
                hole_entities,
                frame,
                operation,
                axis,
                angle_deg,
                deflection,
            )?;
            tools.commit_and_present(document)
        })
    }

    fn loft(
        &mut self,
        plane: Plane,
        sections: Vec<LoftSection>,
        frame: Option<LocalFrame>,
        operation: BooleanOp,
        ruled: bool,
        deflection: f64,
    ) -> Result<CadBuild, String> {
        self.mutation(move |tools| {
            if let Some(mut document) = tools.documents.current()? {
                document.apply_loft_framed(plane, sections, frame, operation, ruled)?;
                return tools.commit_and_present(document);
            }
            let document = CadDocument::from_loft_framed(
                plane, sections, frame, operation, ruled, deflection,
            )?;
            tools.commit_and_present(document)
        })
    }

    fn path_sweep(
        &mut self,
        plane: Plane,
        profile: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        constraints: Vec<SketchConstraint>,
        entities: Vec<SketchEntity>,
        hole_entities: Vec<Vec<SketchEntity>>,
        path_entities: Vec<SketchEntity>,
        frame: Option<LocalFrame>,
        path: Vec<[f64; 2]>,
        operation: BooleanOp,
        ruled: bool,
        deflection: f64,
    ) -> Result<CadBuild, String> {
        self.mutation(move |tools| {
            if let Some(mut document) = tools.documents.current()? {
                document.apply_path_sweep_sketch(
                    plane, profile, holes, constraints, entities, hole_entities, path_entities,
                    frame, path, operation, ruled,
                )?;
                return tools.commit_and_present(document);
            }
            let document = CadDocument::from_path_sweep_sketch(
                plane, profile, holes, constraints, entities, hole_entities, path_entities,
                frame, path, operation, ruled, deflection,
            )?;
            tools.commit_and_present(document)
        })
    }

    fn chamfer(&mut self, distance: f64, edges: &[usize]) -> Result<CadBuild, String> {
        let edges = edges.to_vec();
        self.mutation(move |tools| {
            let mut next = tools.current_document()?;
            next.apply_chamfer(distance, &edges)?;
            tools.commit_and_present(next)
        })
    }

    fn shell(&mut self, thickness: f64, opening_faces: &[usize]) -> Result<CadBuild, String> {
        let opening_faces = opening_faces.to_vec();
        self.mutation(move |tools| {
            let mut next = tools.current_document()?;
            next.apply_shell(thickness, &opening_faces)?;
            tools.commit_and_present(next)
        })
    }

    fn face_measure(
        &mut self,
        selection_id: Option<&str>,
        face_id: Option<u32>,
    ) -> Result<String, String> {
        let target = self.resolve_face_target(selection_id, face_id)?;
        let document = self.current_document()?;
        let report = face_report(document.shape(), target.face_id as usize, document.deflection())?;
        let measurements = harness_cad::face_measurements(&report, "");
        self.documents.record_face_target(&target, measurements)?;
        Ok(format!(
            "{report}\nselection_id: {}\ntarget_node: {}\ntarget_face_id: {}\ntarget_revision: {}\nface_measure: ok",
            target.selection_id, target.node_id, target.face_id, target.revision_id
        ))
    }

    fn face_shell(
        &mut self,
        selection_id: Option<&str>,
        face_id: Option<u32>,
        thickness: f64,
    ) -> Result<(CadBuild, SelectionTarget), String> {
        let selection_id = selection_id.map(str::to_string);
        self.mutation(move |tools| {
            let target = tools.resolve_face_target(selection_id.as_deref(), face_id)?;
            let mut next = tools.current_document()?;
            let face_index = target.face_id as usize;
            let before_face = face_report(next.shape(), face_index, next.deflection())?;
            let before_shape = measure_shape(next.shape(), next.deflection(), next.meta())?;
            let unit = next.unit().as_str().to_string();
            let mut extra_measurements = face_measurements(&before_face, "before_");
            extra_measurements.extend(harness_cad::shape_measurements(
                &before_shape,
                &unit,
                "before_",
            ));
            next.apply_shell(thickness, &[face_index])?;
            let after_shape = measure_shape(next.shape(), next.deflection(), next.meta())?;
            extra_measurements.extend(harness_cad::shape_measurements(
                &after_shape,
                &unit,
                "after_",
            ));
            let evidence_target = super::document::evidence_target_from_selection(&target);
            let build = tools.commit_and_present_target(next, evidence_target, &extra_measurements)?;
            Ok((build, target))
        })
    }

    fn pattern(
        &mut self,
        count: u32,
        translate: [f64; 3],
        rotate_deg: [f64; 3],
    ) -> Result<CadBuild, String> {
        self.mutation(move |tools| {
            let mut next = tools.current_document()?;
            next.apply_pattern(count, translate, rotate_deg)?;
            tools.commit_and_present(next)
        })
    }

    fn mirror(&mut self, plane: MirrorPlane, keep_original: bool) -> Result<CadBuild, String> {
        self.mutation(move |tools| {
            let mut next = tools.current_document()?;
            next.apply_mirror(plane, keep_original)?;
            tools.commit_and_present(next)
        })
    }

    fn sweep(
        &mut self,
        steps: u32,
        translate: [f64; 3],
        rotate_deg: [f64; 3],
    ) -> Result<CadBuild, String> {
        self.mutation(move |tools| {
            let mut next = tools.current_document()?;
            next.apply_sweep(steps, translate, rotate_deg)?;
            tools.commit_and_present(next)
        })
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
        let reason = "rustcoin3d offscreen viewport render";
        Ok(CaptureOutput::real(
            format!(
                "captured: yes\nwidth: {}\nheight: {}\ncapture_path: captures/{}\nformat: png\nbytes: {}\ncapture_mode: {}\ncapture_reason: {}",
                frame.width,
                frame.height,
                filename,
                frame.png.len(),
                harness_agent::tools::CAPTURE_RENDER_REAL,
                reason
            ),
            Some(format!("data:image/png;base64,{encoded}")),
            reason,
        ))
    }

    fn plugins(&self) -> PluginRegistry {
        self.plugins.clone()
    }

    fn save_checkpoint(&mut self, id: &str) -> Result<(), String> {
        let document = self.documents.current()?;
        let tab_id = self.documents.workspace()?.active_id;
        self.persist_checkpoint(id, tab_id, &document)?;
        let result = self.documents.save_checkpoint(id);
        let mut ids = harness_agent::logging::current_ids();
        ids.checkpoint_id = id.to_string();
        if let Some(document) = document.as_ref() {
            ids.document_id = document.document_id().to_string();
            ids.revision_id = document.revision_id();
        }
        ids.result = if result.is_ok() { "succeeded" } else { "failed" }.to_string();
        harness_agent::logging::set_current_ids(ids.clone());
        if result.is_ok() {
            harness_agent::logging::emit_event(
                "checkpoint.saved",
                &format!("checkpoint '{id}' saved"),
                &ids,
            );
        }
        result
    }

    fn checkpoint_scope(&self) -> Option<(String, String, u64)> {
        let workspace = self.documents.workspace().ok()?;
        let tab_id = workspace.active_id;
        let document = self.documents.current().ok()??;
        Some((
            tab_id.to_string(),
            document.document_id().to_string(),
            document.revision_id(),
        ))
    }

    fn active_evidence(&self) -> Option<harness_cad::EvidenceBundle> {
        self.documents.active_evidence().ok().flatten()
    }

    fn rewind_checkpoint(&mut self, id: &str) -> Result<Option<CadBuild>, String> {
        let id = id.to_string();
        self.mutation(move |tools| {
            let active_tab = tools.documents.workspace()?.active_id.to_string();
            if let Some(meta) = tools.checkpoint_meta(&id)? {
                if !meta.tab_id.trim().is_empty() && meta.tab_id != active_tab {
                    return Err(format!(
                        "checkpoint '{id}' belongs to document tab {}, but the active tab is {active_tab}; switch back to that tab before rewinding",
                        meta.tab_id
                    ));
                }
                if meta.status == harness_agent::session_db::CHECKPOINT_STATUS_FAILED {
                    return Err(format!(
                        "checkpoint '{id}' is marked failed and cannot be restored; choose another checkpoint or continue from the current state"
                    ));
                }
            }
            tools.set_checkpoint_status(&id, harness_agent::session_db::CHECKPOINT_STATUS_RESTORING)?;
            let outcome = match tools.restore_checkpoint_present(&id) {
                Err(err) if err.contains("was not saved") => match tools
                    .load_checkpoint(&id)
                    .and_then(|snapshot| {
                        tools.documents.set_checkpoint(&id, snapshot)?;
                        tools.restore_checkpoint_present(&id)
                    }) {
                    Ok(build) => Ok(build),
                    Err(err) => Err(err),
                },
                other => other,
            };
            match outcome {
                Ok(build) => {
                    tools.set_checkpoint_status(
                        &id,
                        harness_agent::session_db::CHECKPOINT_STATUS_SAVED,
                    )?;
                    Ok(build)
                }
                Err(err) => {
                    let _ = tools.set_checkpoint_status(
                        &id,
                        harness_agent::session_db::CHECKPOINT_STATUS_FAILED,
                    );
                    Err(err)
                }
            }
        })
    }

    fn session_root(&self) -> Option<PathBuf> {
        Some(self.sandbox_root.join("sessions"))
    }

    fn selection_summary(&self) -> String {
        if let Some(target) = self.active_selection() {
            return target.describe();
        }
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
        let target = crate::sandbox::resolve_project_save_target(&root, &file_name)?;
        let info = document.save_project(&target)?;
        Ok(format!(
            "saved_project: {}\npath: projects/{}\nfeatures: {}\nbytes: {}",
            file_name, file_name, info.feature_count, info.bytes
        ))
    }

    fn load_project(&mut self, filename: &str) -> Result<CadBuild, String> {
        let filename = filename.to_string();
        self.mutation(move |tools| {
            let root = tools.ensure_sandbox()?;
            let resolved = crate::sandbox::resolve_project_path(&root, &filename)?;
            let document = CadDocument::load_project(&resolved, Some(&root))?;
            tools.commit_and_present_with_source(document, harness_cad::EVIDENCE_SOURCE_RECOMPUTED)
        })
    }

    fn request_approval(&mut self, request: &ApprovalRequest) -> Result<ApprovalDecision, String> {
        let (sender, receiver) = mpsc::channel();
        self.approvals.register(request.id, sender)?;
        let timeout = Duration::from_secs(request.timeout_secs.max(1));
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(token) = &self.cancel {
                if token.is_cancelled() {
                    self.approvals.cancel(request.id);
                    return Ok(ApprovalDecision::deny(token.reason()));
                }
            }
            let now = Instant::now();
            if now >= deadline {
                self.approvals.cancel(request.id);
                return Ok(ApprovalDecision::deny(format!(
                    "approval timed out after {} seconds",
                    timeout.as_secs()
                )));
            }
            let wait = (deadline - now).min(Duration::from_millis(50));
            match receiver.recv_timeout(wait) {
                Ok(decision) => return Ok(decision),
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    self.approvals.cancel(request.id);
                    return Ok(ApprovalDecision::deny("approval channel closed"));
                }
            }
        }
    }

    fn state_summary(&self) -> String {
        state::state_summary(self)
    }

    fn begin_iteration(&mut self) {
        self.expected_identity = Some(self.documents.active_identity().ok().flatten());
    }

    fn set_cancel_token(&mut self, token: CancelToken) {
        self.cancel = Some(token);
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
