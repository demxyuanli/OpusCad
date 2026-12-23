//! Schema-driven tool and plugin registration for the CAD agent harness.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

mod mcp;

pub use mcp::{
    serve_stdio_echo, McpCapabilities, McpServerConfig, DEFAULT_MCP_TIMEOUT_MS,
    LEGACY_MCP_SERVER_FORMAT, MCP_PROTOCOL_VERSION, MCP_SERVER_FORMAT,
};
pub(crate) use mcp::McpClient;

pub const PLUGIN_FORMAT: &str = "opuscad-tool-plugin";
pub const LEGACY_PLUGIN_FORMAT: &str = "3dexplorer-tool-plugin";
pub const PLUGIN_VERSION: u32 = 1;

pub const RISK_AUTO: &str = "auto";
pub const RISK_CONFIRM: &str = "confirm";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PluginToolSpec {
    pub name: String,
    pub description: String,
    #[serde(default = "default_parameters")]
    pub parameters: Value,
    #[serde(default = "default_risk")]
    pub risk: String,
    #[serde(default)]
    pub handler: String,
}

fn default_parameters() -> Value {
    json!({ "type": "object", "properties": {} })
}

fn default_risk() -> String {
    RISK_AUTO.to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PluginManifest {
    #[serde(default = "default_format")]
    pub format: String,
    pub name: String,
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub capabilities: PluginCapabilities,
    #[serde(default)]
    pub tools: Vec<PluginToolSpec>,
}

fn default_format() -> String {
    PLUGIN_FORMAT.to_string()
}

fn default_version() -> u32 {
    PLUGIN_VERSION
}

/// Capability declarations for in-process tool plugins. The host grants only
/// pure in-process tools by default; any process, network, or filesystem
/// capability must be explicitly declared and is rejected unless approved by
/// host policy.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PluginCapabilities {
    #[serde(default)]
    pub process: bool,
    #[serde(default)]
    pub network: bool,
    #[serde(default)]
    pub files: Vec<String>,
}

/// Flat tool descriptor exposed to the agent loop.
#[derive(Clone, Debug)]
pub struct PluginToolInfo {
    pub canonical: String,
    pub display: String,
    pub description: String,
    pub parameters: Value,
    pub risk: String,
    pub handler: String,
    pub plugin: String,
    pub server: Option<String>,
    pub remote_name: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct PluginRegistry {
    tools: BTreeMap<String, PluginToolInfo>,
    mcp_clients: BTreeMap<String, Arc<Mutex<McpClient>>>,
}

impl PluginRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_manifest(&mut self, manifest: &PluginManifest) -> Result<(), String> {
        if manifest.format != PLUGIN_FORMAT && manifest.format != LEGACY_PLUGIN_FORMAT {
            return Err(format!(
                "unsupported plugin manifest format '{}'",
                manifest.format
            ));
        }
        if manifest.name.trim().is_empty() {
            return Err("plugin manifest name must not be empty".to_string());
        }
        validate_plugin_capabilities(&manifest.name, &manifest.capabilities)?;
        for tool in &manifest.tools {
            let canonical = normalize_plugin_tool_name(&tool.name);
            if canonical.is_empty() {
                return Err(format!("plugin '{}' has a tool with an empty name", manifest.name));
            }
            if self.tools.contains_key(&canonical) {
                return Err(format!(
                    "plugin tool '{canonical}' is already registered"
                ));
            }
            let risk = match tool.risk.trim().to_ascii_lowercase().as_str() {
                "" | RISK_AUTO => RISK_AUTO.to_string(),
                RISK_CONFIRM => RISK_CONFIRM.to_string(),
                other => {
                    return Err(format!(
                        "plugin tool '{canonical}' has invalid risk '{other}'"
                    ))
                }
            };
            let parameters = if tool.parameters.is_object() {
                tool.parameters.clone()
            } else {
                default_parameters()
            };
            let handler = if tool.handler.trim().is_empty() {
                "echo".to_string()
            } else {
                tool.handler.trim().to_ascii_lowercase()
            };
            let display = display_name_for(&canonical);
            self.tools.insert(
                canonical.clone(),
                PluginToolInfo {
                    canonical,
                    display,
                    description: tool.description.clone(),
                    parameters,
                    risk,
                    handler,
                    plugin: manifest.name.clone(),
                    server: None,
                    remote_name: None,
                },
            );
        }
        Ok(())
    }

