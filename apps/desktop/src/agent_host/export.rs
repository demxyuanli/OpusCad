//! Conversation markdown export into the sandbox exports directory.

use harness_agent::HarnessSnapshot;
use harness_ai::ChatMessage;
use serde::Serialize;
use tauri::AppHandle;

use super::sandbox_root;

#[derive(Clone, Serialize)]
pub struct ConversationExport {
    pub file: String,
    pub relative_path: String,
    pub path: String,
    pub bytes: u64,
    pub listing: crate::sandbox::SandboxListing,
}

pub(super) fn write_export(
    app: &AppHandle,
    snapshot: &HarnessSnapshot,
    messages: &[ChatMessage],
) -> Result<ConversationExport, String> {
    let markdown = harness_agent::transcript::render_markdown(&snapshot, &messages);
    let markdown = harness_ai::EgressPolicy::default().redact(&markdown);
    let root = crate::sandbox::ensure_dirs(&sandbox_root(&app))?;
    let exports = root.join("exports");
    let file_name = format!(
        "conversation-{}-{}.md",
        harness_agent::transcript::file_stamp(),
        snapshot.prompt_count
    );
    let target = crate::sandbox::unique_target(&exports, &file_name);
    std::fs::write(&target, markdown.as_bytes())
        .map_err(|err| format!("failed to write conversation markdown: {err}"))?;
    let file = target
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("conversation.md")
        .to_string();
    let path_text = target.to_string_lossy().into_owned();
    let display_path = path_text.strip_prefix(r"\\?\").unwrap_or(&path_text).to_string();
    let bytes = std::fs::metadata(&target).map(|meta| meta.len()).unwrap_or(0);
    let listing = crate::sandbox::list(&root)?;
    Ok(ConversationExport {
        relative_path: format!("exports/{file}"),
        file,
        path: display_path,
        bytes,
        listing,
    })
}
