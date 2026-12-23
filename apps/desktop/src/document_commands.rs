//! Document, feature, and project Tauri commands.

use harness_cad::DocumentHistory;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::document::{DocumentState, DocumentWorkspace, SharedDocumentState};
use crate::sandbox;
use crate::viewport_commands::present_restored;
use crate::ViewportState;

#[derive(Debug, Deserialize)]
pub struct CadShapeInput {
    kind: String,
    width: f64,
    depth: f64,
    height: f64,
    radius: f64,
    top_radius: f64,
    major_radius: f64,
    minor_radius: f64,
    hole_radius: f64,
    deflection: f64,
}

#[derive(Debug, Serialize)]
pub struct FeatureEditResponse {
    edited_feature: usize,
    shape: String,
    volume: f64,
    surface_area: f64,
    verification: harness_cad::VerificationReport,
    history: DocumentHistory,
    workspace: DocumentWorkspace,
}

#[tauri::command]
pub fn edit_document_feature(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
    index: usize,
    edit: harness_cad::FeatureEdit,
) -> Result<FeatureEditResponse, String> {
    let mut next = documents
        .current()?
        .ok_or_else(|| "no active CAD model; build or import a shape first".to_string())?;
    next.edit_feature(index, &edit)?;
    let build = next.to_build()?;
    if !build.verification.passed {
        return Err(format!(
            "geometry verification failed: {}",
            build.verification.summary()
        ));
    }
    present_restored(&state, &build)?;
    documents.commit(next)?;
    Ok(FeatureEditResponse {
        edited_feature: index,
        shape: build.label,
        volume: build.volume,
        surface_area: build.surface_area,
        verification: build.verification,
        history: documents.history()?,
        workspace: documents.workspace()?,
    })
}

#[derive(Debug, Serialize)]
pub struct ParameterUpdateResponse {
    shape: String,
    volume: f64,
    surface_area: f64,
    verification: harness_cad::VerificationReport,
    history: DocumentHistory,
    workspace: DocumentWorkspace,
}

fn finish_parameter_change(
    state: &ViewportState,
    documents: &DocumentState,
    document: harness_cad::CadDocument,
) -> Result<ParameterUpdateResponse, String> {
    let build = document.to_build()?;
    if !build.verification.passed {
        return Err(format!(
            "geometry verification failed: {}",
            build.verification.summary()
        ));
    }
    present_restored(state, &build)?;
    documents.commit(document)?;
    Ok(ParameterUpdateResponse {
        shape: build.label,
        volume: build.volume,
        surface_area: build.surface_area,
        verification: build.verification,
        history: documents.history()?,
        workspace: documents.workspace()?,
    })
}

#[tauri::command]
pub fn set_document_parameter(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
    name: String,
    expression: String,
) -> Result<ParameterUpdateResponse, String> {
    let mut next = documents
        .current()?
        .ok_or_else(|| "no active CAD model; build or import a shape first".to_string())?;
    next.set_parameter(&name, &expression)?;
    finish_parameter_change(&state, documents.as_ref(), next)
}

#[tauri::command]
pub fn remove_document_parameter(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
    name: String,
) -> Result<ParameterUpdateResponse, String> {
    let mut next = documents
        .current()?
        .ok_or_else(|| "no active CAD model; build or import a shape first".to_string())?;
    next.remove_parameter(&name)?;
    finish_parameter_change(&state, documents.as_ref(), next)
}

#[tauri::command]
pub fn bind_document_feature_parameter(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
    index: usize,
    parameter: String,
    expression: String,
) -> Result<ParameterUpdateResponse, String> {
    let mut next = documents
        .current()?
        .ok_or_else(|| "no active CAD model; build or import a shape first".to_string())?;
    next.bind_feature_parameter(
        &harness_cad::FeatureTarget::Index(index),
        &parameter,
        &expression,
    )?;
    finish_parameter_change(&state, documents.as_ref(), next)
}

#[tauri::command]
pub fn unbind_document_feature_parameter(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
    index: usize,
    parameter: String,
) -> Result<ParameterUpdateResponse, String> {
    let mut next = documents
        .current()?
        .ok_or_else(|| "no active CAD model; build or import a shape first".to_string())?;
    next.unbind_feature_parameter(&harness_cad::FeatureTarget::Index(index), &parameter)?;
    finish_parameter_change(&state, documents.as_ref(), next)
}

#[tauri::command]
pub fn save_project_file(
    app: tauri::AppHandle,
    documents: State<'_, SharedDocumentState>,
    name: String,
) -> Result<sandbox::SandboxListing, String> {
    let root = sandbox::sandbox_root(&app);
    let root = sandbox::ensure_dirs(&root)?;
    let file_name = sandbox::project_file_name(&name)?;
    let projects = root.join("projects");
    documents.save_project(&projects.join(&file_name))?;
    sandbox::list(&sandbox::sandbox_root(&app))
}

#[tauri::command]
pub fn load_project_file(
    app: tauri::AppHandle,
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
    name: String,
) -> Result<DocumentHistory, String> {
    let root = sandbox::ensure_dirs(&sandbox::sandbox_root(&app))?;
    let resolved = sandbox::resolve_project_path(&root, &name)?;
    let title = resolved
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("Project")
        .to_string();
    let document = harness_cad::CadDocument::load_project(&resolved, Some(&root))?;
    let build = document.to_build()?;
    if !build.verification.passed {
        return Err(format!(
            "geometry verification failed: {}",
            build.verification.summary()
        ));
    }
    present_restored(&state, &build)?;
    documents.commit(document)?;
    documents.set_tab_title(title)?;
    documents.history()
}

#[tauri::command]
pub fn set_cad_shape(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
    spec: CadShapeInput,
) -> Result<(), String> {
    let kind = harness_cad::CadKind::parse(&spec.kind)
        .ok_or_else(|| format!("unknown cad kind: {}", spec.kind))?;
    let cad_spec = harness_cad::CadSpec {
        kind,
        width: spec.width,
        depth: spec.depth,
        height: spec.height,
        radius: spec.radius,
        top_radius: spec.top_radius,
        major_radius: spec.major_radius,
        minor_radius: spec.minor_radius,
        hole_radius: spec.hole_radius,
        deflection: spec.deflection,
    };
    cad_spec.validate()?;
    let document = harness_cad::CadDocument::from_spec(cad_spec)?;
    let build = document.to_build()?;
    if !build.verification.passed {
        return Err(format!(
            "geometry verification failed: {}",
            build.verification.summary()
        ));
    }
    present_restored(&state, &build)?;
    documents.commit(document)?;
    Ok(())
}