    pub fn load_file(&mut self, path: &Path) -> Result<usize, String> {
        let text = fs::read_to_string(path)
            .map_err(|err| format!("failed to read plugin manifest '{}': {err}", path.display()))?;
        let value: Value = serde_json::from_str(&text)
            .map_err(|err| format!("invalid plugin manifest '{}': {err}", path.display()))?;
        let format = value.get("format").and_then(Value::as_str);
        if format == Some(MCP_SERVER_FORMAT) || format == Some(LEGACY_MCP_SERVER_FORMAT) {
            let config: McpServerConfig = serde_json::from_value(value).map_err(|err| {
                format!("invalid MCP server config '{}': {err}", path.display())
            })?;
            return self.register_mcp_server(&config);
        }
        let manifest: PluginManifest = serde_json::from_value(value)
            .map_err(|err| format!("invalid plugin manifest '{}': {err}", path.display()))?;
        let count = manifest.tools.len();
        self.register_manifest(&manifest)?;
        Ok(count)
    }

    pub fn load_dir(&mut self, dir: &Path) -> Result<usize, String> {
        if !dir.is_dir() {
            return Ok(0);
        }
        let mut total = 0;
        let entries = fs::read_dir(dir)
            .map_err(|err| format!("failed to read plugin directory '{}': {err}", dir.display()))?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && path.extension().and_then(|ext| ext.to_str()) == Some("json") {
                total += self.load_file(&path)?;
            }
        }
        Ok(total)
    }

    /// Launch an external MCP server over stdio, handshake, and register its tools.
    pub fn register_mcp_server(&mut self, config: &McpServerConfig) -> Result<usize, String> {
        config.validate()?;
        if self.mcp_clients.contains_key(&config.name) {
            return Err(format!(
                "MCP server '{}' is already registered",
                config.name
            ));
        }
        let mut client = McpClient::connect(config)?;
        let specs = client.list_tools()?;
        let risk = config.risk.trim().to_ascii_lowercase();
        let mut registered = Vec::new();
        for spec in specs {
            let canonical =
                normalize_plugin_tool_name(&format!("mcp__{}__{}", config.name, spec.name));
            if canonical.is_empty() {
                return Err(format!(
                    "MCP server '{}' has a tool with an empty name",
                    config.name
                ));
            }
            if self.tools.contains_key(&canonical)
                || registered
                    .iter()
                    .any(|tool: &PluginToolInfo| tool.canonical == canonical)
            {
                return Err(format!(
                    "MCP server '{}' tool '{}' conflicts with existing tool '{canonical}'",
                    config.name, spec.name
                ));
            }
            let display = display_name_for(&canonical);
            registered.push(PluginToolInfo {
                canonical,
                display,
                description: spec.description,
                parameters: spec.parameters,
                risk: risk.clone(),
                handler: "mcp".to_string(),
                plugin: format!("mcp:{}", config.name),
                server: Some(config.name.clone()),
                remote_name: Some(spec.name),
            });
        }
        let count = registered.len();
        self.mcp_clients
            .insert(config.name.clone(), Arc::new(Mutex::new(client)));
        for tool in registered {
            self.tools.insert(tool.canonical.clone(), tool);
        }
        Ok(count)
    }

    pub fn mcp_server_count(&self) -> usize {
        self.mcp_clients.len()
    }

    /// Close all external MCP server connections and return how many were closed.
    pub fn shutdown_mcp_servers(&self) -> usize {
        let mut closed = 0;
        for client in self.mcp_clients.values() {
            if let Ok(mut guard) = client.lock() {
                if !guard.is_closed() {
                    guard.shutdown();
                    closed += 1;
                }
            }
        }
        closed
    }

    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }

    pub fn len(&self) -> usize {
        self.tools.len()
    }

    pub fn tools(&self) -> Vec<PluginToolInfo> {
        self.tools.values().cloned().collect()
    }

    pub fn tool(&self, canonical: &str) -> Option<&PluginToolInfo> {
        self.tools.get(canonical)
    }

    pub fn invoke(&self, canonical: &str, args: &Value) -> Result<String, String> {
        let tool = self
            .tools
            .get(canonical)
            .cloned()
            .ok_or_else(|| format!("unknown plugin tool: {canonical}"))?;
        match tool.handler.as_str() {
            "echo" => {
                let message = args
                    .get("message")
                    .and_then(|value| value.as_str())
                    .unwrap_or("")
                    .to_string();
                Ok(format!(
                    "plugin: {}\ntool: {}\nhandler: echo\necho: {}\nstatus: ok",
                    tool.plugin, tool.display, message
                ))
            }
            "sum" => {
                let values = args
                    .get("values")
                    .and_then(|value| value.as_array())
                    .ok_or_else(|| "sum handler expects a numeric 'values' array".to_string())?;
                let mut total = 0.0f64;
                for value in values {
                    let number = value
                        .as_f64()
                        .ok_or_else(|| "sum handler values must be numbers".to_string())?;
                    total += number;
                }
                Ok(format!(
                    "plugin: {}\ntool: {}\nhandler: sum\nsum: {:.3}\nstatus: ok",
                    tool.plugin, tool.display, total
                ))
            }
            "mcp" => {
                let server = tool.server.as_deref().ok_or_else(|| {
                    format!("MCP tool '{canonical}' has no bound server")
                })?;
                let remote = tool.remote_name.as_deref().ok_or_else(|| {
                    format!("MCP tool '{canonical}' has no remote tool name")
                })?;
                let client = self.mcp_clients.get(server).ok_or_else(|| {
                    format!("MCP server '{server}' is not connected")
                })?;
                let mut guard = client.lock().map_err(|_| {
                    format!("MCP server '{server}' client lock is poisoned")
                })?;
                guard.call_tool(remote, args)
            }
            other => Err(format!(
                "plugin tool '{canonical}' uses unsupported handler '{other}'"
            )),
        }
    }
}

