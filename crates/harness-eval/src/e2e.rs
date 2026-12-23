//! Independent end-to-end suites: offline scripted runs and live-model runs.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use harness_agent::{run_turn, HarnessSnapshot};
use harness_ai::{ChatMessage, ModelProvider, OpenAiProvider, ProviderConfig};
use serde::{Deserialize, Serialize};

use crate::executor::{ApprovalPolicy, HeadlessExecutor};
use crate::provider::ScenarioProvider;

pub const E2E_BASELINE_FORMAT: &str = "opuscad-e2e-baseline";
pub const E2E_REPORT_FORMAT: &str = "opuscad-e2e-report";
pub const E2E_VERSION: u32 = 1;
pub const E2E_SUITE_SCRIPTED: &str = "scripted";
pub const E2E_SUITE_LIVE: &str = "live-llm";

pub const E2E_FAILURE_CATEGORIES: [&str; 8] = [
    "harness_error",
    "model_failure",
    "missing_tool_use",
    "geometry_failed",
    "intent_failed",
    "measurement_mismatch",
    "artifact_missing",
    "evidence_mismatch",
];

const E2E_MAX_ITERATIONS: u32 = 20;
const DEFAULT_MEASUREMENT_TOLERANCE: f64 = 2.0;
const DEFAULT_FLUCTUATION_TOLERANCE: f64 = 0.34;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct E2eModelInfo {
    pub provider: String,
    pub model: String,
    pub version: String,
    pub temperature: f32,
    pub repeats: u32,
}

impl E2eModelInfo {
    fn scripted(repeats: u32) -> Self {
        Self {
            provider: "scripted".to_string(),
            model: "deterministic-script".to_string(),
            version: "1".to_string(),
            temperature: 0.0,
            repeats,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct E2eMetrics {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub skipped: usize,
    pub pass_rate: f64,
    pub tool_calls: usize,
    pub tool_failures: usize,
    pub evidence_stored: usize,
    pub evidence_recomputed: usize,
    pub variance: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct E2eScenarioBaseline {
    pub id: String,
    pub prompt: String,
    pub assertions: Vec<String>,
    pub expected_measurements: BTreeMap<String, f64>,
    pub pass: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct E2eBaseline {
    pub format: String,
    pub version: u32,
    pub suite: String,
    pub scenarios: Vec<E2eScenarioBaseline>,
    pub metrics: E2eMetrics,
    pub model: E2eModelInfo,
    pub flakiness_tolerance: f64,
    pub measurement_tolerance: f64,
    pub failure_categories: Vec<String>,
}

impl E2eBaseline {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path)
            .map_err(|err| format!("failed to read e2e baseline '{}': {err}", path.display()))?;
        let baseline: Self = serde_json::from_str(&text)
            .map_err(|err| format!("invalid e2e baseline '{}': {err}", path.display()))?;
        baseline.validate()?;
        Ok(baseline)
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|err| format!("failed to create {}: {err}", parent.display()))?;
            }
        }
        let text = serde_json::to_string_pretty(self)
            .map_err(|err| format!("failed to encode e2e baseline: {err}"))?;
        fs::write(path, text)
            .map_err(|err| format!("failed to write e2e baseline '{}': {err}", path.display()))
    }

    fn validate(&self) -> Result<(), String> {
        if self.format != E2E_BASELINE_FORMAT {
            return Err(format!("unsupported e2e baseline format: {}", self.format));
        }
        if self.version != E2E_VERSION {
            return Err(format!(
                "unsupported e2e baseline version {}; expected {E2E_VERSION}",
                self.version
            ));
        }
        if self.scenarios.is_empty() {
            return Err("e2e baseline has no scenarios".to_string());
        }
        Ok(())
    }

