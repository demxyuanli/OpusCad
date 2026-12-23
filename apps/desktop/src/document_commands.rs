//! Document, feature, and project Tauri commands.

use harness_cad::DocumentHistory;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::document::import_state::{
    DEFAULT_IMPORT_TIMEOUT_MS, IMPORT_STATE_CANCELLED, IMPORT_STATE_FAILED, IMPORT_STATE_IMPORTING,
    IMPORT_STATE_MESHING, IMPORT_STATE_READY,
};
use crate::document::{DocumentState, DocumentWorkspace, SharedDocumentState};
use crate::sandbox;
use crate::viewport_commands::{clear_viewport_cad, present_restored};
use crate::ViewportState;

#[derive(Debug, Serialize)]
pub struct DocumentFileResponse {
    workspace: DocumentWorkspace,
    history: DocumentHistory,
    import: crate::document::import_state::ImportTaskState,
}

#[derive(Debug, Serialize)]
pub struct ExportFileResponse {
    format: String,
    file: String,
    relative_path: String,
    bytes: u64,
}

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
    let _op = documents.begin_operation()?;
    let mut next = documents
        .current()?
        .ok_or_else(|| "no active CAD model; build or import a shape first".to_string())?;
    next.edit_feature(index, &edit)?;
    let build = documents.commit_transaction(next, |build| present_restored(&state, build))?;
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

/// Validate and replay a feature edit on a cloned document without committing
/// it, so the operator can inspect verification results before applying.
#[tauri::command]
pub fn preview_document_feature(
    documents: State<'_, SharedDocumentState>,
    index: usize,
    edit: harness_cad::FeatureEdit,
) -> Result<FeatureEditResponse, String> {
    let mut candidate = documents
        .current()?
        .ok_or_else(|| "no active CAD model; build or import a shape first".to_string())?;
    candidate.edit_feature(index, &edit)?;
    let build = candidate.to_build()?;
    let mut history = documents.history()?;
    history.features = candidate.history_entries();
    history.parameters = candidate.parameter_infos();
    history.bindings = candidate.bindings().to_vec();
    Ok(FeatureEditResponse {
        edited_feature: index,
        shape: build.label,
        volume: build.volume,
        surface_area: build.surface_area,
        verification: build.verification,
        history,
        workspace: documents.workspace()?,
    })
}

#[tauri::command]
pub fn get_document_section(
    documents: State<'_, SharedDocumentState>,
    axis: String,
    position: f64,
) -> Result<String, String> {
    let document = documents
        .current()?
        .ok_or_else(|| "no active CAD model to section".to_string())?;
    harness_cad::section_report(document.shape(), &axis, position)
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
    let build = documents.commit_transaction(document, |build| present_restored(state, build))?;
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
    let _op = documents.begin_operation()?;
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
    let _op = documents.begin_operation()?;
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
    let _op = documents.begin_operation()?;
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
    let _op = documents.begin_operation()?;
    let mut next = documents
        .current()?
        .ok_or_else(|| "no active CAD model; build or import a shape first".to_string())?;
    next.unbind_feature_parameter(&harness_cad::FeatureTarget::Index(index), &parameter)?;
    finish_parameter_change(&state, documents.as_ref(), next)
}

#[tauri::command]
pub fn convert_document_unit(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
    unit: String,
) -> Result<ParameterUpdateResponse, String> {
    let target = harness_cad::Unit::parse(&unit)?;
    let _op = documents.begin_operation()?;
    let mut next = documents
        .current()?
        .ok_or_else(|| "no active CAD model; build or import a shape first".to_string())?;
    next.convert_unit(target)?;
    finish_parameter_change(&state, documents.as_ref(), next)
}

/// Configure or clear the active engineering-intent specification. Accepts
/// `north-star` or a full `opuscad-intent-spec` JSON document.
#[tauri::command]
pub fn configure_document_intent(
    documents: State<'_, SharedDocumentState>,
    task: Option<String>,
) -> Result<Option<String>, String> {
    let spec = match task.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
        None => None,
        Some("north-star") => Some(harness_cad::IntentSpec::north_star()?),
        Some(text) => Some(harness_cad::IntentSpec::parse_json(text)?),
    };
    documents.set_active_intent_spec(spec)
}

#[tauri::command]
pub fn evaluate_document_intent(
    documents: State<'_, SharedDocumentState>,
) -> Result<Option<harness_cad::IntentReport>, String> {
    Ok(documents
        .evaluate_active_intent()?
        .map(|evaluation| evaluation.report))
}

