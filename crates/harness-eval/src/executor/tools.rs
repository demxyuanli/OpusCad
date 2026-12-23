//! ToolExecutor implementation and sandbox file helpers for the headless executor.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use base64::Engine as _;
use harness_agent::tools::{CaptureOutput, CAPTURE_RENDER_REAL, CAPTURE_RENDER_SIMULATED};
use harness_agent::{ApprovalDecision, ApprovalRequest, ToolExecutor};
use harness_cad::{
    face_measurements, face_mesh_metrics, face_report, measure_shape, section_report,
    topology_report, BooleanOp, BooleanOperand, CadBuild, CadDocument, CadSpec, DocumentHistory,
    ExportFormat, FeatureEdit, FeatureTarget, ImportFormat, LocalFrame, LoftSection, MirrorPlane,
    Plane, RevolveAxis, SelectionTarget, SketchConstraint, SketchEntity,
};
use harness_plugin::PluginRegistry;

use super::{ApprovalPolicy, CaptureRecord, FaultTarget, HeadlessExecutor, HistoryDirection};

const DISPLAY_MODES: [&str; 6] = [
    "shaded_with_edges",
    "shaded",
    "wireframe",
    "hidden_line",
    "flat",
    "flat_with_edge",
];
const EXAMPLE_SCENES: [&str; 3] = ["pbr_showcase", "rotating_cube", "hello_scene"];

const TINY_PNG_BASE64: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

