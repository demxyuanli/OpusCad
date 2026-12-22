//! Tool executor trait and dispatch into the CAD/viewport executor.

use std::path::PathBuf;

use harness_cad::{
    BooleanOp, BooleanOperand, CadBuild, CadSpec, DocumentHistory, ExportFormat, FeatureEdit,
    FeatureTarget, ImportFormat, MirrorPlane,
};
use harness_plugin::PluginRegistry;
use serde_json::{json, Value};

use crate::policy::{ApprovalDecision, ApprovalRequest};
use crate::tool_args::{
    build_output, history_output, parse_boolean_args, parse_feature_edit_args,
    parse_fillet_args, read_deflection, read_string, read_vec3, spec_from_args, tool_kind,
};
use crate::tool_geometry::execute_geometry_tool;
use crate::tool_query::execute_query_tool;

pub use crate::tool_defs::{tool_definitions, tool_definitions_with_plugins, tool_step_label};

#[derive(Clone, Debug)]
pub struct CaptureOutput {
    pub output: String,
    pub image_data_url: Option<String>,
}

pub trait ToolExecutor {
    fn build_cad(&mut self, spec: &CadSpec) -> Result<CadBuild, String>;
    fn set_display_mode(&mut self, mode: &str) -> Result<String, String>;
    fn reset_camera(&mut self) -> Result<String, String>;
    fn load_example(&mut self, scene: &str) -> Result<String, String>;
    fn boolean(&mut self, op: BooleanOp, operand: &BooleanOperand) -> Result<CadBuild, String>;
    fn transform(
        &mut self,
        translate: [f64; 3],
        rotate_deg: [f64; 3],
    ) -> Result<CadBuild, String>;
    fn fillet(&mut self, radius: f64, edges: &[usize]) -> Result<CadBuild, String>;
    fn export_file(
        &mut self,
        format: ExportFormat,
        filename: &str,
        deflection: f64,
    ) -> Result<String, String>;
    fn import_file(
        &mut self,
        path: &str,
        format: Option<ImportFormat>,
        deflection: f64,
    ) -> Result<CadBuild, String>;
    fn history(&self) -> Result<DocumentHistory, String>;
    fn undo(&mut self) -> Result<CadBuild, String>;
    fn redo(&mut self) -> Result<CadBuild, String>;
    fn edit_feature(
        &mut self,
        target: &FeatureTarget,
        edit: &FeatureEdit,
    ) -> Result<(usize, CadBuild), String>;
    fn save_project(&mut self, filename: &str) -> Result<String, String>;
    fn load_project(&mut self, filename: &str) -> Result<CadBuild, String>;
    fn request_approval(&mut self, request: &ApprovalRequest) -> Result<ApprovalDecision, String>;

    fn build_wedge(
        &mut self,
        _dx: f64,
        _dy: f64,
        _dz: f64,
        _ltx: f64,
        _deflection: f64,
    ) -> Result<CadBuild, String> {
        Err("wedge construction is not supported by this executor".to_string())
    }

    fn chamfer(&mut self, _distance: f64, _edges: &[usize]) -> Result<CadBuild, String> {
        Err("chamfer is not supported by this executor".to_string())
    }

    fn shell(&mut self, _thickness: f64, _opening_faces: &[usize]) -> Result<CadBuild, String> {
        Err("shell is not supported by this executor".to_string())
    }

    fn pattern(
        &mut self,
        _count: u32,
        _translate: [f64; 3],
        _rotate_deg: [f64; 3],
    ) -> Result<CadBuild, String> {
        Err("pattern is not supported by this executor".to_string())
    }

    fn mirror(&mut self, _plane: MirrorPlane, _keep_original: bool) -> Result<CadBuild, String> {
        Err("mirror is not supported by this executor".to_string())
    }

    fn sweep(
        &mut self,
        _steps: u32,
        _translate: [f64; 3],
        _rotate_deg: [f64; 3],
    ) -> Result<CadBuild, String> {
        Err("sweep is not supported by this executor".to_string())
    }

    fn measure(&mut self) -> Result<String, String> {
        Err("measurement is not supported by this executor".to_string())
    }

    fn topology(&mut self, _limit: usize) -> Result<String, String> {
        Err("topology query is not supported by this executor".to_string())
    }

    fn section(&self, _axis: &str, _position: f64) -> Result<String, String> {
        Err("section query is not supported by this executor".to_string())
    }

