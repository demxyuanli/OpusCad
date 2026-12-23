//! Deterministic scenarios for the external MCP stdio client transport.

use std::collections::BTreeMap;
use std::fs;

use harness_plugin::{McpServerConfig, MCP_SERVER_FORMAT, RISK_CONFIRM};
use serde_json::json;

use crate::executor::{ApprovalPolicy, HeadlessExecutor};
use crate::provider::{RecoveryPlan, RecoveryStep, ScenarioProvider};
use crate::scenarios::{Scenario, ScenarioRun};
use crate::verification::{
    expect_denied, expect_tool_failure, expect_tool_failure_count, expect_tool_message_contains,
    expect_tool_ok,
};

const ECHO_TOOL: &str = "mcp_demo_echo";
const SUM_TOOL: &str = "mcp_demo_sum";
const ECHO_DISPLAY: &str = "mcp.demo_echo";
const SUM_DISPLAY: &str = "mcp.demo_sum";

fn step(tool: &str, arguments: serde_json::Value) -> RecoveryStep {
    RecoveryStep::new(tool, arguments)
}

fn mcp_demo_config() -> McpServerConfig {
    McpServerConfig {
        format: MCP_SERVER_FORMAT.to_string(),
        name: "demo".to_string(),
        command: "{exe}".to_string(),
        args: vec!["--mcp-echo-server".to_string()],
        env: BTreeMap::new(),
        cwd: None,
        risk: RISK_CONFIRM.to_string(),
        timeout_ms: 8000,
        capabilities: harness_plugin::McpCapabilities {
            process: true,
            ..Default::default()
        },
    }
}

fn preload_mcp_demo(executor: &mut HeadlessExecutor) -> Result<(), String> {
    let plugins_dir = executor.sandbox_root().join("plugins");
    fs::create_dir_all(&plugins_dir)
        .map_err(|err| format!("failed to create plugins directory: {err}"))?;
    let config = mcp_demo_config();
    let text = serde_json::to_string_pretty(&config)
        .map_err(|err| format!("failed to encode MCP server config: {err}"))?;
    fs::write(plugins_dir.join("mcp-demo.json"), text)
        .map_err(|err| format!("failed to write MCP server config: {err}"))?;
    let registered = executor.load_plugin_dir()?;
    if registered != 2 {
        return Err(format!(
            "expected 2 MCP tools from the demo server, registered {registered}"
        ));
    }
    Ok(())
}

fn verify_mcp_stdio_tools(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_tool_failure_count(run, 0)?;
    expect_tool_ok(run, ECHO_TOOL)?;
    expect_tool_message_contains(run, ECHO_TOOL, "mcp echo: hello mcp")?;
    expect_tool_ok(run, SUM_TOOL)?;
    expect_tool_message_contains(run, SUM_TOOL, "mcp sum: 7.000")?;
    let registry = run.executor.plugin_registry();
    let tool = registry
        .tool(ECHO_TOOL)
        .ok_or_else(|| "demo MCP echo tool was not registered".to_string())?;
    if tool.risk != RISK_CONFIRM || tool.server.as_deref() != Some("demo") {
        return Err(format!("unexpected MCP tool registration: {tool:?}"));
    }
    if run.executor.approval_requests() < 2 || run.executor.denied_approvals() != 0 {
        return Err(format!(
            "expected confirmed MCP tool approvals, got requests={} denied={}",
            run.executor.approval_requests(),
            run.executor.denied_approvals()
        ));
    }
    if registry.mcp_server_count() != 1 {
        return Err(format!(
            "expected 1 MCP server connection, got {}",
            registry.mcp_server_count()
        ));
    }
    if registry.shutdown_mcp_servers() != 1 {
        return Err("shutdown did not close the MCP server connection".to_string());
    }
    if registry.shutdown_mcp_servers() != 0 {
        return Err("second shutdown closed an already closed MCP connection".to_string());
    }
    match registry.invoke(ECHO_TOOL, &json!({ "message": "after close" })) {
        Err(err) if err.contains("closed") => {}
        Err(err) => return Err(format!("unexpected post-shutdown MCP error: {err}")),
        Ok(_) => return Err("MCP tool still succeeded after shutdown".to_string()),
    }
    Ok(())
}

fn verify_mcp_stdio_denied(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_denied(run)?;
    if run.executor.denied_approvals() == 0 {
        return Err("MCP confirmation denial was not recorded by the approval channel".to_string());
    }
    let executed = run.snapshot.timeline.iter().any(|entry| {
        entry.kind == "tool"
            && entry.tool == ECHO_DISPLAY
            && entry.status == "done"
            && entry.output.contains("mcp echo:")
    });
    if executed {
        return Err("denied MCP tool call still executed on the server".to_string());
    }
    let registry = run.executor.plugin_registry();
    if registry.shutdown_mcp_servers() != 1 {
        return Err("denied scenario did not close the MCP server connection".to_string());
    }
    Ok(())
}

fn verify_mcp_stdio_recovery(run: &ScenarioRun<'_>) -> Result<(), String> {
    expect_tool_failure(run)?;
    expect_tool_ok(run, SUM_TOOL)?;
    expect_tool_message_contains(run, SUM_TOOL, "mcp sum: 9.000")?;
    let failed_call = run.snapshot.timeline.iter().any(|entry| {
        entry.kind == "tool" && entry.tool == SUM_DISPLAY && entry.status == "error"
    });
    if !failed_call {
        return Err("missing failed MCP tool call before the retry".to_string());
    }
    let registry = run.executor.plugin_registry();
    if registry.shutdown_mcp_servers() != 1 {
        return Err("recovery scenario did not close the MCP server connection".to_string());
    }
    Ok(())
}

fn scripted(turns: Vec<Vec<RecoveryStep>>) -> ScenarioProvider {
    ScenarioProvider::Scripted(turns)
}

fn recovery(first: RecoveryStep, retry: RecoveryStep) -> ScenarioProvider {
    ScenarioProvider::Recovery(RecoveryPlan { first, retry })
}

/// External MCP stdio scenarios appended to the benchmark.
pub(crate) fn mcp_scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            id: "mcp_stdio_tools",
            title: "Handshake with an external MCP stdio server, list tools, call them, and shut down",
            prompts: vec!["Run MCP tools"],
            provider: scripted(vec![vec![
                step(ECHO_TOOL, json!({ "message": "hello mcp" })),
                step(SUM_TOOL, json!({ "values": [1.5, 2.5, 3.0] })),
            ]]),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: Some(preload_mcp_demo),
            recovery: false,
            verify: verify_mcp_stdio_tools,
        },
        Scenario {
            id: "mcp_stdio_denied",
            title: "Deny a confirm-risk MCP tool call without executing it on the server",
            prompts: vec!["Run MCP echo"],
            provider: scripted(vec![vec![step(ECHO_TOOL, json!({ "message": "blocked" }))]]),
            approval: ApprovalPolicy::DenyAll,
            faults: Vec::new(),
            preload: Some(preload_mcp_demo),
            recovery: false,
            verify: verify_mcp_stdio_denied,
        },
        Scenario {
            id: "recovery_mcp_args",
            title: "Recover from invalid MCP tool arguments with a corrected retry",
            prompts: vec!["Sum through MCP"],
            provider: recovery(
                step(SUM_TOOL, json!({})),
                step(SUM_TOOL, json!({ "values": [2.0, 3.0, 4.0] })),
            ),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: Some(preload_mcp_demo),
            recovery: true,
            verify: verify_mcp_stdio_recovery,
        },
    ]
}
