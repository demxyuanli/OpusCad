//! External MCP stdio client transport and server configuration.

mod server;

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub use server::serve_stdio_echo;

pub const MCP_SERVER_FORMAT: &str = "opuscad-mcp-server";
pub const LEGACY_MCP_SERVER_FORMAT: &str = "3dexplorer-mcp-server";
pub const MCP_PROTOCOL_VERSION: &str = "2025-06-18";
pub const DEFAULT_MCP_TIMEOUT_MS: u64 = 8000;

fn default_mcp_format() -> String {
    MCP_SERVER_FORMAT.to_string()
}

fn default_mcp_risk() -> String {
    crate::RISK_CONFIRM.to_string()
}

fn default_timeout_ms() -> u64 {
    DEFAULT_MCP_TIMEOUT_MS
}

/// Least-privilege capability declaration for an external MCP process.
/// Launching a process requires `process: true`; network and filesystem
/// capabilities are rejected unless the host grants them (none granted).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct McpCapabilities {
    #[serde(default)]
    pub process: bool,
    #[serde(default)]
    pub network: bool,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub env: Vec<String>,
}

/// Configuration for one external MCP server launched over stdio.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct McpServerConfig {
    #[serde(default = "default_mcp_format")]
    pub format: String,
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default = "default_mcp_risk")]
    pub risk: String,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
    #[serde(default)]
    pub capabilities: McpCapabilities,
}

