//! Viewport, workspace tab, and history Tauri commands.

use std::sync::Arc;

use harness_cad::{CadBuild, CadDocument, DocumentHistory, EvidenceBundle};
use harness_viz::{parse_display_mode, SceneId, ViewportRect};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::document::{DocumentState, DocumentWorkspace, HistoryDirection, SharedDocumentState};
use crate::ViewportState;

#[derive(Debug, Deserialize)]
pub struct ViewportRectInput {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    visible: bool,
    scale: f64,
}

#[derive(Debug, Serialize, Default)]
pub struct CadStatusResponse {
    active: bool,
    kind: String,
    title: String,
    source: String,
    shape: String,
    volume: f64,
    surface_area: f64,
    bbox: String,
    topology: String,
    mesh: String,
    deflection: f64,
    width: f64,
    depth: f64,
    height: f64,
    radius: f64,
    top_radius: f64,
    major_radius: f64,
    minor_radius: f64,
    hole_radius: f64,
    error: Option<String>,
}

impl CadStatusResponse {
    fn from_status(status: harness_viz::CadStatus) -> Self {
        Self {
            active: status.active,
            kind: status.kind,
            title: status.title,
            source: status.source,
            shape: status.shape,
            volume: status.volume,
            surface_area: status.surface_area,
            bbox: status.bbox,
            topology: status.topology,
            mesh: status.mesh,
            deflection: status.deflection,
            width: status.width,
            depth: status.depth,
            height: status.height,
            radius: status.radius,
            top_radius: status.top_radius,
            major_radius: status.major_radius,
            minor_radius: status.minor_radius,
            hole_radius: status.hole_radius,
            error: status.error,
        }
    }
}


#[derive(Debug, Serialize)]
pub struct ViewportStatusResponse {
    running: bool,
    frame_count: u64,
    width: u32,
    height: u32,
    triangles: u64,
    adapter: String,
    renderer: String,
    scene: String,
    scene_title: String,
    scene_source: String,
    display_mode: String,
    selection: String,
    selection_target: Option<harness_cad::SelectionTarget>,
    cad: CadStatusResponse,
    history: DocumentHistory,
    workspace: DocumentWorkspace,
    evidence: Option<EvidenceBundle>,
    refinement_queue_len: u64,
    refinement_accepted: u64,
    refinement_merged: u64,
    refinement_dropped_stale: u64,
    refinement_dropped_full: u64,
    refinement_completed: u64,
    refinement_failed: u64,
    refinement_cancelled: u64,
    import: crate::document::import_state::ImportTaskState,
    error: Option<String>,
}

impl ViewportStatusResponse {
    fn empty() -> Self {
        Self {
            running: false,
            frame_count: 0,
            width: 0,
            height: 0,
            triangles: 0,
            adapter: String::new(),
            renderer: harness_viz::RENDERER_NAME.to_string(),
            scene: String::new(),
            scene_title: String::new(),
            scene_source: String::new(),
            display_mode: String::new(),
            selection: String::new(),
            selection_target: None,
            cad: CadStatusResponse::default(),
            history: DocumentHistory::default(),
            workspace: DocumentWorkspace::default(),
            evidence: None,
            refinement_queue_len: 0,
            refinement_accepted: 0,
            refinement_merged: 0,
            refinement_dropped_stale: 0,
            refinement_dropped_full: 0,
            refinement_completed: 0,
            refinement_failed: 0,
            refinement_cancelled: 0,
            import: Default::default(),
            error: None,
        }
    }
}


#[tauri::command]
pub fn set_viewport_rect(
    state: State<'_, ViewportState>,
    rect: ViewportRectInput,
) -> Result<(), String> {
    let guard = state
        .host
        .lock()
        .map_err(|_| "viewport state lock poisoned".to_string())?;
    let Some(host) = guard.as_ref() else {
        return Ok(());
    };
    if rect.scale > 0.0 {
        host.set_scale_factor(rect.scale);
    }
    host.set_rect(&ViewportRect {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
        visible: rect.visible,
    })
}

#[tauri::command]
pub fn get_viewport_status(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
) -> ViewportStatusResponse {
    let history = documents.history().unwrap_or_default();
    let workspace = documents.workspace().unwrap_or_default();
    let evidence = documents.active_evidence().ok().flatten();
    let import = documents.import_state();
    let Ok(guard) = state.host.lock() else {
        return ViewportStatusResponse {
            history,
            workspace,
            evidence,
            import,
            ..ViewportStatusResponse::empty()
        };
    };
    let Some(host) = guard.as_ref() else {
        return ViewportStatusResponse {
            history,
            workspace,
            evidence,
            import,
            ..ViewportStatusResponse::empty()
        };
    };
    let status = host.status();
    ViewportStatusResponse {
        running: status.running,
        frame_count: status.frame_count,
        width: status.width,
        height: status.height,
        triangles: status.triangles,
        adapter: status.adapter,
        renderer: status.renderer,
        scene: status.scene,
        scene_title: status.scene_title,
        scene_source: status.scene_source,
        display_mode: status.display_mode,
        selection: status.selection,
        selection_target: status.selection_target,
        cad: CadStatusResponse::from_status(status.cad),
        history,
        workspace,
        evidence,
        refinement_queue_len: status.refinement.queue_len,
        refinement_accepted: status.refinement.accepted,
        refinement_merged: status.refinement.merged,
        refinement_dropped_stale: status.refinement.dropped_stale,
        refinement_dropped_full: status.refinement.dropped_full,
        refinement_completed: status.refinement.completed,
        refinement_failed: status.refinement.failed,
        refinement_cancelled: status.refinement.cancelled,
        import,
        error: status.error,
    }
}