    pub fn from_report(report: &E2eRunReport, tolerance: f64) -> Self {
        let scenarios = report
            .scenarios
            .iter()
            .map(|scenario| E2eScenarioBaseline {
                id: scenario.id.clone(),
                prompt: scenario.prompt.clone(),
                assertions: scenario.assertions.clone(),
                expected_measurements: scenario.measurements.clone(),
                pass: scenario.pass,
            })
            .collect();
        Self {
            format: E2E_BASELINE_FORMAT.to_string(),
            version: E2E_VERSION,
            suite: report.suite.clone(),
            scenarios,
            metrics: report.metrics.clone(),
            model: report.model.clone(),
            flakiness_tolerance: tolerance,
            measurement_tolerance: report.measurement_tolerance,
            failure_categories: report.failure_categories.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct E2eScenarioReport {
    pub id: String,
    pub prompt: String,
    pub assertions: Vec<String>,
    pub measurements: BTreeMap<String, f64>,
    pub pass: bool,
    pub status: String,
    #[serde(default)]
    pub failure_category: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    pub tool_calls: usize,
    pub tool_failures: usize,
    pub recovery_mode: String,
    pub non_scripted: bool,
    #[serde(default)]
    pub evidence_revision: Option<u64>,
    #[serde(default)]
    pub evidence_source: Option<String>,
    pub intent_configured: bool,
    pub intent_passed: bool,
    #[serde(default)]
    pub pass_rate: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct E2eRunReport {
    pub format: String,
    pub version: u32,
    pub suite: String,
    pub non_scripted: bool,
    pub skipped: bool,
    #[serde(default)]
    pub skip_reason: Option<String>,
    pub model: E2eModelInfo,
    pub repeats: u32,
    pub flakiness_tolerance: f64,
    pub measurement_tolerance: f64,
    pub failure_categories: Vec<String>,
    pub metrics: E2eMetrics,
    pub scenarios: Vec<E2eScenarioReport>,
}

impl E2eRunReport {
    pub fn write(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|err| format!("failed to create {}: {err}", parent.display()))?;
            }
        }
        let text = serde_json::to_string_pretty(self)
            .map_err(|err| format!("failed to encode e2e report: {err}"))?;
        fs::write(path, text)
            .map_err(|err| format!("failed to write e2e report '{}': {err}", path.display()))
    }
}

#[derive(Clone, Debug, Default)]
pub struct E2eComparison {
    pub matches: bool,
    pub differences: Vec<String>,
}

impl E2eComparison {
    fn mismatch(&mut self, message: String) {
        self.matches = false;
        self.differences.push(message);
    }
}

pub fn compare_e2e_report(report: &E2eRunReport, baseline: &E2eBaseline) -> E2eComparison {
    let mut comparison = E2eComparison {
        matches: true,
        differences: Vec::new(),
    };
    if report.skipped {
        comparison.mismatch("report is skipped and cannot be compared".to_string());
        return comparison;
    }
    if baseline.format != E2E_BASELINE_FORMAT || baseline.version != E2E_VERSION {
        comparison.mismatch(format!(
            "unsupported baseline header {} v{}",
            baseline.format, baseline.version
        ));
    }
    if report.suite != baseline.suite {
        comparison.mismatch(format!(
            "suite mismatch: report '{}' vs baseline '{}'",
            report.suite, baseline.suite
        ));
    }
    let expected_non_scripted = baseline.suite == E2E_SUITE_LIVE;
    if report.non_scripted != expected_non_scripted {
        comparison.mismatch(format!(
            "non_scripted marker is {} but suite '{}' requires {}",
            report.non_scripted, baseline.suite, expected_non_scripted
        ));
    }
    if baseline.suite == E2E_SUITE_SCRIPTED && report.model != baseline.model_reference_for_compare() {
        comparison.mismatch(format!(
            "scripted model info mismatch: report {:?} vs baseline {:?}",
            report.model,
            baseline.model_reference_for_compare()
        ));
    }
    let tolerance = baseline.measurement_tolerance.max(0.0);
    if report.scenarios.len() != baseline.scenarios.len() {
        comparison.mismatch(format!(
            "scenario count mismatch: report {} vs baseline {}",
            report.scenarios.len(),
            baseline.scenarios.len()
        ));
    }
    for expected in &baseline.scenarios {
        let Some(actual) = report.scenarios.iter().find(|item| item.id == expected.id) else {
            comparison.mismatch(format!("missing scenario '{}'", expected.id));
            continue;
        };
        if actual.prompt != expected.prompt {
            comparison.mismatch(format!("scenario '{}' prompt changed", expected.id));
        }
        if actual.assertions != expected.assertions {
            comparison.mismatch(format!(
                "scenario '{}' assertions changed: {:?} vs {:?}",
                expected.id, actual.assertions, expected.assertions
            ));
        }
        if expected.pass && !actual.pass {
            comparison.mismatch(format!(
                "scenario '{}' failed: {}",
                expected.id,
                actual.error.as_deref().unwrap_or("no error detail")
            ));
        }
        for (key, expected_value) in &expected.expected_measurements {
            match actual.measurements.get(key) {
                Some(actual_value) => {
                    if (actual_value - expected_value).abs() > tolerance {
                        comparison.mismatch(format!(
                            "scenario '{}' measurement '{key}' drifted: expected {expected_value}, got {actual_value} (tolerance {tolerance})",
                            expected.id
                        ));
                    }
                }
                None => comparison.mismatch(format!(
                    "scenario '{}' is missing measurement '{key}'",
                    expected.id
                )),
            }
        }
    }
    let rate_tolerance = if baseline.suite == E2E_SUITE_LIVE {
        baseline.flakiness_tolerance.max(0.0)
    } else {
        0.0
    };
    if report.metrics.pass_rate + rate_tolerance + 1e-9 < baseline.metrics.pass_rate {
        comparison.mismatch(format!(
            "pass rate {} below baseline {} (tolerance {})",
            report.metrics.pass_rate, baseline.metrics.pass_rate, rate_tolerance
        ));
    }
    if baseline.suite == E2E_SUITE_SCRIPTED && report.metrics.failed > 0 {
        comparison.mismatch(format!(
            "{} scripted scenario run(s) failed",
            report.metrics.failed
        ));
    }
    comparison
}

impl E2eBaseline {
    fn model_reference_for_compare(&self) -> E2eModelInfo {
        E2eModelInfo {
            provider: self.model.provider.clone(),
            model: self.model.model.clone(),
            version: self.model.version.clone(),
            temperature: self.model.temperature,
            repeats: self.model.repeats,
        }
    }
}

mod scenarios;
use scenarios::{
    failure, round3, scenario_defs, E2eFailure, E2eRun, E2eScenarioDef,
};

fn e2e_config() -> ProviderConfig {
    ProviderConfig {
        max_iterations: E2E_MAX_ITERATIONS,
        confirm_risky_tools: true,
        ..ProviderConfig::default()
    }
}

fn count_tools(snapshot: &HarnessSnapshot) -> (usize, usize) {
    let mut calls = 0;
    let mut failures = 0;
    for entry in &snapshot.timeline {
        if entry.kind == "tool" {
            calls += 1;
            if entry.status == "error" || entry.status == "denied" {
                failures += 1;
            }
        }
    }
    (calls, failures)
}

struct ScenarioRunResult {
    report: E2eScenarioReport,
    evidence_stored: usize,
    evidence_recomputed: usize,
}

fn evidence_source_counts(snapshot: &HarnessSnapshot) -> (usize, usize) {
    let mut stored = 0;
    let mut recomputed = 0;
    for entry in &snapshot.timeline {
        if let Some(bundle) = &entry.evidence {
            if bundle.source == harness_cad::EVIDENCE_SOURCE_STORED {
                stored += 1;
            } else {
                recomputed += 1;
            }
        }
    }
    (stored, recomputed)
}

fn execute_def(
    def: &E2eScenarioDef,
    provider: &dyn ModelProvider,
    config: &ProviderConfig,
    non_scripted: bool,
) -> ScenarioRunResult {
    let mut executor = match HeadlessExecutor::new() {
        Ok(executor) => executor,
        Err(err) => {
            return ScenarioRunResult {
                report: failed_report(def, non_scripted, failure("harness_error", err)),
                evidence_stored: 0,
                evidence_recomputed: 0,
            }
        }
    };
    executor.set_approval_policy(ApprovalPolicy::ApproveAll);
    if let Err(err) = (def.intent)().map(|spec| executor.set_intent_spec(spec)) {
        return ScenarioRunResult {
            report: failed_report(def, non_scripted, failure("harness_error", err)),
            evidence_stored: 0,
            evidence_recomputed: 0,
        };
    }
    let mut snapshot = HarnessSnapshot::new();
    let mut history: Vec<ChatMessage> = Vec::new();
    let mut turn_error: Option<String> = None;
    if let Err(err) = run_turn(
        &mut snapshot,
        &mut history,
        config,
        provider,
        def.prompt,
        &mut executor,
        &mut |_| {},
    ) {
        turn_error = Some(err);
    }
    let (tool_calls, tool_failures) = count_tools(&snapshot);
    let (evidence_stored, evidence_recomputed) = evidence_source_counts(&snapshot);
    let run = E2eRun {
        executor: &executor,
        snapshot: &snapshot,
        turn_error: turn_error.as_deref(),
    };
    let evidence = executor.active_evidence();
    let intent = evidence.as_ref().and_then(|bundle| bundle.intent.clone());
    let result = match (def.verify)(&run) {
        Ok(measurements) => E2eScenarioReport {
            id: def.id.to_string(),
            prompt: def.prompt.to_string(),
            assertions: def.assertions.iter().map(|item| item.to_string()).collect(),
            measurements,
            pass: true,
            status: "passed".to_string(),
            failure_category: None,
            error: None,
            tool_calls,
            tool_failures,
            recovery_mode: "N/A".to_string(),
            non_scripted,
            evidence_revision: evidence.as_ref().map(|bundle| bundle.revision_id),
            evidence_source: evidence.as_ref().map(|bundle| bundle.source.clone()),
            intent_configured: intent
                .as_ref()
                .map(|report| report.configured)
                .unwrap_or(false),
            intent_passed: intent.as_ref().map(|report| report.passed).unwrap_or(false),
            pass_rate: 1.0,
        },
        Err(err) => {
            let mut report = failed_report(def, non_scripted, err);
            report.tool_calls = tool_calls;
            report.tool_failures = tool_failures;
            report.evidence_revision = evidence.as_ref().map(|bundle| bundle.revision_id);
            report.evidence_source = evidence.as_ref().map(|bundle| bundle.source.clone());
            report.intent_configured = intent
                .as_ref()
                .map(|report| report.configured)
                .unwrap_or(false);
            report.intent_passed = intent.as_ref().map(|report| report.passed).unwrap_or(false);
            report
        }
    };
    ScenarioRunResult {
        report: result,
        evidence_stored,
        evidence_recomputed,
    }
}

fn failed_report(def: &E2eScenarioDef, non_scripted: bool, err: E2eFailure) -> E2eScenarioReport {
    E2eScenarioReport {
        id: def.id.to_string(),
        prompt: def.prompt.to_string(),
        assertions: def.assertions.iter().map(|item| item.to_string()).collect(),
        measurements: BTreeMap::new(),
        pass: false,
        status: "failed".to_string(),
        failure_category: Some(err.category.to_string()),
        error: Some(err.message),
        tool_calls: 0,
        tool_failures: 0,
        recovery_mode: "N/A".to_string(),
        non_scripted,
        evidence_revision: None,
        evidence_source: None,
        intent_configured: false,
        intent_passed: false,
        pass_rate: 0.0,
    }
}

fn aggregate_repeat_runs(
    defs: &[E2eScenarioDef],
    repeats: u32,
    suite: &str,
    model: E2eModelInfo,
    fluctuation_tolerance: f64,
    measurement_tolerance: f64,
    mut run_once: impl FnMut(&E2eScenarioDef, u32) -> ScenarioRunResult,
) -> E2eRunReport {
    let repeats = repeats.max(1);
    let mut per_scenario: Vec<Vec<ScenarioRunResult>> = defs
        .iter()
        .map(|def| (0..repeats).map(|repeat| run_once(def, repeat)).collect())
        .collect();
    let mut repeat_pass_rates = Vec::with_capacity(repeats as usize);
    let mut total_runs = 0usize;
    let mut passed_runs = 0usize;
    let mut tool_calls = 0usize;
    let mut tool_failures = 0usize;
    let mut evidence_stored = 0usize;
    let mut evidence_recomputed = 0usize;
    let mut scenarios = Vec::with_capacity(defs.len());
    for runs in per_scenario.iter_mut() {
        let passes = runs.iter().filter(|run| run.report.pass).count();
        let rate = passes as f64 / repeats as f64;
        let pass_threshold = 1.0 - fluctuation_tolerance.max(0.0);
        let aggregated_pass = rate + 1e-9 >= pass_threshold;
        let first_pass = runs.iter().find(|run| run.report.pass);
        let template = first_pass.or_else(|| runs.first());
        let mut report = template
            .map(|run| run.report.clone())
            .unwrap_or_else(|| failed_report(&defs[0], suite == E2E_SUITE_LIVE, failure("harness_error", "no e2e run produced")));
        report.pass_rate = round3(rate);
        report.pass = aggregated_pass;
        report.status = if aggregated_pass { "passed" } else { "failed" }.to_string();
        if aggregated_pass {
            report.failure_category = None;
            report.error = None;
            let successful = first_pass.map(|run| &run.report.measurements);
            if let Some(measurements) = successful {
                if !measurements.is_empty() {
                    report.measurements = measurements.clone();
                }
            }
        } else if report.failure_category.is_none() {
            report.failure_category = template
                .and_then(|run| run.report.failure_category.clone());
        }
        if !aggregated_pass && template.is_some() && report.error.is_none() {
            report.error = template.and_then(|run| run.report.error.clone());
        }
        let scenario_passes = runs.iter().filter(|run| run.report.pass).count();
        total_runs += runs.len();
        passed_runs += scenario_passes;
        for run in runs.iter() {
            tool_calls += run.report.tool_calls;
            tool_failures += run.report.tool_failures;
            evidence_stored += run.evidence_stored;
            evidence_recomputed += run.evidence_recomputed;
        }
        scenarios.push(report);
    }
    for repeat in 0..repeats as usize {
        let mut passed = 0usize;
        for runs in &per_scenario {
            if runs.get(repeat).map(|run| run.report.pass).unwrap_or(false) {
                passed += 1;
            }
        }
        repeat_pass_rates.push(passed as f64 / defs.len().max(1) as f64);
    }
    let mean = repeat_pass_rates.iter().sum::<f64>() / repeat_pass_rates.len().max(1) as f64;
    let variance = repeat_pass_rates
        .iter()
        .map(|rate| (rate - mean).powi(2))
        .sum::<f64>()
        / repeat_pass_rates.len().max(1) as f64;
    let failed_runs = total_runs.saturating_sub(passed_runs);
    let metrics = E2eMetrics {
        total: total_runs,
        passed: passed_runs,
        failed: failed_runs,
        skipped: 0,
        pass_rate: if total_runs == 0 {
            0.0
        } else {
            round3(passed_runs as f64 / total_runs as f64)
        },
        tool_calls,
        tool_failures,
        evidence_stored,
        evidence_recomputed,
        variance: round3(variance),
    };
    E2eRunReport {
        format: E2E_REPORT_FORMAT.to_string(),
        version: E2E_VERSION,
        suite: suite.to_string(),
        non_scripted: suite == E2E_SUITE_LIVE,
        skipped: false,
        skip_reason: None,
        model,
        repeats,
        flakiness_tolerance: fluctuation_tolerance,
        measurement_tolerance,
        failure_categories: E2E_FAILURE_CATEGORIES
            .iter()
            .map(|item| item.to_string())
            .collect(),
        metrics,
        scenarios,
    }
}

pub fn run_scripted_e2e(repeats: u32) -> E2eRunReport {
    let defs = scenario_defs();
    let config = e2e_config();
    aggregate_repeat_runs(
        &defs,
        repeats,
        E2E_SUITE_SCRIPTED,
        E2eModelInfo::scripted(repeats.max(1)),
        0.0,
        DEFAULT_MEASUREMENT_TOLERANCE,
        |def, _repeat| {
            let provider = ScenarioProvider::Scripted((def.script)()).create();
            execute_def(def, provider.as_ref(), &config, false)
        },
    )
}

pub fn run_live_e2e(repeats: Option<u32>, baseline: Option<&E2eBaseline>) -> Result<E2eRunReport, String> {
    let config = ProviderConfig::from_env().normalize_legacy_settings();
    let configured_repeats = repeats
        .or_else(|| baseline.map(|item| item.model.repeats))
        .unwrap_or(1)
        .max(1);
    let tolerance = baseline
        .map(|item| item.flakiness_tolerance)
        .unwrap_or(DEFAULT_FLUCTUATION_TOLERANCE);
    let measurement_tolerance = baseline
        .map(|item| item.measurement_tolerance)
        .unwrap_or(DEFAULT_MEASUREMENT_TOLERANCE);
    let env_version = std::env::var("OPUSCAD_E2E_MODEL_VERSION")
        .ok()
        .filter(|value| !value.trim().is_empty());
    let model = E2eModelInfo {
        provider: "openai-compatible".to_string(),
        model: config.model.clone(),
        version: env_version.unwrap_or_else(|| {
            if config.model == harness_ai::DEEPSEEK_MODEL {
                harness_ai::DEEPSEEK_MODEL_VERSION.to_string()
            } else {
                config.model.clone()
            }
        }),
        temperature: config.temperature,
        repeats: configured_repeats,
    };
    let defs = scenario_defs();
    if !config.is_openai() || config.api_key.trim().is_empty() {
        let total = defs.len();
        return Ok(E2eRunReport {
            format: E2E_REPORT_FORMAT.to_string(),
            version: E2E_VERSION,
            suite: E2E_SUITE_LIVE.to_string(),
            non_scripted: true,
            skipped: true,
            skip_reason: Some(
                "no API key configured (set OPUSCAD_API_KEY or OPENAI_API_KEY and OPUSCAD_MODE=openai)".to_string(),
            ),
            model,
            repeats: configured_repeats,
            flakiness_tolerance: tolerance,
            measurement_tolerance,
            failure_categories: E2E_FAILURE_CATEGORIES
                .iter()
                .map(|item| item.to_string())
                .collect(),
            metrics: E2eMetrics {
                total: 0,
                passed: 0,
                failed: 0,
                skipped: total * configured_repeats as usize,
                pass_rate: 0.0,
                ..Default::default()
            },
            scenarios: Vec::new(),
        });
    }
    config.validate()?;
    let provider = OpenAiProvider::new(config.clone())?;
    let mut config = config;
    config.max_iterations = config.max_iterations.max(E2E_MAX_ITERATIONS);
    let report = aggregate_repeat_runs(
        &defs,
        configured_repeats,
        E2E_SUITE_LIVE,
        model,
        tolerance,
        measurement_tolerance,
        |def, _repeat| execute_def(def, &provider, &config, true),
    );
    Ok(report)
}