impl McpServerConfig {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.format != MCP_SERVER_FORMAT && self.format != LEGACY_MCP_SERVER_FORMAT {
            return Err(format!(
                "unsupported MCP server config format '{}'",
                self.format
            ));
        }
        if self.name.trim().is_empty() {
            return Err("MCP server name must not be empty".to_string());
        }
        if self.name.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
            return Err(format!("MCP server name '{}' contains whitespace", self.name));
        }
        if self.command.trim().is_empty() {
            return Err(format!(
                "MCP server '{}' command must not be empty",
                self.name
            ));
        }
        let risk = self.risk.trim().to_ascii_lowercase();
        if risk != crate::RISK_AUTO && risk != crate::RISK_CONFIRM {
            return Err(format!(
                "MCP server '{}' has invalid risk '{}'",
                self.name, self.risk
            ));
        }
        if self.timeout_ms < 100 || self.timeout_ms > 60_000 {
            return Err(format!(
                "MCP server '{}' timeout_ms must be between 100 and 60000",
                self.name
            ));
        }
        if !self.capabilities.process {
            return Err(format!(
                "MCP server '{}' must declare capabilities.process=true before launching an external process",
                self.name
            ));
        }
        if self.capabilities.network {
            return Err(format!(
                "MCP server '{}' requests network capability that is not granted by host policy",
                self.name
            ));
        }
        if !self.capabilities.files.is_empty() {
            return Err(format!(
                "MCP server '{}' requests filesystem capability that is not granted by host policy",
                self.name
            ));
        }
        for key in self.env.keys() {
            if !self.capabilities.env.iter().any(|allowed| allowed == key) {
                return Err(format!(
                    "MCP server '{}' passes undeclared environment variable '{key}'",
                    self.name
                ));
            }
        }
        for key in &self.capabilities.env {
            if key.trim().is_empty() || key.contains('=') {
                return Err(format!(
                    "MCP server '{}' declares an invalid environment capability '{key}'",
                    self.name
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn normalized(&self) -> Self {
        let mut next = self.clone();
        next.command = expand_executable(&next.command);
        next.args = next.args.iter().map(|arg| expand_executable(arg)).collect();
        next.risk = next.risk.trim().to_ascii_lowercase();
        next
    }
}

fn expand_executable(raw: &str) -> String {
    if !raw.contains("{exe}") {
        return raw.to_string();
    }
    let exe = std::env::current_exe()
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_default();
    raw.replace("{exe}", &exe)
}

/// One tool advertised by an MCP server via `tools/list`.
#[derive(Clone, Debug)]
pub(crate) struct McpToolSpec {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

/// Line-delimited JSON-RPC client for an external MCP stdio server.
pub(crate) struct McpClient {
    server: String,
    child: Child,
    stdin: Option<ChildStdin>,
    rx: Receiver<String>,
    next_id: u64,
    timeout: Duration,
    closed: bool,
    cleaned: bool,
}

impl McpClient {
    pub(crate) fn connect(config: &McpServerConfig) -> Result<Self, String> {
        config.validate()?;
        let config = config.normalized();
        let mut command = Command::new(&config.command);
        command
            .args(&config.args)
            .envs(&config.env)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(cwd) = config.cwd.as_deref() {
            let path = Path::new(cwd);
            if !path.is_dir() {
                return Err(format!(
                    "MCP server '{}' working directory does not exist: {cwd}",
                    config.name
                ));
            }
            command.current_dir(path);
        }
        let mut child = command.spawn().map_err(|err| {
            format!(
                "failed to start MCP server '{}' with '{}': {err}",
                config.name, config.command
            )
        })?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| format!("MCP server '{}' stdin was not piped", config.name))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| format!("MCP server '{}' stdout was not piped", config.name))?;
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name(format!("mcp-{}", config.name))
            .spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines() {
                    match line {
                        Ok(line) => {
                            if tx.send(line).is_err() {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
            })
            .map_err(|err| {
                format!(
                    "failed to start MCP reader thread for '{}': {err}",
                    config.name
                )
            })?;
        let timeout = Duration::from_millis(config.timeout_ms);
        let mut client = Self {
            server: config.name.clone(),
            child,
            stdin: Some(stdin),
            rx,
            next_id: 0,
            timeout,
            closed: false,
            cleaned: false,
        };
        client.initialize()?;
        Ok(client)
    }

    fn initialize(&mut self) -> Result<(), String> {
        let result = self.request(
            "initialize",
            json!({
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": {
                    "name": "opuscad",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }),
        )?;
        if !result.is_object() {
            return Err(format!(
                "MCP server '{}' returned an invalid initialize result",
                self.server
            ));
        }
        self.notify("notifications/initialized", None)?;
        Ok(())
    }

    pub(crate) fn list_tools(&mut self) -> Result<Vec<McpToolSpec>, String> {
        let mut tools = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..100 {
            let params = match cursor.as_deref() {
                Some(value) => json!({ "cursor": value }),
                None => json!({}),
            };
            let result = self.request("tools/list", params)?;
            let entries = result
                .get("tools")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    format!(
                        "MCP server '{}' returned an invalid tools/list result",
                        self.server
                    )
                })?;
            for entry in entries {
                let name = entry
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        format!("MCP server '{}' returned a tool without a name", self.server)
                    })?;
                if name.trim().is_empty() {
                    return Err(format!(
                        "MCP server '{}' returned a tool with an empty name",
                        self.server
                    ));
                }
                let description = entry
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let parameters = match entry.get("inputSchema") {
                    Some(schema) if schema.is_object() => schema.clone(),
                    _ => json!({ "type": "object", "properties": {} }),
                };
                tools.push(McpToolSpec {
                    name: name.to_string(),
                    description,
                    parameters,
                });
            }
            cursor = result
                .get("nextCursor")
                .and_then(Value::as_str)
                .map(str::to_string);
            if cursor.is_none() {
                break;
            }
        }
        Ok(tools)
    }

    pub(crate) fn call_tool(&mut self, remote_name: &str, arguments: &Value) -> Result<String, String> {
        let result = self.request(
            "tools/call",
            json!({
                "name": remote_name,
                "arguments": arguments,
            }),
        )?;
        let is_error = result
            .get("isError")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let mut parts = Vec::new();
        if let Some(content) = result.get("content").and_then(Value::as_array) {
            for item in content {
                let kind = item
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown");
                match kind {
                    "text" => {
                        if let Some(text) = item.get("text").and_then(Value::as_str) {
                            parts.push(text.to_string());
                        }
                    }
                    "resource" => {
                        if let Some(text) = item
                            .get("resource")
                            .and_then(|value| value.get("text"))
                            .and_then(Value::as_str)
                        {
                            parts.push(text.to_string());
                        }
                    }
                    other => parts.push(format!("[{other} content]")),
                }
            }
        }
        if parts.is_empty() {
            if let Some(structured) = result.get("structuredContent") {
                parts.push(structured.to_string());
            }
        }
        let text = if parts.is_empty() {
            "(empty result)".to_string()
        } else {
            parts.join("\n")
        };
        if is_error {
            return Err(format!(
                "MCP tool '{}' on server '{}' failed: {text}",
                remote_name, self.server
            ));
        }
        Ok(text)
    }

    fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        if self.closed {
            return Err(format!("MCP server '{}' connection is closed", self.server));
        }
        let id = self.next_id + 1;
        self.next_id = id;
        let message = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        self.write_line(&message)?;
        let deadline = Instant::now() + self.timeout;
        loop {
            let now = Instant::now();
            if now >= deadline {
                return Err(format!(
                    "MCP server '{}' timed out after {} ms waiting for {method}",
                    self.server,
                    self.timeout.as_millis()
                ));
            }
            let line = match self.rx.recv_timeout(deadline - now) {
                Ok(line) => line,
                Err(RecvTimeoutError::Timeout) => {
                    return Err(format!(
                        "MCP server '{}' timed out after {} ms waiting for {method}",
                        self.server,
                        self.timeout.as_millis()
                    ));
                }
                Err(RecvTimeoutError::Disconnected) => {
                    self.closed = true;
                    return Err(format!(
                        "MCP server '{}' closed its output while waiting for {method}",
                        self.server
                    ));
                }
            };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let message: Value = match serde_json::from_str(trimmed) {
                Ok(value) => value,
                Err(_) => continue,
            };
            if message.get("id").and_then(Value::as_u64) == Some(id) {
                if let Some(error) = message.get("error") {
                    let text = error
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("unknown JSON-RPC error");
                    return Err(format!(
                        "MCP server '{}' {method} failed: {text}",
                        self.server
                    ));
                }
                return Ok(message.get("result").cloned().unwrap_or(Value::Null));
            }
            if let Some(reply_id) = message.get("id") {
                if message.get("method").is_some() {
                    self.reply_to_server_request(reply_id)?;
                }
            }
        }
    }

    fn reply_to_server_request(&mut self, id: &Value) -> Result<(), String> {
        let response = json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": "client does not support this method" }
        });
        self.write_line(&response)
    }

    fn notify(&mut self, method: &str, params: Option<Value>) -> Result<(), String> {
        let mut message = json!({
            "jsonrpc": "2.0",
            "method": method,
        });
        if let Some(params) = params {
            message["params"] = params;
        }
        self.write_line(&message)
    }

    fn write_line(&mut self, message: &Value) -> Result<(), String> {
        let text = serde_json::to_string(message)
            .map_err(|err| format!("failed to encode MCP request: {err}"))?;
        let write_result = match self.stdin.as_mut() {
            Some(stdin) => stdin
                .write_all(text.as_bytes())
                .and_then(|_| stdin.write_all(b"\n"))
                .and_then(|_| stdin.flush()),
            None => {
                return Err(format!("MCP server '{}' stdin is closed", self.server));
            }
        };
        write_result.map_err(|err| {
            self.closed = true;
            format!("failed to write to MCP server '{}': {err}", self.server)
        })
    }

    pub(crate) fn shutdown(&mut self) {
        if self.cleaned {
            return;
        }
        self.cleaned = true;
        self.closed = true;
        self.stdin.take();
        let deadline = Instant::now() + Duration::from_millis(250);
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) => {
                    if Instant::now() >= deadline {
                        break;
                    }
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.closed
    }
}

impl std::fmt::Debug for McpClient {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("McpClient")
            .field("server", &self.server)
            .field("closed", &self.closed)
            .field("pid", &self.child.id())
            .finish()
    }
}

impl Drop for McpClient {
    fn drop(&mut self) {
        self.shutdown();
    }
}
