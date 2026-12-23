//! Egress manifest preview: shows what CAD context would leave this machine.

use std::time::{SystemTime, UNIX_EPOCH};

use harness_ai::{EgressManifest, EgressPolicy, EgressSection, EGRESS_FORMAT_VERSION};
use tauri::{AppHandle, State};

use crate::agent_host::AgentState;
use crate::document::{DocumentState, SharedDocumentState};
use crate::sandbox;
use crate::ViewportState;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

fn make_section(
    id: &str,
    label: &str,
    included: bool,
    items: Vec<String>,
    policy: &EgressPolicy,
) -> EgressSection {
    let items: Vec<String> = if included {
        items
            .into_iter()
            .map(|item| policy.redact(&item))
            .collect()
    } else {
        Vec::new()
    };
    EgressSection {
        id: id.to_string(),
        label: label.to_string(),
        included,
        item_count: items.len(),
        items,
    }
}

pub fn build_manifest(
    policy: &EgressPolicy,
    network: bool,
    endpoint: String,
    provider_mode: String,
    prompt: Option<&str>,
    snapshot_capture: Option<&str>,
    selection: &str,
    documents: &DocumentState,
    sandbox_root: &std::path::Path,
) -> EgressManifest {
    let mut sections = Vec::new();
    let prompt_text = prompt.unwrap_or("").trim();
    let mut prompt_items = Vec::new();
    if !prompt_text.is_empty() {
        let mut excerpt: String = prompt_text.chars().take(160).collect();
        if prompt_text.chars().count() > 160 {
            excerpt.push_str("...");
        }
        prompt_items.push(excerpt);
    } else {
        prompt_items.push("(pending prompt input)".to_string());
    }
    sections.push(make_section(
        "user_prompt",
        "User prompt",
        true,
        prompt_items,
        policy,
    ));

    let mut document_items = Vec::new();
    if let Ok(workspace) = documents.workspace() {
        document_items.push(format!(
            "{} open document tab(s), active tab {}",
            workspace.tabs.len(),
            workspace.active_id
        ));
    }
    if let Ok(Some(document)) = documents.current() {
        let meta = document.meta();
        document_items.push(format!(
            "active model: {} (kind: {}, unit: {}, revision: {})",
            meta.label,
            meta.kind,
            document.unit().as_str(),
            document.revision_id()
        ));
        document_items.push(format!("deflection: {}", document.deflection()));
    } else {
        document_items.push("active model: none".to_string());
    }
    sections.push(make_section(
        "document_summary",
        "Document summary and viewport metrics",
        policy.include_document_summary,
        document_items,
        policy,
    ));

    let mut feature_items = Vec::new();
    if let Ok(history) = documents.history() {
        for feature in history.features.iter().take(40) {
            feature_items.push(format!(
                "{}. [{}] {}",
                feature.index, feature.kind, feature.label
            ));
        }
    }
    sections.push(make_section(
        "feature_list",
        "Feature history",
        policy.include_feature_list,
        feature_items,
        policy,
    ));

    let mut parameter_items = Vec::new();
    if let Ok(history) = documents.history() {
        for item in &history.parameters {
            parameter_items.push(format!(
                "{}={:.3} ({})",
                item.name, item.value, item.expression
            ));
        }
        for binding in &history.bindings {
            parameter_items.push(format!(
                "{}.{}={}",
                binding.feature, binding.parameter, binding.expression
            ));
        }
    }
    sections.push(make_section(
        "parameters",
        "Parameters and bindings",
        policy.include_parameters,
        parameter_items,
        policy,
    ));

    let selection_items = if selection.trim().is_empty() {
        vec!["none".to_string()]
    } else {
        vec![selection.trim().to_string()]
    };
    sections.push(make_section(
        "selection",
        "Current selection",
        policy.include_selection,
        selection_items,
        policy,
    ));

    let mut file_items = Vec::new();
    for dir in ["imports", "projects", "exports"] {
        let path = sandbox_root.join(dir);
        if let Ok(entries) = std::fs::read_dir(&path) {
            let mut names: Vec<String> = entries
                .filter_map(|entry| entry.ok())
                .filter(|entry| entry.path().is_file())
                .filter_map(|entry| entry.file_name().into_string().ok())
                .collect();
            names.sort();
            for name in names.into_iter().take(20) {
                file_items.push(format!("{dir}/{name}"));
            }
        }
    }
    sections.push(make_section(
        "file_list",
        "Sandbox file list",
        policy.include_file_list,
        file_items,
        policy,
    ));

    let capture_items = snapshot_capture
        .filter(|value| !value.trim().is_empty())
        .map(|value| vec![value.to_string()])
        .unwrap_or_default();
    sections.push(make_section(
        "screenshots",
        "Viewport screenshots",
        policy.include_screenshots,
        capture_items,
        policy,
    ));

    sections.push(make_section(
        "instructions",
        "System instructions and tool schema",
        true,
        vec!["OpusCAD system prompt and enabled tool definitions".to_string()],
        policy,
    ));

    let total_items = sections
        .iter()
        .filter(|section| section.included)
        .map(|section| section.item_count)
        .sum();
    EgressManifest {
        format_version: EGRESS_FORMAT_VERSION,
        generated_at: now_ms(),
        provider_mode,
        endpoint,
        network,
        policy: policy.clone(),
        redaction_rules: policy.redaction_rules(),
        sections,
        total_items,
    }
}

#[tauri::command]
pub fn get_egress_manifest(
    app: AppHandle,
    agent: State<'_, AgentState>,
    viewport: State<'_, ViewportState>,
    documents: State<'_, SharedDocumentState>,
    prompt: Option<String>,
) -> Result<EgressManifest, String> {
    let config = agent
        .config
        .lock()
        .map_err(|_| "provider config lock poisoned".to_string())?
        .clone();
    let snapshot_capture = agent
        .snapshot
        .lock()
        .map_err(|_| "agent state lock poisoned".to_string())?
        .last_capture
        .clone();
    let selection = match viewport.host.lock() {
        Ok(guard) => guard
            .as_ref()
            .map(|host| host.status().selection)
            .unwrap_or_default(),
        Err(_) => String::new(),
    };
    let sandbox_root = sandbox::sandbox_root(&app);
    let network = config.is_openai();
    let endpoint = if network {
        config.endpoint()
    } else {
        "in-process (no network)".to_string()
    };
    Ok(build_manifest(
        &config.egress,
        network,
        endpoint,
        config.normalized_mode(),
        prompt.as_deref(),
        snapshot_capture.as_deref(),
        &selection,
        documents.as_ref(),
        &sandbox_root,
    ))
}
