//! Built-in deterministic MCP stdio echo server for demos and evaluation.

use std::io::{self, BufRead, Write};

use serde_json::{json, Value};

use super::MCP_PROTOCOL_VERSION;

const SERVER_NAME: &str = "3dexplorer-echo-mcp";
const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Serve MCP JSON-RPC requests over stdin/stdout until stdin closes.
pub fn serve_stdio_echo() -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut writer = stdout.lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|err| format!("failed to read MCP request: {err}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let message: Value = match serde_json::from_str(trimmed) {
            Ok(value) => value,
            Err(_) => continue,
        };
        let Some(id) = message.get("id").cloned() else {
            continue;
        };
        let method = message
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or("");
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        let response = match handle_request(method, &params) {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err(error) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32601, "message": error }
            }),
        };
        let text = serde_json::to_string(&response)
            .map_err(|err| format!("failed to encode MCP response: {err}"))?;
        writer
            .write_all(text.as_bytes())
            .and_then(|_| writer.write_all(b"\n"))
            .and_then(|_| writer.flush())
            .map_err(|err| format!("failed to write MCP response: {err}"))?;
    }
    Ok(())
}

fn handle_request(method: &str, params: &Value) -> Result<Value, String> {
    match method {
        "initialize" => {
            let version = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or(MCP_PROTOCOL_VERSION);
            Ok(json!({
                "protocolVersion": version,
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": { "name": SERVER_NAME, "version": SERVER_VERSION }
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "tools/call" => Ok(call_tool(params)),
        other => Err(format!("method not found: {other}")),
    }
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "echo",
            "description": "Echo a message back through the MCP stdio server.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "message": { "type": "string", "description": "Message text to echo." }
                },
                "required": ["message"],
                "additionalProperties": false
            }
        },
        {
            "name": "sum",
            "description": "Sum an array of numbers through the MCP stdio server.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "values": {
                        "type": "array",
                        "items": { "type": "number" },
                        "description": "Numbers to add."
                    }
                },
                "required": ["values"],
                "additionalProperties": false
            }
        }
    ])
}

fn tool_result(text: String, is_error: bool) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": is_error
    })
}

fn call_tool(params: &Value) -> Value {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let arguments = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    match name {
        "echo" => match arguments.get("message").and_then(Value::as_str) {
            Some(message) => tool_result(format!("mcp echo: {message}"), false),
            None => tool_result(
                "echo requires a string 'message' argument".to_string(),
                true,
            ),
        },
        "sum" => {
            let values = match arguments.get("values").and_then(Value::as_array) {
                Some(values) => values,
                None => {
                    return tool_result(
                        "sum requires a numeric 'values' array".to_string(),
                        true,
                    )
                }
            };
            let mut total = 0.0f64;
            for value in values {
                match value.as_f64() {
                    Some(number) => total += number,
                    None => {
                        return tool_result(
                            "sum values must be numbers".to_string(),
                            true,
                        )
                    }
                }
            }
            tool_result(format!("mcp sum: {total:.3}"), false)
        }
        other => tool_result(format!("unknown MCP tool: {other}"), true),
    }
}
