#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent_host;
mod audit_commands;
mod credentials;
mod diagnostics;
mod document;
mod egress_manifest;
mod document_commands;
mod eval_host;
mod platform;
mod sandbox;
mod session_commands;
mod viewport_commands;
mod viewport_tools;

use std::sync::{Arc, Mutex};

use document::DocumentState;
use harness_viz::ViewportHost;
use tauri::Manager;

pub(crate) struct ViewportState {
    pub(crate) host: Arc<Mutex<Option<ViewportHost>>>,
}

fn main() {
    if std::env::args()
        .skip(1)
        .any(|arg| arg == harness_cad::worker::WORKER_ARG)
    {
        if let Err(err) = harness_cad::worker::run_worker_stdio() {
            eprintln!("opuscad kernel worker failed: {err}");
            std::process::exit(2);
        }
        return;
    }
    if std::env::args().skip(1).any(|arg| arg == "--mcp-echo-server") {
        if let Err(err) = harness_plugin::serve_stdio_echo() {
            eprintln!("mcp echo server failed: {err}");
        }
        return;
    }
    tauri::Builder::default()
        .setup(|app| {
            sandbox::migrate_legacy_app_data(app.handle());
            let parent_hwnd = platform::viewport_parent_handle(app.handle())?;
            let host = ViewportHost::new(parent_hwnd)?;
            let app_handle = app.handle().clone();
            let sandbox_root = sandbox::sandbox_root(&app_handle);
            if let Err(err) =
                harness_agent::logging::init_log_file(&sandbox_root.join("logs").join("events.jsonl"))
            {
                eprintln!("failed to initialize structured logging: {err}");
            }
            let session_dir = sandbox_root.join("sessions");
            if let Err(err) = harness_agent::session_db::recover_interrupted_checkpoints(&session_dir)
            {
                eprintln!("failed to recover interrupted checkpoints: {err}");
            }
            let documents = Arc::new(DocumentState::load_or_new(
                session_dir.clone(),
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
                    viewport_commands::shutdown_viewport(&state);
                }
                if let Some(documents) = window.try_state::<document::SharedDocumentState>() {
                    documents.shutdown_kernel_worker();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            viewport_commands::set_viewport_rect,
            viewport_commands::get_viewport_status,
            viewport_commands::clear_viewport_selection,
            viewport_commands::cancel_import,
            viewport_commands::get_document_workspace,
            viewport_commands::create_document_tab,
            viewport_commands::activate_document_tab,
            viewport_commands::close_document_tab,
            viewport_commands::get_document_history,
            viewport_commands::undo_document,
            viewport_commands::redo_document,
            document_commands::edit_document_feature,
            document_commands::preview_document_feature,
            document_commands::get_document_section,
            document_commands::set_document_parameter,
            document_commands::remove_document_parameter,
            document_commands::bind_document_feature_parameter,
            document_commands::unbind_document_feature_parameter,
            document_commands::convert_document_unit,
            document_commands::configure_document_intent,
            document_commands::evaluate_document_intent,
            document_commands::export_evidence_report,
            audit_commands::list_audit_events,
            audit_commands::export_audit_report,
            document_commands::save_project_file,
            document_commands::load_project_file,
            viewport_commands::set_scene,
            document_commands::set_cad_shape,
            viewport_commands::set_display_mode,
            viewport_commands::reset_camera,
            viewport_commands::set_standard_view,
            agent_host::get_harness_state,
            agent_host::submit_prompt,
            agent_host::retry_last_turn,
            agent_host::cancel_agent_turn,
            agent_host::new_session,
            agent_host::set_agent_mode,
            agent_host::confirm_plan_command,
            agent_host::reject_plan_command,
            agent_host::rewind_checkpoint,
            agent_host::get_provider_config,
            agent_host::configure_provider,
            agent_host::test_provider,
            egress_manifest::get_egress_manifest,
            agent_host::confirm_tool_call,
            agent_host::export_conversation_markdown,
            diagnostics::export_diagnostics,
            document_commands::new_document,
            document_commands::import_model_file,
            document_commands::export_model_file,
            session_commands::list_session_history,
            session_commands::search_session_history,
            session_commands::backup_session_database,
            session_commands::list_session_backups,
            session_commands::restore_session_backup,
            session_commands::delete_session_backup,
            session_commands::archive_current_session,
            session_commands::restore_archived_session,
            session_commands::delete_active_session,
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
        .expect("failed to run OpusCAD desktop host");
}