    fn set_standard_view(&mut self, _view: &str) -> Result<String, String> {
        Err("standard views are not supported by this executor".to_string())
    }

    fn capture_viewport(&mut self, _width: u32, _height: u32) -> Result<CaptureOutput, String> {
        Err("viewport capture is not supported by this executor".to_string())
    }

    fn plugins(&self) -> PluginRegistry {
        PluginRegistry::new()
    }

    fn invoke_plugin(&mut self, canonical: &str, args: &Value) -> Result<String, String> {
        self.plugins().invoke(canonical, args)
    }

    fn save_checkpoint(&mut self, _id: &str) -> Result<(), String> {
        Ok(())
    }

    fn rewind_checkpoint(&mut self, id: &str) -> Result<Option<CadBuild>, String> {
        Err(format!(
            "checkpoint '{id}' cannot be restored by the active executor"
        ))
    }

    fn session_root(&self) -> Option<PathBuf> {
        None
    }

    /// Optional live workspace context injected into the system prompt each iteration.
    fn state_summary(&self) -> String {
        String::new()
    }

    /// Optional selected entity summary injected into the context.
    fn selection_summary(&self) -> String {
        String::new()
    }
}

pub struct ToolOutcome {
    pub ok: bool,
    pub output: String,
    pub image_data_url: Option<String>,
}

pub fn normalize_tool_name(raw: &str) -> String {
    let mut name = raw
        .trim()
        .to_ascii_lowercase()
        .replace('.', "_")
        .replace('-', "_")
        .replace(' ', "_");
    while name.contains("__") {
        name = name.replace("__", "_");
    }
    let alias = match name.as_str() {
        "build_box" | "make_box" | "create_box" => "geometry_build_box",
        "build_cylinder" | "make_cylinder" | "create_cylinder" => "geometry_build_cylinder",
        "build_sphere" | "make_sphere" | "create_sphere" => "geometry_build_sphere",
        "build_cone" | "make_cone" | "create_cone" => "geometry_build_cone",
        "build_torus" | "make_torus" | "create_torus" => "geometry_build_torus",
        "build_plate" | "build_plate_hole" | "make_plate_hole" | "plate_hole" => {
            "geometry_build_plate_hole"
        }
        "build_wedge" | "make_wedge" | "create_wedge" => "geometry_build_wedge",
        "set_display_mode" | "display_mode" => "viewport_set_display_mode",
        "reset_camera" | "reset_view" | "fit_view" => "viewport_reset_camera",
        "load_example" | "load_scene" | "show_example" => "viewport_load_example",
        "standard_view" | "set_standard_view" | "query_view" => "viewport_set_standard_view",
        "capture" | "capture_viewport" | "screenshot" | "viewport_screenshot" => "viewport_capture",
        "boolean" | "boolean_op" | "geometry_bool" | "geometry_boolean_op" => "geometry_boolean",
        "transform" | "geometry_move" | "geometry_translate" => "geometry_transform",
        "fillet" | "fillet_edge" | "geometry_fillet_edge" | "feature_fillet" => "geometry_fillet",
        "chamfer" | "chamfer_edge" | "geometry_chamfer_edge" => "geometry_chamfer",
        "shell" | "thicken" | "geometry_thicken" => "geometry_shell",
        "pattern" | "geometry_linear_pattern" => "geometry_pattern",
        "mirror" | "geometry_mirror_plane" => "geometry_mirror",
        "sweep" | "geometry_sweep_path" => "geometry_sweep",
        "measure" | "get_measure" | "query_metrics" => "query_measure",
        "topology" | "get_topology" | "query_faces" => "query_topology",
        "section" | "query_section_plane" => "query_section",
        "export" | "export_cad" | "file_export_cad" => "file_export",
        "import" | "import_cad" | "file_import_cad" => "file_import",
        "history" | "get_history" | "document_hist" => "document_history",
        "undo" | "document_undo_op" => "document_undo",
        "redo" | "document_redo_op" => "document_redo",
        "edit_feature" | "feature_modify" | "geometry_edit_feature" => "feature_edit",
        "save_project" | "project_store" => "project_save",
        "load_project" | "project_open" => "project_load",
        other => other,
    };
    alias.to_string()
}

pub fn display_tool_name(canonical: &str) -> String {
    match canonical.split_once('_') {
        Some((namespace, rest)) => format!("{namespace}.{rest}"),
        None => canonical.to_string(),
    }
}