pub fn normalize_plugin_tool_name(raw: &str) -> String {
    let mut name = raw
        .trim()
        .to_ascii_lowercase()
        .replace('.', "_")
        .replace('-', "_")
        .replace(' ', "_");
    while name.contains("__") {
        name = name.replace("__", "_");
    }
    name
}

fn display_name_for(canonical: &str) -> String {
    match canonical.split_once('_') {
        Some((namespace, rest)) => format!("{namespace}.{rest}"),
        None => canonical.to_string(),
    }
}

/// Convert MCP `tools/list` entries into a plugin manifest for optional bridging.
pub fn manifest_from_mcp_tools(server: &str, tools: &[Value]) -> Result<PluginManifest, String> {
    let mut specs = Vec::new();
    for entry in tools {
        let name = entry
            .get("name")
            .and_then(|value| value.as_str())
            .ok_or_else(|| "MCP tool entry is missing a name".to_string())?;
        let description = entry
            .get("description")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_string();
        let parameters = entry
            .get("inputSchema")
            .cloned()
            .unwrap_or_else(default_parameters);
        specs.push(PluginToolSpec {
            name: format!("{}__{}", server, name),
            description,
            parameters,
            risk: RISK_CONFIRM.to_string(),
            handler: "mcp".to_string(),
        });
    }
    Ok(PluginManifest {
        format: PLUGIN_FORMAT.to_string(),
        name: server.to_string(),
        version: PLUGIN_VERSION,
        description: format!("MCP bridge tools from {server}"),
        capabilities: PluginCapabilities::default(),
        tools: specs,
    })
}

fn validate_plugin_capabilities(
    name: &str,
    capabilities: &PluginCapabilities,
) -> Result<(), String> {
    if capabilities.process {
        return Err(format!(
            "plugin '{name}' requests process capability that is not granted by host policy"
        ));
    }
    if capabilities.network {
        return Err(format!(
            "plugin '{name}' requests network capability that is not granted by host policy"
        ));
    }
    for path in &capabilities.files {
        if path.trim().is_empty() {
            return Err(format!(
                "plugin '{name}' declares an empty filesystem capability path"
            ));
        }
    }
    if !capabilities.files.is_empty() {
        return Err(format!(
            "plugin '{name}' requests filesystem capability that is not granted by host policy"
        ));
    }
    Ok(())
}