#[tauri::command]
pub fn export_evidence_report(
    app: tauri::AppHandle,
    documents: State<'_, SharedDocumentState>,
) -> Result<String, String> {
    let evidence = documents
        .active_evidence()?
        .ok_or_else(|| "no active evidence to export".to_string())?;
    let root = sandbox::ensure_dirs(&sandbox::sandbox_root(&app))?;
    let file_name = format!(
        "evidence-{}-rev{}.json",
        evidence.document_id.replace(|c: char| !c.is_ascii_alphanumeric() && c != '-', "_"),
        evidence.revision_id
    );
    let target = sandbox::resolve_export_path(&root, &file_name)?;
    let text = serde_json::to_string_pretty(&evidence)
        .map_err(|err| format!("failed to encode evidence report: {err}"))?;
    std::fs::write(&target, text)
        .map_err(|err| format!("failed to write evidence report: {err}"))?;
    crate::audit_commands::record_operator_event(
        &app,
        "export_evidence",
        &format!("{{\"file\":\"{file_name}\"}}"),
        "succeeded",
        "evidence report exported",
    );
    Ok(format!("exports/{file_name}"))
}

#[tauri::command]
pub fn save_project_file(
    app: tauri::AppHandle,
    documents: State<'_, SharedDocumentState>,
    name: String,
    overwrite: Option<bool>,
) -> Result<sandbox::SandboxListing, String> {
    let _op = documents.begin_operation()?;
    let root = sandbox::sandbox_root(&app);
    let root = sandbox::ensure_dirs(&root)?;
    let file_name = sandbox::project_file_name(&name)?;
    let target = sandbox::resolve_project_save_target(&root, &file_name)?;
    if target.exists() && !overwrite.unwrap_or(false) {
        return Err(format!(
            "overwrite_confirmation_required: projects/{file_name} already exists"
        ));
    }
    documents.save_project(&target)?;
    crate::audit_commands::record_operator_event(
        &app,
        "save_project",
        &format!("{{\"name\":\"{file_name}\"}}"),
        "succeeded",
        "project saved from desktop UI",
    );
    sandbox::list(&sandbox::sandbox_root(&app))
}

#[tauri::command]
pub fn load_project_file(
    app: tauri::AppHandle,
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
    name: String,
) -> Result<DocumentHistory, String> {
    let _op = documents.begin_operation()?;
    let root = sandbox::ensure_dirs(&sandbox::sandbox_root(&app))?;
    let resolved = sandbox::resolve_project_path(&root, &name)?;
    let title = resolved
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("Project")
        .to_string();
    let document = harness_cad::CadDocument::load_project(&resolved, Some(&root))?;
    documents.commit_transaction_with_source(
        document,
        harness_cad::EVIDENCE_SOURCE_RECOMPUTED,
        |build| present_restored(&state, build),
    )?;
    documents.set_tab_title(title)?;
    documents.mark_active_saved()?;
    documents.history()
}

#[tauri::command]
pub fn new_document(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
) -> Result<DocumentWorkspace, String> {
    let _op = documents.begin_operation()?;
    clear_viewport_cad(&state)?;
    documents.clear_active_evidence();
    documents.clear_active_document()
}

