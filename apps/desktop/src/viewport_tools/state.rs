//! Workspace and viewport state summary formatting for the agent context.

use super::ViewportTools;

pub(super) fn state_summary(tools: &ViewportTools) -> String {
    let mut lines: Vec<String> = Vec::new();
    if let Ok(workspace) = tools.documents.workspace() {
        lines.push(format!("document_tabs: {} open, active_id={}", workspace.tabs.len(), workspace.active_id));
        for tab in &workspace.tabs {
            let active = if tab.active { " (active)" } else { "" };
            lines.push(format!(
                "  tab {} \"{}\"{}: has_model={}, features={}, can_undo={}, can_redo={}",
                tab.id, tab.title, active, tab.has_document, tab.feature_count, tab.can_undo, tab.can_redo
            ));
        }
    }
    match tools.documents.current() {
        Ok(Some(document)) => {
            let meta = document.meta();
            lines.push(format!(
                "active_model: {} (kind: {}, source: {})",
                meta.label, meta.kind, meta.source
            ));
            lines.push(format!("active_deflection: {}", document.deflection()));
        }
        Ok(None) => lines.push("active_model: none (the active tab has no CAD model)".to_string()),
        Err(err) => lines.push(format!("active_model: unavailable ({err})")),
    }
    if let Ok(history) = tools.documents.history() {
        if history.features.is_empty() {
            lines.push("feature_history: none".to_string());
        } else {
            lines.push(format!("feature_history: {} feature(s)", history.features.len()));
            for feature in history.features.iter().take(40) {
                let marker = if feature.editable { " (editable)" } else { "" };
                lines.push(format!(
                    "  {}. [{}] {}{}",
                    feature.index, feature.kind, feature.label, marker
                ));
            }
            if history.features.len() > 40 {
                lines.push(format!("  ... {} more feature(s)", history.features.len() - 40));
            }
        }
        if !history.parameters.is_empty() {
            let summary: Vec<String> = history
                .parameters
                .iter()
                .map(|item| format!("{}={:.3} ({})", item.name, item.value, item.expression))
                .collect();
            lines.push(format!(
                "document_parameters: {} [{}]",
                history.parameters.len(),
                summary.join(", ")
            ));
        }
        if !history.bindings.is_empty() {
            let summary: Vec<String> = history
                .bindings
                .iter()
                .map(|item| format!("{}.{}={}", item.feature, item.parameter, item.expression))
                .collect();
            lines.push(format!(
                "feature_bindings: {} [{}]",
                history.bindings.len(),
                summary.join(", ")
            ));
        }
    }
    if let Ok(guard) = tools.host.lock() {
        if let Some(host) = guard.as_ref() {
            let status = host.status();
            lines.push(format!(
                "viewport: scene={} ({}), display_mode={}, selection={}",
                status.scene, status.scene_title, status.display_mode, status.selection
            ));
            if status.cad.active {
                lines.push(format!(
                    "viewport_model: shape={}, volume={:.3}, mesh_area={:.3}, bbox={}, topology={}, mesh={}",
                    status.cad.shape,
                    status.cad.volume,
                    status.cad.surface_area,
                    status.cad.bbox,
                    status.cad.topology,
                    status.cad.mesh
                ));
            } else {
                lines.push("viewport_model: none".to_string());
            }
            if let Some(error) = status.error {
                lines.push(format!("viewport_error: {error}"));
            }
        } else {
            lines.push("viewport: not ready".to_string());
        }
    }
    lines.push(format!("sandbox_root: {}", tools.sandbox_root.display()));
    for dir in ["imports", "projects", "exports"] {
        let path = tools.sandbox_root.join(dir);
        match std::fs::read_dir(&path) {
            Ok(entries) => {
                let mut names: Vec<String> = entries
                    .filter_map(|entry| entry.ok())
                    .filter(|entry| entry.path().is_file())
                    .filter_map(|entry| entry.file_name().into_string().ok())
                    .collect();
                names.sort();
                if names.is_empty() {
                    lines.push(format!("sandbox_{dir}: empty"));
                } else {
                    let shown: Vec<String> = names.iter().take(20).cloned().collect();
                    let more = if names.len() > 20 {
                        format!(" (+{} more)", names.len() - 20)
                    } else {
                        String::new()
                    };
                    lines.push(format!("sandbox_{dir}: {}{}", shown.join(", "), more));
                }
            }
            Err(_) => lines.push(format!("sandbox_{dir}: unavailable")),
        }
    }
    lines.join("\n")
}
