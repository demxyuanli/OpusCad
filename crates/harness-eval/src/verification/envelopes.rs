//! Tool envelope and build expectation helpers used by extended scenarios.

use crate::scenarios::ScenarioRun;

fn tool_envelopes(run: &ScenarioRun<'_>, tool: &str) -> Vec<serde_json::Value> {
    run.snapshot
        .timeline
        .iter()
        .filter(|entry| entry.kind == "tool")
        .filter_map(|entry| serde_json::from_str::<serde_json::Value>(&entry.output).ok())
        .filter(|value| value.get("tool").and_then(|item| item.as_str()) == Some(tool))
        .collect()
}

pub(crate) fn expect_tool_ok(run: &ScenarioRun<'_>, tool: &str) -> Result<(), String> {
    let entries = tool_envelopes(run, tool);
    if entries
        .iter()
        .any(|value| value.get("ok").and_then(|item| item.as_bool()) == Some(true))
    {
        return Ok(());
    }
    Err(format!("expected a successful '{tool}' tool envelope"))
}

pub(crate) fn expect_tool_ok_count(
    run: &ScenarioRun<'_>,
    tool: &str,
    minimum: usize,
) -> Result<(), String> {
    let count = tool_envelopes(run, tool)
        .iter()
        .filter(|value| value.get("ok").and_then(|item| item.as_bool()) == Some(true))
        .count();
    if count < minimum {
        return Err(format!(
            "expected at least {minimum} successful '{tool}' envelope(s), got {count}"
        ));
    }
    Ok(())
}

pub(crate) fn expect_tool_message_contains(
    run: &ScenarioRun<'_>,
    tool: &str,
    needle: &str,
) -> Result<(), String> {
    let found = tool_envelopes(run, tool).iter().any(|value| {
        value.get("ok").and_then(|item| item.as_bool()) == Some(true)
            && value
                .get("message")
                .and_then(|item| item.as_str())
                .map(|message| message.contains(needle))
                .unwrap_or(false)
    });
    if !found {
        return Err(format!("no successful '{tool}' envelope contained '{needle}'"));
    }
    Ok(())
}

pub(crate) fn expect_last_feature(
    run: &ScenarioRun<'_>,
    kind: &str,
    label_contains: &str,
) -> Result<(), String> {
    let history = run.executor.history_snapshot();
    let Some(last) = history.features.last() else {
        return Err("feature history is empty".to_string());
    };
    if last.kind != kind {
        return Err(format!(
            "expected last feature kind '{kind}', got '{}'",
            last.kind
        ));
    }
    if !last.editable {
        return Err(format!("expected editable {kind} feature"));
    }
    if !label_contains.is_empty() && !last.label.contains(label_contains) {
        return Err(format!(
            "expected {kind} label to contain '{label_contains}', got '{}'",
            last.label
        ));
    }
    Ok(())
}

pub(crate) fn expect_build_label_contains(
    run: &ScenarioRun<'_>,
    needle: &str,
) -> Result<(), String> {
    let Some(build) = run.executor.last_build() else {
        return Err("no geometry was built".to_string());
    };
    if !build.label.contains(needle) {
        return Err(format!(
            "expected build label to contain '{needle}', got '{}'",
            build.label
        ));
    }
    Ok(())
}

pub(crate) fn expect_volume_between(
    run: &ScenarioRun<'_>,
    min: f64,
    max: f64,
) -> Result<(), String> {
    let Some(build) = run.executor.last_build() else {
        return Err("no geometry was built".to_string());
    };
    if build.volume < min || build.volume > max {
        return Err(format!(
            "volume {:.3} is outside range [{:.3}, {:.3}]",
            build.volume, min, max
        ));
    }
    Ok(())
}

pub(crate) fn expect_capture_saved(
    run: &ScenarioRun<'_>,
    tool: &str,
) -> Result<(), String> {
    let entries = tool_envelopes(run, tool);
    let Some(last) = entries
        .iter()
        .rev()
        .find(|value| value.get("ok").and_then(|item| item.as_bool()) == Some(true))
    else {
        return Err("no successful capture envelope was recorded".to_string());
    };
    let path = last
        .get("metrics")
        .and_then(|metrics| metrics.get("capture_path"))
        .and_then(|value| value.as_str())
        .ok_or_else(|| "capture envelope is missing capture_path metric".to_string())?;
    if !path.starts_with("captures/") {
        return Err(format!("capture path '{path}' is outside captures/"));
    }
    if !run.executor.sandbox_root().join(path).is_file() {
        return Err(format!("capture file '{path}' was not written"));
    }
    let has_image = run
        .history
        .iter()
        .any(|message| matches!(message, harness_ai::ChatMessage::UserImage { image_data_url, .. } if image_data_url.starts_with("data:image/png;base64,")));
    if !has_image {
        return Err("capture image was not injected into chat history".to_string());
    }
    if run
        .snapshot
        .last_capture
        .as_deref()
        .map(|text| text.trim().is_empty())
        .unwrap_or(true)
    {
        return Err("snapshot last_capture is empty".to_string());
    }
    Ok(())
}

pub(crate) fn expect_tool_failure_count(
    run: &ScenarioRun<'_>,
    expected: usize,
) -> Result<(), String> {
    if run.tool_failures != expected {
        return Err(format!(
            "expected {expected} tool failure(s), got {}",
            run.tool_failures
        ));
    }
    Ok(())
}
