//! Schema-driven tool and plugin registration for the CAD agent harness.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const PLUGIN_FORMAT: &str = "3dexplorer-tool-plugin";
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
    pub tools: Vec<PluginToolSpec>,
}

fn default_format() -> String {
    PLUGIN_FORMAT.to_string()
}

fn default_version() -> u32 {
    PLUGIN_VERSION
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
}

#[derive(Clone, Debug, Default)]
pub struct PluginRegistry {
    tools: BTreeMap<String, PluginToolInfo>,
}

impl PluginRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_manifest(&mut self, manifest: &PluginManifest) -> Result<(), String> {
        if manifest.format != PLUGIN_FORMAT {
            return Err(format!(
                "unsupported plugin manifest format '{}'",
                manifest.format
            ));
        }
        if manifest.name.trim().is_empty() {
            return Err("plugin manifest name must not be empty".to_string());
        }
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
                },
            );
        }
        Ok(())
    }

    pub fn load_file(&mut self, path: &Path) -> Result<usize, String> {
        let text = fs::read_to_string(path)
            .map_err(|err| format!("failed to read plugin manifest '{}': {err}", path.display()))?;
        let manifest: PluginManifest = serde_json::from_str(&text)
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
            if path.extension().and_then(|ext| ext.to_str()) == Some("json") {
                total += self.load_file(&path)?;
            }
        }
        Ok(total)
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
        tools: specs,
    })
}