impl HeadlessExecutor {
    fn resolve_face_target(
        &self,
        selection_id: Option<&str>,
        face_id: Option<u32>,
    ) -> Result<SelectionTarget, String> {
        let document = self.current_document()?;
        let document_id = document.document_id().to_string();
        let revision_id = document.revision_id();
        if let Some(requested) = selection_id.map(str::trim).filter(|id| !id.is_empty()) {
            let Some(target) = self.selection.as_ref() else {
                return Err(format!(
                    "stale_selection: selection '{requested}' is no longer active; click the face again on revision {revision_id}"
                ));
            };
            if target.selection_id != requested {
                return Err(format!(
                    "stale_selection: selection_id '{requested}' does not match the active selection '{}'",
                    target.selection_id
                ));
            }
            if !target.matches_scope(&document_id, revision_id) {
                return Err(format!(
                    "stale_selection: selection '{}' targets {}@{} but the active document is {}@{}",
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
            return Ok(target.clone());
        }
        if let Some(explicit) = face_id {
            face_report(document.shape(), explicit as usize, document.deflection())?;
            let build = document.to_build()?;
            let centroid = face_mesh_metrics(&build.mesh, &build.parts, explicit)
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
        match self.selection.as_ref() {
            Some(target) if target.matches_scope(&document_id, revision_id) => Ok(target.clone()),
            Some(target) => Err(format!(
                "stale_selection: active selection '{}' targets {}@{} but the active document is {}@{}",
                target.selection_id, target.document_id, target.revision_id, document_id, revision_id
            )),
            None => Err(format!(
                "missing_selection: no face is selected on {}@{revision_id}; pass a selection_id or face_id",
                document_id
            )),
        }
    }
}

impl ToolExecutor for HeadlessExecutor {
    fn build_cad(&mut self, spec: &CadSpec) -> Result<CadBuild, String> {
        if let Some(message) = self.take_fault(FaultTarget::Build) {
            return Err(message);
        }
        let document = CadDocument::from_spec(*spec)?;
        self.commit_and_present(document)
    }

    fn set_display_mode(&mut self, mode: &str) -> Result<String, String> {
        if !DISPLAY_MODES.contains(&mode) {
            return Err(format!("unknown display mode: {mode}"));
        }
        Ok(format!("Display mode set to {mode}."))
    }

    fn reset_camera(&mut self) -> Result<String, String> {
        Ok("Camera framing reset.".to_string())
    }

    fn load_example(&mut self, scene: &str) -> Result<String, String> {
        if !EXAMPLE_SCENES.contains(&scene) {
            return Err(format!("unknown scene: {scene}"));
        }
        Ok(format!("Loaded example scene '{scene}'."))
    }

    fn boolean(&mut self, op: BooleanOp, operand: &BooleanOperand) -> Result<CadBuild, String> {
        if let Some(message) = self.take_fault(FaultTarget::Boolean) {
            return Err(message);
        }
        let mut next = self.current_document()?;
        next.apply_boolean(op, operand)?;
        self.commit_and_present(next)
    }

    fn transform(
        &mut self,
        translate: [f64; 3],
        rotate_deg: [f64; 3],
    ) -> Result<CadBuild, String> {
        if let Some(message) = self.take_fault(FaultTarget::Transform) {
            return Err(message);
        }
        let mut next = self.current_document()?;
        next.apply_transform(translate, rotate_deg)?;
        self.commit_and_present(next)
    }

    fn fillet(&mut self, radius: f64, edges: &[usize]) -> Result<CadBuild, String> {
        if let Some(message) = self.take_fault(FaultTarget::Fillet) {
            return Err(message);
        }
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
            .current
            .clone()
            .ok_or_else(|| "no active CAD model to export".to_string())?;
        let file_name =
            harness_agent::path_policy::export_file_name(filename, format.extension())?;
        let path =
            harness_agent::path_policy::resolve_export_target(&self.root, &file_name)?;
        let info = document.export(format, &path, deflection)?;
        Ok(format!(
            "exported: {}\nformat: {}\npath: exports/{}\nbytes: {}",
            file_name, info.format, file_name, info.bytes
        ))
    }

    fn import_file(
        &mut self,
        path: &str,
        format: Option<ImportFormat>,
        deflection: f64,
    ) -> Result<CadBuild, String> {
        if let Some(message) = self.take_fault(FaultTarget::Import) {
            return Err(message);
        }
        let resolved = self.resolve_sandbox_file(path)?;
        let format = format
            .or_else(|| ImportFormat::from_path(&resolved))
            .ok_or_else(|| {
                "cannot infer import format from the file extension; use .step, .stp, or .brep"
                    .to_string()
            })?;
        let stored_path = resolved
            .strip_prefix(&self.root)
            .ok()
            .map(|relative| relative.to_string_lossy().replace('\\', "/"));
        let imported = harness_cad::import_shape(&resolved, Some(format))?;
        let document =
            CadDocument::from_import(imported, deflection, stored_path, Some(format))?;
        self.commit_and_present(document)
    }

    fn history(&self) -> Result<DocumentHistory, String> {
        Ok(self.history_snapshot())
    }

    fn undo(&mut self) -> Result<CadBuild, String> {
        self.step_history(HistoryDirection::Undo)
    }

    fn redo(&mut self) -> Result<CadBuild, String> {
        self.step_history(HistoryDirection::Redo)
    }

    fn edit_feature(
        &mut self,
        target: &FeatureTarget,
        edit: &FeatureEdit,
    ) -> Result<(usize, CadBuild), String> {
        if let Some(message) = self.take_fault(FaultTarget::EditFeature) {
            return Err(message);
        }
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
        if let Some(message) = self.take_fault(FaultTarget::Build) {
            return Err(message);
        }
        let document = CadDocument::from_wedge(dx, dy, dz, ltx, deflection)?;
        self.commit_and_present(document)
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
        if let Some(message) = self.take_fault(FaultTarget::Build) {
            return Err(message);
        }
        if let Some(mut next) = self.current.clone() {
            next.apply_extrude_sketch(
                plane, profile, holes, constraints, entities, hole_entities, frame, operation,
                height,
            )?;
            return self.commit_and_present(next);
        }
        let document = CadDocument::from_extrude_sketch(
            plane, profile, holes, constraints, entities, hole_entities, frame, operation, height,
            deflection,
        )?;
        self.commit_and_present(document)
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
        if let Some(message) = self.take_fault(FaultTarget::Build) {
            return Err(message);
        }
        if let Some(mut next) = self.current.clone() {
            next.apply_revolve_sketch(
                plane, profile, holes, constraints, entities, hole_entities, frame, operation,
                axis, angle_deg,
            )?;
            return self.commit_and_present(next);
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
        self.commit_and_present(document)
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
        if let Some(message) = self.take_fault(FaultTarget::Build) {
            return Err(message);
        }
        if let Some(mut next) = self.current.clone() {
            next.apply_loft_framed(plane, sections, frame, operation, ruled)?;
            return self.commit_and_present(next);
        }
        let document =
            CadDocument::from_loft_framed(plane, sections, frame, operation, ruled, deflection)?;
        self.commit_and_present(document)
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
        if let Some(message) = self.take_fault(FaultTarget::Build) {
            return Err(message);
        }
        if let Some(mut next) = self.current.clone() {
            next.apply_path_sweep_sketch(
                plane, profile, holes, constraints, entities, hole_entities, path_entities, frame,
                path, operation, ruled,
            )?;
            return self.commit_and_present(next);
        }
        let document = CadDocument::from_path_sweep_sketch(
            plane, profile, holes, constraints, entities, hole_entities, path_entities, frame,
            path, operation, ruled, deflection,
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

    fn face_measure(
        &mut self,
        selection_id: Option<&str>,
        face_id: Option<u32>,
    ) -> Result<String, String> {
        if let Some(message) = self.take_fault(FaultTarget::Measure) {
            return Err(message);
        }
        let target = self.resolve_face_target(selection_id, face_id)?;
        let document = self.current_document()?;
        let report = face_report(document.shape(), target.face_id as usize, document.deflection())?;
        let build = document.to_build()?;
        let measurements = face_measurements(&report, "");
        self.refresh_evidence_with_target(&build, Some(&target), &measurements);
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
        let target = self.resolve_face_target(selection_id, face_id)?;
        let mut next = self.current_document()?;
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
        let build =
            self.commit_and_present_with_target(next, Some(target.clone()), &extra_measurements)?;
        Ok((build, target))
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
        if let Some(message) = self.take_fault(FaultTarget::Measure) {
            return Err(message);
        }
        let document = self.current_document()?;
        measure_shape(document.shape(), document.deflection(), document.meta())
    }

    fn topology(&mut self, limit: usize) -> Result<String, String> {
        if let Some(message) = self.take_fault(FaultTarget::Topology) {
            return Err(message);
        }
        let document = self.current_document()?;
        Ok(topology_report(document.shape(), limit))
    }

    fn section(&self, axis: &str, position: f64) -> Result<String, String> {
        let document = self.current_document()?;
        section_report(document.shape(), axis, position)
    }

    fn set_standard_view(&mut self, view: &str) -> Result<String, String> {
        let key = view.trim().to_ascii_lowercase();
        if !matches!(
            key.as_str(),
            "top" | "bottom" | "front" | "back" | "left" | "right" | "iso"
        ) {
            return Err(format!("unknown standard view: {view}"));
        }
        Ok(format!("Standard view set to {key}."))
    }

    fn capture_viewport(
        &mut self,
        width: u32,
        height: u32,
    ) -> Result<CaptureOutput, String> {
        if let Some(message) = self.take_fault(FaultTarget::Capture) {
            return Err(message);
        }
        if self.current.is_none() {
            return Err("no active CAD model to capture".to_string());
        }
        let dir = self.root.join("captures");
        fs::create_dir_all(&dir)
            .map_err(|err| format!("failed to create captures directory: {err}"))?;
        if let Some(error) = self.viewport_error.clone() {
            return Err(format!(
                "real viewport capture requested via OPUSCAD_EVAL_CAPTURE_HWND but the viewport host is unavailable: {error}"
            ));
        }
        if let Some(host) = self.viewport_host.as_ref() {
            let document = self.current_document()?;
            let build = document.to_build()?;
            if !build.verification.passed {
                return Err(format!(
                    "geometry verification failed: {}",
                    build.verification.summary()
                ));
            }
            host.set_cad_build(Arc::new(build))?;
            let frame = host.capture_png(width, height)?;
            self.capture_seq += 1;
            let name = format!("capture-{:03}.png", self.capture_seq);
            fs::write(dir.join(&name), &frame.png)
                .map_err(|err| format!("failed to write capture image: {err}"))?;
            let reason = "rustcoin3d offscreen render via OPUSCAD_EVAL_CAPTURE_HWND";
            let encoded = base64::engine::general_purpose::STANDARD.encode(&frame.png);
            let capture_path = format!("captures/{name}");
            self.captures.push(CaptureRecord {
                width: frame.width,
                height: frame.height,
                bytes: frame.png.len(),
                render_mode: CAPTURE_RENDER_REAL.to_string(),
                render_reason: reason.to_string(),
                capture_path: capture_path.clone(),
            });
            return Ok(CaptureOutput::real(
                format!(
                    "captured: yes\nwidth: {}\nheight: {}\ncapture_path: {capture_path}\nformat: png\nbytes: {}\ncapture_mode: {CAPTURE_RENDER_REAL}\ncapture_reason: {reason}",
                    frame.width,
                    frame.height,
                    frame.png.len()
                ),
                Some(format!("data:image/png;base64,{encoded}")),
                reason,
            ));
        }
        self.capture_seq += 1;
        let name = format!("capture-{:03}.png", self.capture_seq);
        let png: &[u8] = &[
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49,
            0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06,
            0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44,
            0x41, 0x54, 0x78, 0x9C, 0x63, 0xFC, 0xCF, 0xC0, 0x50, 0x0F, 0x00, 0x04, 0x85,
            0x01, 0x80, 0x84, 0xA9, 0x8C, 0x21, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
            0x44, 0xAE, 0x42, 0x60, 0x82,
        ];
        fs::write(dir.join(&name), png)
            .map_err(|err| format!("failed to write capture image: {err}"))?;
        let reason = "headless evaluator has no viewport host; fixed 1x1 placeholder PNG (set OPUSCAD_EVAL_CAPTURE_HWND to a viewport parent window handle for real rustcoin3d capture)";
        let capture_path = format!("captures/{name}");
        self.captures.push(CaptureRecord {
            width: 1,
            height: 1,
            bytes: png.len(),
            render_mode: CAPTURE_RENDER_SIMULATED.to_string(),
            render_reason: reason.to_string(),
            capture_path: capture_path.clone(),
        });
        Ok(CaptureOutput::simulated(
            format!(
                "captured: yes\nwidth: 1\nheight: 1\nrequested_width: {width}\nrequested_height: {height}\ncapture_path: {capture_path}\nformat: png\nbytes: {}\ncapture_mode: {CAPTURE_RENDER_SIMULATED}\ncapture_reason: {reason}",
                png.len()
            ),
            Some(TINY_PNG_BASE64.to_string()),
            reason,
        ))
    }

    fn plugins(&self) -> PluginRegistry {
        self.plugins.clone()
    }

    fn session_root(&self) -> Option<PathBuf> {
        Some(self.root.join("sessions"))
    }

    fn save_checkpoint(&mut self, id: &str) -> Result<(), String> {
        if let Some(message) = self.take_fault(FaultTarget::Checkpoint) {
            return Err(message);
        }
        self.checkpoints
            .insert(id.to_string(), self.current.clone());
        Ok(())
    }

    fn rewind_checkpoint(&mut self, id: &str) -> Result<Option<CadBuild>, String> {
        let snapshot = self
            .checkpoints
            .get(id)
            .cloned()
            .ok_or_else(|| format!("checkpoint '{id}' was not saved"))?;
        let build = match &snapshot {
            Some(document) => {
                let build = document.to_build()?;
                if !build.verification.passed {
                    self.verification_failures += 1;
                    return Err(format!(
                        "geometry verification failed: {}",
                        build.verification.summary()
                    ));
                }
                Some(build)
            }
            None => None,
        };
        if let Some(message) = self.take_fault(FaultTarget::ViewportAck) {
            return Err(format!("viewport ACK rejected restored revision: {message}"));
        }
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.current = snapshot;
        match build {
            Some(build) => {
                self.refresh_evidence(&build);
                Ok(Some(build))
            }
            None => {
                self.last_build = None;
                self.evidence = None;
                Ok(None)
            }
        }
    }

    fn checkpoint_scope(&self) -> Option<(String, String, u64)> {
        self.current.as_ref().map(|document| {
            (
                "e2e-tab".to_string(),
                document.document_id().to_string(),
                document.revision_id(),
            )
        })
    }

    fn active_evidence(&self) -> Option<harness_cad::EvidenceBundle> {
        HeadlessExecutor::active_evidence(self)
    }

    fn state_summary(&self) -> String {
        let mut lines = Vec::new();
        if let Some(document) = self.current.as_ref() {
            lines.push(format!(
                "document_identity: {}@{} tab=e2e-tab",
                document.document_id(),
                document.revision_id()
            ));
            lines.push(format!(
                "active_model: {} (kind: {}, source: {})",
                document.meta().label,
                document.meta().kind,
                document.meta().source
            ));
            lines.push(format!("active_unit: {}", document.unit().as_str()));
        } else {
            lines.push("document_identity: none".to_string());
            lines.push("active_model: none".to_string());
        }
        lines.push(self.selection_summary());
        lines.join("\n")
    }

    fn selection_summary(&self) -> String {
        let Some(target) = self.selection.as_ref() else {
            return "selection: none".to_string();
        };
        let scope_matches = self
            .current
            .as_ref()
            .map(|document| target.matches_scope(document.document_id(), document.revision_id()))
            .unwrap_or(false);
        let mut lines = vec![
            format!("selection: {}", target.describe()),
            format!(
                "selection_target: kind={} face_id={} selection_id={} node={} document={} revision={}",
                target.kind,
                target.face_id,
                target.selection_id,
                target.node_id,
                target.document_id,
                target.revision_id
            ),
        ];
        if scope_matches {
            lines.push("selection_tools: geometry_face_measure / geometry_face_shell accept this selection_id while the document revision is unchanged; fail closed after a mutation.".to_string());
        } else {
            lines.push("selection_status: stale (target revision differs from the active document revision; re-pick the face before using face tools)".to_string());
        }
        lines.join("\n")
    }

    fn save_project(&mut self, filename: &str) -> Result<String, String> {
        if let Some(message) = self.take_fault(FaultTarget::SaveProject) {
            return Err(message);
        }
        let document = self.current_document()?;
        let file_name = project_file_name(filename)?;
        let target =
            harness_agent::path_policy::resolve_project_save_target(&self.root, &file_name)?;
        let info = document.save_project(&target)?;
        Ok(format!(
            "saved_project: {}\npath: projects/{}\nfeatures: {}\nbytes: {}",
            file_name, file_name, info.feature_count, info.bytes
        ))
    }

    fn load_project(&mut self, filename: &str) -> Result<CadBuild, String> {
        if let Some(message) = self.take_fault(FaultTarget::LoadProject) {
            return Err(message);
        }
        let resolved = self.resolve_project_path(filename)?;
        let document = CadDocument::load_project(&resolved, Some(&self.root))?;
        self.commit_and_present(document)
    }

    fn request_approval(&mut self, _request: &ApprovalRequest) -> Result<ApprovalDecision, String> {
        self.approval_requests += 1;
        if let Some(message) = self.take_fault(FaultTarget::Approval) {
            return Err(message);
        }
        match self.approval_policy {
            ApprovalPolicy::ApproveAll => Ok(ApprovalDecision::Approved),
            ApprovalPolicy::DenyAll => {
                self.denied_approvals += 1;
                Ok(ApprovalDecision::deny("denied by benchmark policy"))
            }
            ApprovalPolicy::DenySecondHighRisk => {
                if self.approval_requests >= 2 {
                    self.denied_approvals += 1;
                    Ok(ApprovalDecision::deny(
                        "secondary confirmation denied by benchmark policy",
                    ))
                } else {
                    Ok(ApprovalDecision::Approved)
                }
            }
        }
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

fn project_file_name(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("project name is empty".to_string());
    }
    let base = sanitize_filename(trimmed).map_err(|err| {
        err.replace("export filename", "project name")
            .replace("export", "project")
    })?;
    let lower = base.to_ascii_lowercase();
    if lower.ends_with(harness_cad::PROJECT_EXTENSION)
        || lower.ends_with(harness_cad::LEGACY_PROJECT_EXTENSION)
    {
        Ok(base)
    } else {
        Ok(format!("{base}{}", harness_cad::PROJECT_EXTENSION))
    }
}