pub fn parse_tool_args(raw: &str) -> Result<Value, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(json!({}));
    }
    let value: Value = serde_json::from_str(trimmed)
        .map_err(|err| format!("invalid tool arguments JSON: {err}"))?;
    if !value.is_object() {
        return Err("tool arguments must be a JSON object".to_string());
    }
    Ok(value)
}

fn fail(message: impl Into<String>) -> ToolOutcome {
    ToolOutcome {
        ok: false,
        output: message.into(),
        image_data_url: None,
    }
}

fn ok_output(output: String) -> ToolOutcome {
    ToolOutcome {
        ok: true,
        output,
        image_data_url: None,
    }
}

pub fn execute_tool(canonical: &str, args: &Value, executor: &mut dyn ToolExecutor) -> ToolOutcome {
    if let Some(outcome) = execute_geometry_tool(canonical, args, executor) {
        return outcome;
    }
    if let Some(outcome) = execute_query_tool(canonical, args, executor) {
        return outcome;
    }
    let _ = (tool_kind, parse_boolean_args, parse_fillet_args, read_vec3, spec_from_args);

    match canonical {
        "file_export" => {
            let format = match read_string(args, "format") {
                Ok(Some(value)) => match ExportFormat::parse(&value) {
                    Some(format) => format,
                    None => return fail(format!("unknown export format: {value}")),
                },
                Ok(None) => return fail("missing required string argument: format"),
                Err(err) => return fail(err),
            };
            let filename = match read_string(args, "filename") {
                Ok(Some(value)) => value,
                Ok(None) => return fail("missing required string argument: filename"),
                Err(err) => return fail(err),
            };
            let deflection = match read_deflection(args) {
                Ok(value) => value,
                Err(err) => return fail(err),
            };
            match executor.export_file(format, &filename, deflection) {
                Ok(output) => ok_output(output),
                Err(err) => fail(err),
            }
        }
        "file_import" => {
            let path = match read_string(args, "path") {
                Ok(Some(value)) => value,
                Ok(None) => return fail("missing required string argument: path"),
                Err(err) => return fail(err),
            };
            let format = match read_string(args, "format") {
                Ok(Some(value)) => match ImportFormat::parse(&value) {
                    Some(format) => Some(format),
                    None => return fail(format!("unknown import format: {value}")),
                },
                Ok(None) => None,
                Err(err) => return fail(err),
            };
            let deflection = match read_deflection(args) {
                Ok(value) => value,
                Err(err) => return fail(err),
            };
            match executor.import_file(&path, format, deflection) {
                Ok(build) => ok_output(build_output(&build)),
                Err(err) => fail(err),
            }
        }
        "document_history" => match executor.history() {
            Ok(history) => ok_output(history_output(&history)),
            Err(err) => fail(err),
        },
        "document_undo" => match executor.undo() {
            Ok(build) => ok_output(build_output(&build)),
            Err(err) => fail(err),
        },
        "document_redo" => match executor.redo() {
            Ok(build) => ok_output(build_output(&build)),
            Err(err) => fail(err),
        },
        "feature_edit" => {
            let (target, edit) = match parse_feature_edit_args(args) {
                Ok(parsed) => parsed,
                Err(err) => return fail(err),
            };
            match executor.edit_feature(&target, &edit) {
                Ok((index, build)) => ok_output(format!(
                    "{}\nedited_feature: {index}",
                    build_output(&build)
                )),
                Err(err) => fail(err),
            }
        }
        "project_save" => {
            let filename = match read_string(args, "filename") {
                Ok(Some(value)) => value,
                Ok(None) => return fail("missing required string argument: filename"),
                Err(err) => return fail(err),
            };
            match executor.save_project(&filename) {
                Ok(output) => ok_output(output),
                Err(err) => fail(err),
            }
        }
        "project_load" => {
            let filename = match read_string(args, "filename") {
                Ok(Some(value)) => value,
                Ok(None) => return fail("missing required string argument: filename"),
                Err(err) => return fail(err),
            };
            match executor.load_project(&filename) {
                Ok(build) => ok_output(build_output(&build)),
                Err(err) => fail(err),
            }
        }
        other => {
            let plugins = executor.plugins();
            if plugins.tool(other).is_some() {
                match executor.invoke_plugin(other, args) {
                    Ok(output) => ok_output(output),
                    Err(err) => fail(err),
                }
            } else {
                fail(format!("unknown tool: {other}"))
            }
        }
    }
}
