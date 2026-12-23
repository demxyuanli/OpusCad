//! Tool risk classification and approval protocol for sandboxed execution.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolRisk {
    Auto,
    Confirm,
}

impl ToolRisk {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Confirm => "confirm",
        }
    }
}

/// Request passed from the agent loop to the host when a tool needs confirmation.
#[derive(Clone, Debug)]
pub struct ApprovalRequest {
    pub id: u64,
    pub tool: String,
    pub arguments: String,
    pub reason: String,
    pub timeout_secs: u64,
    pub high_risk: bool,
    pub secondary: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApprovalDecision {
    Approved,
    Denied(String),
}

impl ApprovalDecision {
    pub fn deny(reason: impl Into<String>) -> Self {
        Self::Denied(reason.into())
    }

    pub fn is_approved(&self) -> bool {
        matches!(self, Self::Approved)
    }
}

pub fn tool_risk(canonical: &str) -> ToolRisk {
    match canonical {
        "file_export" | "file_import" | "project_save" | "project_load" => ToolRisk::Confirm,
        _ => ToolRisk::Auto,
    }
}

pub fn tool_risk_reason(canonical: &str) -> &'static str {
    match canonical {
        "file_export" => "writes a CAD file inside the sandbox exports directory",
        "file_import" => "reads a CAD file from the sandbox directory",
        "project_save" => "writes a CAD project file inside the sandbox projects directory",
        "project_load" => "reads a CAD project file from the sandbox projects directory",
        _ => "in-process kernel or viewport operation",
    }
}

pub fn tool_risk_with_plugins(canonical: &str, plugins: &harness_plugin::PluginRegistry) -> ToolRisk {
    if let Some(tool) = plugins.tool(canonical) {
        if tool.risk == harness_plugin::RISK_CONFIRM {
            return ToolRisk::Confirm;
        }
        return ToolRisk::Auto;
    }
    tool_risk(canonical)
}

/// High-risk tools always require a two-step confirmation that cannot be
/// disabled by model text or settings.
pub fn tool_requires_high_risk_confirmation(
    canonical: &str,
    plugins: &harness_plugin::PluginRegistry,
) -> bool {
    tool_risk_with_plugins(canonical, plugins) == ToolRisk::Confirm
}

pub fn tool_risk_reason_with_plugins(
    canonical: &str,
    plugins: &harness_plugin::PluginRegistry,
) -> String {
    if let Some(tool) = plugins.tool(canonical) {
        return if tool.risk == harness_plugin::RISK_CONFIRM {
            format!("plugin '{}' tool requires confirmation", tool.plugin)
        } else {
            format!("plugin '{}' tool declared as automatic", tool.plugin)
        };
    }
    tool_risk_reason(canonical).to_string()
}
