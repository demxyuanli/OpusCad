//! Shared expectation helpers for scenario verification checks.

use crate::scenarios::ScenarioRun;

fn last_failed_tool_message(run: &ScenarioRun<'_>) -> String {
    run.snapshot
        .timeline
        .iter()
        .rev()
        .filter(|entry| entry.kind == "tool" && entry.status == "error")
        .find_map(|entry| {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&entry.output) {
                value
                    .get("message")
                    .and_then(|item| item.as_str())
                    .map(str::to_string)
            } else {
                Some(entry.output.clone())
            }
        })
        .unwrap_or_default()
}

pub(crate) fn expect_verified(run: &ScenarioRun<'_>) -> Result<(), String> {
    let failures = run.executor.verification_failures();
    if failures > 0 {
        let detail = last_failed_tool_message(run);
        if detail.is_empty() {
            return Err(format!("{failures} verification failure(s) observed"));
        }
        return Err(format!(
            "{failures} verification failure(s) observed; last tool error: {detail}"
        ));
    }
    let Some(build) = run.executor.last_build() else {
        return Err("no geometry was built".to_string());
    };
    if !build.verification.passed {
        return Err(format!(
            "final geometry verification failed: {}",
            build.verification.summary()
        ));
    }
    Ok(())
}

pub(crate) fn expect_volume(
    run: &ScenarioRun<'_>,
    target: f64,
    tolerance: f64,
) -> Result<(), String> {
    let Some(build) = run.executor.last_build() else {
        return Err("no geometry was built".to_string());
    };
    if (build.volume - target).abs() > tolerance {
        return Err(format!(
            "volume {:.3} is outside {:.3} +/- {:.3}",
            build.volume, target, tolerance
        ));
    }
    Ok(())
}

pub(crate) fn expect_features(run: &ScenarioRun<'_>, count: usize) -> Result<(), String> {
    let actual = run.executor.current_feature_count();
    if actual != count {
        return Err(format!("expected {count} feature(s), got {actual}"));
    }
    Ok(())
}

pub(crate) fn expect_max_calls(run: &ScenarioRun<'_>, limit: usize) -> Result<(), String> {
    if run.tool_calls > limit {
        return Err(format!(
            "tool calls {} exceeded limit {limit}",
            run.tool_calls
        ));
    }
    Ok(())
}

pub(crate) fn expect_tool_failure(run: &ScenarioRun<'_>) -> Result<(), String> {
    if run.tool_failures == 0 {
        return Err("expected at least one failed tool call".to_string());
    }
    Ok(())
}

pub(crate) fn expect_denied(run: &ScenarioRun<'_>) -> Result<(), String> {
    if run.denied_calls == 0 {
        return Err("expected at least one denied tool call".to_string());
    }
    Ok(())
}

pub(crate) fn expect_tool_output_contains(
    run: &ScenarioRun<'_>,
    needle: &str,
) -> Result<(), String> {
    let found = run
        .snapshot
        .timeline
        .iter()
        .any(|entry| entry.kind == "tool" && entry.output.contains(needle));
    if !found {
        return Err(format!("no tool output contained '{needle}'"));
    }
    Ok(())
}
