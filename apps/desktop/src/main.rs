#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent_host;
mod document;
mod eval_host;
mod platform;
mod sandbox;
mod session_commands;
mod viewport_tools;

use std::sync::{Arc, Mutex};

use harness_cad::{CadBuild, CadDocument, DocumentHistory};
use harness_viz::{parse_display_mode, SceneId, ViewportHost, ViewportRect};

use document::{DocumentState, DocumentWorkspace, HistoryDirection, SharedDocumentState};
use serde::{Deserialize, Serialize};
use tauri::{Manager, State};

pub(crate) struct ViewportState {
    pub(crate) host: Arc<Mutex<Option<ViewportHost>>>,
}

#[derive(Debug, Deserialize)]
struct ViewportRectInput {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    visible: bool,
    scale: f64,
}

#[derive(Debug, Serialize, Default)]
struct CadStatusResponse {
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

#[derive(Debug, Deserialize)]
struct CadShapeInput {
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
struct FeatureEditResponse {
    edited_feature: usize,
    shape: String,
    volume: f64,
    surface_area: f64,
    verification: harness_cad::VerificationReport,
    history: DocumentHistory,
    workspace: DocumentWorkspace,
}

#[derive(Debug, Serialize)]
struct ViewportStatusResponse {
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
    cad: CadStatusResponse,
    history: DocumentHistory,
    workspace: DocumentWorkspace,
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
            cad: CadStatusResponse::default(),
            history: DocumentHistory::default(),
            workspace: DocumentWorkspace::default(),
            error: None,
        }
    }
}

