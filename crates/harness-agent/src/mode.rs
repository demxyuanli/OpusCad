//! Agent work modes and tool access policy.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AgentMode {
    Ask,
    Plan,
    #[default]
    Build,
    Inspect,
}

impl AgentMode {
    pub const ALL: [AgentMode; 4] = [
        AgentMode::Ask,
        AgentMode::Plan,
        AgentMode::Build,
        AgentMode::Inspect,
    ];

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "ask" => Some(Self::Ask),
            "plan" => Some(Self::Plan),
            "build" => Some(Self::Build),
            "inspect" => Some(Self::Inspect),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Plan => "plan",
            Self::Build => "build",
            Self::Inspect => "inspect",
        }
    }

    pub fn instructions(self) -> &'static str {
        match self {
            Self::Ask => "Read-only explanation mode. Use only read-only queries and document_history. Never modify the document, never trigger file/export/import or confirm tools. Explain geometry, history, and tool results clearly.",
            Self::Plan => "Planning mode. Investigate with read-only tools, then propose the full tool plan. Write and confirm tools are deferred until the user confirms the plan; after confirmation execute only the approved plan and verify results.",
            Self::Build => "Full modeling mode. Use any tool to create, edit, validate, import, export, and save the CAD model. Verify results after each geometry change.",
            Self::Inspect => "Inspection mode. Use read-only measurement, topology, section, and viewport camera/display tools. Never create or edit document features, undo/redo, import, or export.",
        }
    }
}

/// Read-only tools that never mutate the CAD document or sandbox files.
pub fn is_read_only_tool(canonical: &str) -> bool {
    matches!(
        canonical,
        "document_history"
            | "parameter_list"
            | "query_measure"
            | "query_topology"
            | "query_section"
            | "viewport_capture"
            | "viewport_set_display_mode"
            | "viewport_reset_camera"
            | "viewport_set_standard_view"
            | "viewport_load_example"
    )
}

/// Viewport display/camera tools allowed for inspection.
pub fn is_view_only_tool(canonical: &str) -> bool {
    matches!(
        canonical,
        "viewport_set_display_mode"
            | "viewport_reset_camera"
            | "viewport_set_standard_view"
            | "viewport_load_example"
    )
}

/// Query tools permitted in Ask mode (no viewport mutation).
pub fn is_ask_tool(canonical: &str) -> bool {
    matches!(
        canonical,
        "document_history"
            | "parameter_list"
            | "query_measure"
            | "query_topology"
            | "query_section"
            | "viewport_capture"
    )
}

/// Whether the mode forbids the tool entirely.
pub fn mode_denies_tool(mode: AgentMode, canonical: &str) -> bool {
    match mode {
        AgentMode::Build | AgentMode::Plan => false,
        AgentMode::Ask => !is_ask_tool(canonical),
        AgentMode::Inspect => !is_read_only_tool(canonical),
    }
}

/// Whether the tool must wait for plan confirmation in Plan mode.
pub fn requires_plan_confirmation(mode: AgentMode, canonical: &str) -> bool {
    mode == AgentMode::Plan && !is_read_only_tool(canonical)
}

pub fn mode_denial_hint(mode: AgentMode, tool_display: &str) -> String {
    match mode {
        AgentMode::Ask => format!(
            "Tool {tool_display} is not permitted in Ask mode (read-only). Provide an explanation only, or switch to Build or Plan mode to make changes."
        ),
        AgentMode::Inspect => format!(
            "Tool {tool_display} is not permitted in Inspect mode (read-only). Use query_measure, query_topology, query_section, or viewport tools instead."
        ),
        AgentMode::Plan => format!(
            "Tool {tool_display} requires plan confirmation in Plan mode."
        ),
        AgentMode::Build => format!("Tool {tool_display} is available in Build mode."),
    }
}

/// Whether the user prompt explicitly asks to create or modify the model.
/// Used to escalate stale read-only modes (Ask/Inspect) to Build so a modeling
/// request is not blocked by a leftover mode selection.
pub fn prompt_requests_write(prompt: &str) -> bool {
    let lower = prompt.to_lowercase();
    if lower.contains("how to") || prompt.contains("\u{5982}\u{4f55}") || prompt.contains("\u{600e}\u{4e48}") {
        return false;
    }
    const ENGLISH_VERBS: [&str; 37] = [
        "create", "build", "make", "model", "add", "cut", "fuse", "union", "subtract",
        "intersect", "chamfer", "fillet", "shell", "pattern", "mirror", "sweep", "transform",
        "move", "rotate", "translate", "import", "export", "save", "load", "undo", "redo",
        "edit", "rename", "modify", "delete", "remove", "draw", "construct", "bind", "loft",
        "constraint", "constrain",
    ];
    let has_english_verb = lower
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .filter(|word| !word.is_empty())
        .any(|word| ENGLISH_VERBS.contains(&word));
    if has_english_verb {
        return true;
    }
    const CJK_VERBS: [&str; 31] = [
        "\u{521b}\u{5efa}",
        "\u{65b0}\u{5efa}",
        "\u{5efa}\u{6a21}",
        "\u{6784}\u{5efa}",
        "\u{751f}\u{6210}",
        "\u{505a}\u{4e00}",
        "\u{505a}\u{4e2a}",
        "\u{753b}\u{4e00}",
        "\u{753b}\u{4e2a}",
        "\u{5e2e}\u{6211}\u{5efa}",
        "\u{5e2e}\u{6211}\u{505a}",
        "\u{6dfb}\u{52a0}",
        "\u{5012}\u{89d2}",
        "\u{5706}\u{89d2}",
        "\u{62bd}\u{58f3}",
        "\u{9635}\u{5217}",
        "\u{955c}\u{50cf}",
        "\u{626b}\u{63a0}",
        "\u{653e}\u{6837}",
        "\u{7ea6}\u{675f}",
        "\u{5408}\u{5e76}",
        "\u{6c42}\u{4ea4}",
        "\u{6253}\u{5b54}",
        "\u{52a0}\u{5b54}",
        "\u{5f00}\u{5b54}",
        "\u{5bfc}\u{51fa}",
        "\u{5bfc}\u{5165}",
        "\u{4fdd}\u{5b58}",
        "\u{4fee}\u{6539}",
        "\u{7f16}\u{8f91}",
        "\u{53c2}\u{6570}",
    ];
    if CJK_VERBS.iter().any(|verb| prompt.contains(verb)) {
        return true;
    }
    prompt.contains("\u{521b}\u{4e00}") || prompt.contains("\u{521b}\u{4e2a}")
}

/// Escalate a read-only mode to Build when the prompt explicitly edits the model.
pub fn auto_escalate_read_only_mode(snapshot: &mut crate::session::HarnessSnapshot, prompt: &str) {
    if !matches!(snapshot.mode, AgentMode::Ask | AgentMode::Inspect)
        || !prompt_requests_write(prompt)
    {
        return;
    }
    let previous = snapshot.mode;
    snapshot.mode = AgentMode::Build;
    snapshot.push_entry(crate::session::TimelineEntry {
        kind: "assistant".to_string(),
        title: "Work mode".to_string(),
        body: format!(
            "Switched work mode from {} to build because this request edits the model.",
            previous.as_str()
        ),
        status: "info".to_string(),
        meta: "mode switched".to_string(),
        ..Default::default()
    });
}