#[tauri::command]
pub fn import_model_file(
    app: tauri::AppHandle,
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
    name: String,
    target: String,
    unit: Option<String>,
    overwrite: bool,
    deflection: Option<f64>,
) -> Result<DocumentFileResponse, String> {
    let target = target.trim().to_ascii_lowercase();
    if target != "current" && target != "new_tab" {
        return Err(format!("unknown import target: {target}"));
    }
    let current = documents.current()?;
    if target == "current" && current.is_some() && !overwrite {
        return Err(
            "overwrite_confirmation_required: replace the active document or import into a new document"
                .to_string(),
        );
    }
    let root = sandbox::ensure_dirs(&sandbox::sandbox_root(&app))?;
    let resolved = sandbox::resolve_import_path(&root, &name)?;
    let format = harness_cad::ImportFormat::from_path(&resolved).ok_or_else(|| {
        "format_error: cannot infer import format from the file extension; use .step, .stp, or .brep"
            .to_string()
    })?;
    let target_unit = match unit.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => harness_cad::Unit::parse(value)?,
        None if target == "current" => current
            .as_ref()
            .map(|document| document.unit())
            .unwrap_or(harness_cad::Unit::Millimeter),
        None => harness_cad::Unit::Millimeter,
    };
    let deflection = deflection.unwrap_or(0.1);
    let relative = resolved
        .strip_prefix(&root)
        .map(|path| path.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| name.clone());
    documents.begin_import_task(&relative, DEFAULT_IMPORT_TIMEOUT_MS)?;
    let outcome = (|| -> Result<DocumentFileResponse, String> {
        documents.update_import_task(
            IMPORT_STATE_IMPORTING,
            "read",
            0.1,
            "Reading STEP/BREP geometry",
        )?;
        documents.check_import_abort()?;
        let docs = documents.inner().clone();
        let abort_docs = std::sync::Arc::clone(&docs);
        let worker_result = docs.import_via_kernel_worker(
            &resolved,
            Some(format),
            target_unit,
            deflection,
            || abort_docs.check_import_abort(),
        )?;
        documents.update_import_task(
            IMPORT_STATE_IMPORTING,
            "convert",
            0.45,
            "Converting imported B-Rep shape",
        )?;
        documents.check_import_abort()?;
        let document = worker_result.to_document(Some(relative), Some(format))?;
        documents.update_import_task(
            IMPORT_STATE_MESHING,
            "mesh",
            0.65,
            "Tessellating and verifying geometry",
        )?;
        documents.check_import_abort()?;
        let _op = documents.lock_operation();
        let mut created_tab: Option<u64> = None;
        if target == "new_tab" {
            let workspace = documents.create_tab()?;
            created_tab = Some(workspace.active_id);
        }
        documents.check_import_abort()?;
        documents.update_import_task(
            IMPORT_STATE_MESHING,
            "verify",
            0.85,
            "Publishing to viewport",
        )?;
        let commit = documents.commit_transaction_with_source(
            document,
            harness_cad::EVIDENCE_SOURCE_STORED,
            |build| present_restored(&state, build),
        );
        if let Err(err) = commit {
            if let Some(id) = created_tab {
                let _ = documents.close_tab(id);
            }
            return Err(err);
        }
        Ok(DocumentFileResponse {
            workspace: documents.workspace()?,
            history: documents.history()?,
            import: documents.import_state(),
        })
    })();
    match outcome {
        Ok(response) => {
            documents.finish_import_task(IMPORT_STATE_READY, "Import ready", None);
            Ok(DocumentFileResponse {
                import: documents.import_state(),
                ..response
            })
        }
        Err(err) => {
            let cancelled = harness_ai::is_cancelled_message(&err)
                || documents.import_state().state == IMPORT_STATE_CANCELLED;
            if cancelled {
                documents.finish_import_task(IMPORT_STATE_CANCELLED, "Import cancelled", Some(&err));
            } else {
                documents.finish_import_task(IMPORT_STATE_FAILED, &err, Some(&err));
            }
            Err(err)
        }
    }
}

#[tauri::command]
pub fn export_model_file(
    app: tauri::AppHandle,
    documents: State<'_, SharedDocumentState>,
    format: String,
    name: String,
    overwrite: bool,
) -> Result<ExportFileResponse, String> {
    let _op = documents.begin_operation()?;
    let document = documents
        .current()?
        .ok_or_else(|| "no active CAD model to export".to_string())?;
    let build = document.to_build()?;
    if !build.verification.passed {
        return Err(format!(
            "export_blocked: geometry verification failed: {}",
            build.verification.summary()
        ));
    }
    let format = harness_cad::ExportFormat::parse(&format)
        .ok_or_else(|| format!("format_error: unknown export format: {format}"))?;
    let file_name = sandbox::export_file_name(&name, format.extension())?;
    let root = sandbox::ensure_dirs(&sandbox::sandbox_root(&app))?;
    let target = sandbox::resolve_export_path(&root, &file_name)?;
    if target.exists() && !overwrite {
        return Err(format!(
            "overwrite_confirmation_required: exports/{file_name} already exists"
        ));
    }
    let info = document.export(format, &target, build.spec.deflection)?;
    Ok(ExportFileResponse {
        format: info.format.clone(),
        file: file_name.clone(),
        relative_path: format!("exports/{file_name}"),
        bytes: info.bytes,
    })
}

#[tauri::command]
pub fn set_cad_shape(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
    spec: CadShapeInput,
) -> Result<(), String> {
    let _op = documents.begin_operation()?;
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
    documents.commit_transaction(document, |build| present_restored(&state, build))?;
    Ok(())
}