#[tauri::command]
fn set_viewport_rect(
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
fn get_viewport_status(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
) -> ViewportStatusResponse {
    let history = documents.history().unwrap_or_default();
    let workspace = documents.workspace().unwrap_or_default();
    let Ok(guard) = state.host.lock() else {
        return ViewportStatusResponse {
            history,
            workspace,
            ..ViewportStatusResponse::empty()
        };
    };
    let Some(host) = guard.as_ref() else {
        return ViewportStatusResponse {
            history,
            workspace,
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
        cad: CadStatusResponse::from_status(status.cad),
        history,
        workspace,
        error: status.error,
    }
}

fn present_restored(state: &ViewportState, build: &CadBuild) -> Result<(), String> {
    let guard = state
        .host
        .lock()
        .map_err(|_| "viewport state lock poisoned".to_string())?;
    match guard.as_ref() {
        Some(host) => host.set_cad_build(Arc::new(build.clone())),
        None => Err("viewport host is not ready".to_string()),
    }
}

fn clear_viewport_cad(state: &ViewportState) -> Result<(), String> {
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
fn get_document_workspace(
    documents: State<'_, SharedDocumentState>,
) -> Result<DocumentWorkspace, String> {
    documents.workspace()
}

#[tauri::command]
fn create_document_tab(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
) -> Result<DocumentWorkspace, String> {
    let workspace = documents.create_tab()?;
    clear_viewport_cad(&state)?;
    Ok(workspace)
}

#[tauri::command]
fn activate_document_tab(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
    id: u64,
) -> Result<DocumentWorkspace, String> {
    let document = documents.activate_tab(id)?;
    present_active_tab(&state, document)?;
    documents.workspace()
}

#[tauri::command]
fn close_document_tab(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
    id: u64,
) -> Result<DocumentWorkspace, String> {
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
fn get_document_history(
    documents: State<'_, SharedDocumentState>,
) -> Result<DocumentHistory, String> {
    documents.history()
}

#[tauri::command]
fn undo_document(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
) -> Result<DocumentHistory, String> {
    step_document_history(&state, documents.as_ref(), HistoryDirection::Undo)
}

#[tauri::command]
fn redo_document(
    state: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
) -> Result<DocumentHistory, String> {
    step_document_history(&state, documents.as_ref(), HistoryDirection::Redo)
}

#[tauri::command]
fn edit_document_feature(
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

#[tauri::command]
fn save_project_file(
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
fn load_project_file(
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
fn set_cad_shape(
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

#[tauri::command]
fn set_scene(state: State<'_, ViewportState>, scene: String) -> Result<(), String> {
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
fn set_display_mode(state: State<'_, ViewportState>, mode: String) -> Result<(), String> {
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
fn reset_camera(state: State<'_, ViewportState>) -> Result<(), String> {
    let guard = state
        .host
        .lock()
        .map_err(|_| "viewport state lock poisoned".to_string())?;
    if let Some(host) = guard.as_ref() {
        host.reset_camera()?;
    }
    Ok(())
}

fn shutdown_viewport(state: &ViewportState) {
    if let Ok(mut guard) = state.host.lock() {
        if let Some(host) = guard.take() {
            host.shutdown();
        }
    }
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let parent_hwnd = platform::viewport_parent_handle(app.handle())?;
            let host = ViewportHost::new(parent_hwnd)?;
            let app_handle = app.handle().clone();
            let sandbox_root = sandbox::sandbox_root(&app_handle);
            let session_dir = sandbox_root.join("sessions");
            let documents = Arc::new(DocumentState::load_or_new(
                session_dir.join("workspace.json"),
                sandbox_root.clone(),
            ));
            if let Ok(Some(document)) = documents.current() {
                match document.to_build() {
                    Ok(build) if build.verification.passed => {
                        if let Err(err) = host.set_cad_build(Arc::new(build)) {
                            eprintln!("failed to present restored document: {err}");
                        }
                    }
                    Ok(build) => eprintln!(
                        "skipped restored document: {}",
                        build.verification.summary()
                    ),
                    Err(err) => eprintln!("failed to build restored document: {err}"),
                }
            }
            app.manage(ViewportState {
                host: Arc::new(Mutex::new(Some(host))),
            });
            app.manage(documents);
            let provider_config = agent_host::load_provider_config(&app_handle);
            let agent_state = match harness_agent::persistence::load_session(&session_dir) {
                Ok(Some((snapshot, messages))) => {
                    eprintln!(
                        "restored session {} with {} timeline entries",
                        snapshot.session_id,
                        snapshot.timeline.len()
                    );
                    agent_host::AgentState::restore(provider_config, snapshot, messages)
                }
                Ok(None) => agent_host::AgentState::new(provider_config),
                Err(err) => {
                    eprintln!("failed to restore saved session: {err}");
                    agent_host::AgentState::new(provider_config)
                }
            };
            app.manage(agent_state);
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(
                event,
                tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed
            ) {
                if let Some(state) = window.try_state::<ViewportState>() {
                    shutdown_viewport(&state);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            set_viewport_rect,
            get_viewport_status,
            get_document_workspace,
            create_document_tab,
            activate_document_tab,
            close_document_tab,
            get_document_history,
            undo_document,
            redo_document,
            edit_document_feature,
            save_project_file,
            load_project_file,
            set_scene,
            set_cad_shape,
            set_display_mode,
            reset_camera,
            agent_host::get_harness_state,
            agent_host::submit_prompt,
            agent_host::new_session,
            agent_host::set_agent_mode,
            agent_host::confirm_plan_command,
            agent_host::reject_plan_command,
            agent_host::rewind_checkpoint,
            agent_host::get_provider_config,
            agent_host::configure_provider,
            agent_host::test_provider,
            agent_host::confirm_tool_call,
            agent_host::export_conversation_markdown,
            session_commands::list_session_history,
            session_commands::archive_current_session,
            session_commands::restore_archived_session,
            session_commands::delete_archived_session,
            session_commands::clear_archived_sessions,
            sandbox::list_sandbox_files,
            sandbox::delete_sandbox_file,
            sandbox::pick_import_file,
            sandbox::open_sandbox_folder,
            eval_host::run_evaluation,
            eval_host::save_eval_report
        ])
        .run(tauri::generate_context!())
        .expect("failed to run 3DExplorer desktop host");
}
