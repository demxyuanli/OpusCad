//! ToolExecutor implementation and sandbox file helpers for the headless executor.

use std::fs;

use harness_agent::{ApprovalDecision, ApprovalRequest, ToolExecutor};
use harness_cad::{
    measure_shape, section_report, topology_report, BooleanOp, BooleanOperand, CadBuild,
    CadDocument, CadSpec, DocumentHistory, ExportFormat, FeatureEdit, FeatureTarget,
    ImportFormat, LoftSection, MirrorPlane, Plane, RevolveAxis, SketchConstraint,
};
use harness_plugin::PluginRegistry;

use super::{ApprovalPolicy, FaultTarget, HeadlessExecutor, HistoryDirection};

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
        let base = sanitize_filename(filename)?;
        let suffix = format!(".{}", format.extension());
        let file_name = if base.to_ascii_lowercase().ends_with(&suffix) {
            base
        } else {
            format!("{base}{suffix}")
        };
        let path = self.root.join("exports").join(&file_name);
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
        operation: BooleanOp,
        height: f64,
        deflection: f64,
    ) -> Result<CadBuild, String> {
        if let Some(message) = self.take_fault(FaultTarget::Build) {
            return Err(message);
        }
        if let Some(mut next) = self.current.clone() {
            next.apply_extrude_with(plane, profile, holes, constraints, operation, height)?;
            return self.commit_and_present(next);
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
        if let Some(message) = self.take_fault(FaultTarget::Build) {
            return Err(message);
        }
        if let Some(mut next) = self.current.clone() {
            next.apply_revolve_with(
                plane, profile, holes, constraints, operation, axis, angle_deg,
            )?;
            return self.commit_and_present(next);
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
        if let Some(message) = self.take_fault(FaultTarget::Build) {
            return Err(message);
        }
        if let Some(mut next) = self.current.clone() {
            next.apply_loft_with(plane, sections, operation, ruled)?;
            return self.commit_and_present(next);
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
        if let Some(message) = self.take_fault(FaultTarget::Build) {
            return Err(message);
        }
        if let Some(mut next) = self.current.clone() {
            next.apply_path_sweep(
                plane, profile, holes, constraints, path, operation, ruled,
            )?;
            return self.commit_and_present(next);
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
    ) -> Result<harness_agent::tools::CaptureOutput, String> {
        if let Some(message) = self.take_fault(FaultTarget::Capture) {
            return Err(message);
        }
        if self.current.is_none() {
            return Err("no active CAD model to capture".to_string());
        }
        self.capture_seq += 1;
        let name = format!("capture-{:03}.png", self.capture_seq);
        let dir = self.root.join("captures");
        fs::create_dir_all(&dir)
            .map_err(|err| format!("failed to create captures directory: {err}"))?;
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
        Ok(harness_agent::tools::CaptureOutput {
            output: format!(
                "captured: yes\nwidth: {width}\nheight: {height}\ncapture_path: captures/{name}\nformat: png"
            ),
            image_data_url: Some(TINY_PNG_BASE64.to_string()),
        })
    }

    fn plugins(&self) -> PluginRegistry {
        self.plugins.clone()
    }

    fn save_checkpoint(&mut self, id: &str) -> Result<(), String> {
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
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.current = snapshot;
        match &self.current {
            Some(document) => {
                let build = document.to_build()?;
                if !build.verification.passed {
                    self.verification_failures += 1;
                    return Err(format!(
                        "geometry verification failed: {}",
                        build.verification.summary()
                    ));
                }
                self.last_build = Some(build.clone());
                Ok(Some(build))
            }
            None => {
                self.last_build = None;
                Ok(None)
            }
        }
    }

    fn save_project(&mut self, filename: &str) -> Result<String, String> {
        if let Some(message) = self.take_fault(FaultTarget::SaveProject) {
            return Err(message);
        }
        let document = self.current_document()?;
        let file_name = project_file_name(filename)?;
        let projects = self.root.join("projects");
        fs::create_dir_all(&projects)
            .map_err(|err| format!("failed to create projects directory: {err}"))?;
        let info = document.save_project(&projects.join(&file_name))?;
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
        match self.approval_policy {
            ApprovalPolicy::ApproveAll => Ok(ApprovalDecision::Approved),
            ApprovalPolicy::DenyAll => {
                self.denied_approvals += 1;
                Ok(ApprovalDecision::deny("denied by benchmark policy"))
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
