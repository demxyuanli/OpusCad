//! Workspace and viewport state summary formatting for the agent context.

use super::ViewportTools;

pub(super) fn state_summary(tools: &ViewportTools) -> String {
    let policy = &tools.egress;
    let mut lines: Vec<String> = Vec::new();
    if policy.include_document_summary {
        if let Ok(workspace) = tools.documents.workspace() {
            lines.push(format!(
                "document_tabs: {} open, active_id={}",
                workspace.tabs.len(),
                workspace.active_id
            ));
            for tab in &workspace.tabs {
                let active = if tab.active { " (active)" } else { "" };
                lines.push(format!(
                    "  tab {} \"{}\"{}: has_model={}, features={}, can_undo={}, can_redo={}",
                    tab.id,
                    tab.title,
                    active,
                    tab.has_document,
                    tab.feature_count,
                    tab.can_undo,
                    tab.can_redo
                ));
            }
        }
        if let Ok(Some((document_id, revision_id))) = tools.documents.active_identity() {
            let tab_id = tools
                .documents
                .active_tab_id()
                .map(|id| id.to_string())
                .unwrap_or_else(|_| "?".to_string());
            lines.push(format!(
                "document_identity: {document_id}@{revision_id} tab={tab_id}"
            ));
        }
        match tools.documents.current() {
            Ok(Some(document)) => {
                let meta = document.meta();
                lines.push(format!(
                    "active_model: {} (kind: {}, source: {})",
                    meta.label, meta.kind, meta.source
                ));
                lines.push(format!("active_deflection: {}", document.deflection()));
                lines.push(format!("active_unit: {}", document.unit().as_str()));
            }
            Ok(None) => lines.push("active_model: none (the active tab has no CAD model)".to_string()),
            Err(err) => lines.push(format!("active_model: unavailable ({err})")),
        }
        match tools.documents.active_intent_spec() {
            Some(spec) => lines.push(format!("intent_assertions: {}", spec.summary())),
            None => lines.push("intent_assertions: none configured".to_string()),
        }
        match tools.documents.active_evidence() {
            Ok(Some(bundle)) => {
                let geometry = if bundle.geometry.passed {
                    "PASS"
                } else {
                    "FAIL"
                };
                let intent = match bundle.intent.as_ref() {
                    Some(report) if report.configured => {
                        if report.passed {
                            "PASS"
                        } else {
                            "FAIL"
                        }
                    }
                    _ => "not_configured",
                };
                lines.push(format!(
                    "recent_evidence: {}@{} geometry={} intent={} source={} unit={} created_at={}",
                    bundle.document_id,
                    bundle.revision_id,
                    geometry,
                    intent,
                    bundle.source,
                    bundle.unit,
                    bundle.created_at
                ));
                if let Some(report) = bundle.intent.as_ref().filter(|report| report.configured) {
                    for assertion in report.assertions.iter().filter(|item| !item.passed).take(8) {
                        lines.push(format!(
                            "  unmet_assertion: {} expected={} actual={} detail={}",
                            assertion.kind, assertion.expected, assertion.actual, assertion.detail
                        ));
                    }
                }
            }
            _ => lines.push("recent_evidence: none".to_string()),
        }
    }
    if policy.include_feature_list {
        if let Ok(history) = tools.documents.history() {
            if history.features.is_empty() {
                lines.push("feature_history: none".to_string());
            } else {
                lines.push(format!(
                    "feature_history: {} feature(s)",
                    history.features.len()
                ));
                for feature in history.features.iter().take(40) {
                    let marker = if feature.editable { " (editable)" } else { "" };
                    lines.push(format!(
                        "  {}. [{}] {}{}",
                        feature.index, feature.kind, feature.label, marker
                    ));
                }
                if history.features.len() > 40 {
                    lines.push(format!(
                        "  ... {} more feature(s)",
                        history.features.len() - 40
                    ));
                }
            }
        }
    }
    if policy.include_parameters {
        if let Ok(history) = tools.documents.history() {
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
    }
    if let Ok(guard) = tools.host.lock() {
        if let Some(host) = guard.as_ref() {
            let status = host.status();
            if policy.include_document_summary {
                lines.push(format!(
                    "viewport: scene={} ({}), display_mode={}",
                    status.scene, status.scene_title, status.display_mode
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
            }
            if policy.include_selection {
                match status.selection_target.as_ref() {
                    Some(target) => {
                        lines.push(format!("selection: {}", target.describe()));
                        lines.push(format!(
                            "selection_target: kind={} face_id={} selection_id={} node={} document={} revision={}",
                            target.kind,
                            target.face_id,
                            target.selection_id,
                            target.node_id,
                            target.document_id,
                            target.revision_id
                        ));
                        lines.push("selection_tools: geometry_face_measure / geometry_face_shell accept this selection_id while the document revision is unchanged; fail closed after a mutation.".to_string());
                    }
                    None => lines.push("selection: none".to_string()),
                }
            }
            if let Some(error) = status.error {
                lines.push(format!("viewport_error: {error}"));
            }
        } else {
            lines.push("viewport: not ready".to_string());
        }
    }
    if policy.include_file_list {
        lines.push("sandbox_root: <sandbox>".to_string());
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
    }
    policy.redact(&lines.join("\n"))
}