#[tauri::command]
pub fn clear_viewport_selection(state: State<'_, ViewportState>) -> Result<(), String> {
    let guard = state
        .host
        .lock()
        .map_err(|_| "viewport state lock poisoned".to_string())?;
    match guard.as_ref() {
        Some(host) => host.clear_selection(),
        None => Ok(()),
    }
}

#[tauri::command]
pub fn cancel_import(
    documents: State<'_, SharedDocumentState>,
) -> Result<crate::document::import_state::ImportTaskState, String> {
    documents.cancel_import_task()
}

pub(crate) fn present_restored(state: &ViewportState, build: &CadBuild) -> Result<(), String> {
    let guard = state
        .host
        .lock()
        .map_err(|_| "viewport state lock poisoned".to_string())?;
    match guard.as_ref() {
        Some(host) => host.set_cad_build(Arc::new(build.clone())),
        None => Err("viewport host is not ready".to_string()),
    }
}

pub(crate) fn clear_viewport_cad(state: &ViewportState) -> Result<(), String> {
    let guard = state
        .host
        .lock()
        .map_err(|_| "viewport state lock poisoned".to_string())?;
    match guard.as_ref() {
        Some(host) => host.clear_cad(),
        None => Ok(()),
    }
}

fn present_active_tab(state: &ViewportState, document: Option<CadDocument>) -> Result<(), String> {
    match document {
        Some(document) => {
            let build = document.to_build()?;
            if !build.verification.passed {
                return Err(format!(
                    "geometry verification failed: {}",
                    build.verification.summary()
                ));
            }
            present_restored(state, &build)?;
        }
        None => clear_viewport_cad(state)?,
    }
    Ok(())
}

#[tauri::command]
pub fn get_document_workspace(
    documents: State<'_, SharedDocumentState>,
) -> Result<DocumentWorkspace, String> {
    documents.workspace()
}

#[tauri::command]
pub fn create_document_tab(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
) -> Result<DocumentWorkspace, String> {
    let _op = documents.begin_operation()?;
    let workspace = documents.create_tab()?;
    clear_viewport_cad(&state)?;
    Ok(workspace)
}

#[tauri::command]
pub fn activate_document_tab(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
    id: u64,
) -> Result<DocumentWorkspace, String> {
    let _op = documents.begin_operation()?;
    let document = documents.activate_tab(id)?;
    present_active_tab(&state, document)?;
    documents.workspace()
}

#[tauri::command]
pub fn close_document_tab(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
    id: u64,
) -> Result<DocumentWorkspace, String> {
    let _op = documents.begin_operation()?;
    let closing_active = documents.workspace()?.active_id == id;
    let document = documents.close_tab(id)?;
    if closing_active {
        present_active_tab(&state, document)?;
    }
    documents.workspace()
}

fn step_document_history(
    state: &ViewportState,
    documents: &DocumentState,
    direction: HistoryDirection,
) -> Result<DocumentHistory, String> {
    documents.step_with(direction, |build| present_restored(state, build))?;
    documents.history()
}

#[tauri::command]
pub fn get_document_history(
    documents: State<'_, SharedDocumentState>,
) -> Result<DocumentHistory, String> {
    documents.history()
}

#[tauri::command]
pub fn undo_document(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
) -> Result<DocumentHistory, String> {
    let _op = documents.begin_operation()?;
    step_document_history(&state, documents.as_ref(), HistoryDirection::Undo)
}

#[tauri::command]
pub fn redo_document(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
) -> Result<DocumentHistory, String> {
    let _op = documents.begin_operation()?;
    step_document_history(&state, documents.as_ref(), HistoryDirection::Redo)
}

#[tauri::command]
pub fn set_scene(state: State<'_, ViewportState>, scene: String) -> Result<(), String> {
    let scene_id =
        SceneId::parse(&scene).ok_or_else(|| format!("unknown scene id: {scene}"))?;
    let guard = state
        .host
        .lock()
        .map_err(|_| "viewport state lock poisoned".to_string())?;
    if let Some(host) = guard.as_ref() {
        host.set_scene(scene_id)?;
    }
    Ok(())
}

#[tauri::command]
pub fn set_display_mode(state: State<'_, ViewportState>, mode: String) -> Result<(), String> {
    let display_mode =
        parse_display_mode(&mode).ok_or_else(|| format!("unknown display mode: {mode}"))?;
    let guard = state
        .host
        .lock()
        .map_err(|_| "viewport state lock poisoned".to_string())?;
    if let Some(host) = guard.as_ref() {
        host.set_display_mode(display_mode)?;
    }
    Ok(())
}

#[tauri::command]
pub fn reset_camera(state: State<'_, ViewportState>) -> Result<(), String> {
    let guard = state
        .host
        .lock()
        .map_err(|_| "viewport state lock poisoned".to_string())?;
    if let Some(host) = guard.as_ref() {
        host.reset_camera()?;
    }
    Ok(())
}

#[tauri::command]
pub fn set_standard_view(state: State<'_, ViewportState>, view: String) -> Result<(), String> {
    let guard = state
        .host
        .lock()
        .map_err(|_| "viewport state lock poisoned".to_string())?;
    if let Some(host) = guard.as_ref() {
        host.set_standard_view(&view)?;
    }
    Ok(())
}

pub(crate) fn shutdown_viewport(state: &ViewportState) {
    if let Ok(mut guard) = state.host.lock() {
        if let Some(host) = guard.take() {
            host.shutdown();
        }
    }
}
