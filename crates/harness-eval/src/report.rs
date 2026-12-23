//! Benchmark report schema, serialization, and baseline comparison.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub const REPORT_FORMAT: &str = "opuscad-eval-report";
pub const LEGACY_REPORT_FORMAT: &str = "3dexplorer-eval-report";
pub const REPORT_VERSION: u32 = 1;

/// Explicit provenance tag for a visual capture produced by a scenario.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VisualTag {
    pub render_mode: String,
    pub reason: String,
    pub width: u32,
    pub height: u32,
}

/// Outcome of one benchmark scenario.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScenarioResult {
    pub id: String,
    pub title: String,
    pub passed: bool,
    pub verification_passed: bool,
    pub recovery: bool,
    pub recovered: bool,
    pub tool_calls: usize,
    pub tool_failures: usize,
    pub feature_count: usize,
    pub final_shape: String,
    pub final_volume: f64,
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visual: Option<VisualTag>,
}

/// Aggregate benchmark report written to JSON and returned to the UI.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BenchmarkReport {
    pub format: String,
    pub version: u32,
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub verification_pass_rate: f64,
    pub recovery_total: usize,
    pub recovery_passed: usize,
    pub recovery_rate: f64,
    pub total_tool_calls: usize,
    pub avg_tool_calls: f64,
    pub total_tool_failures: usize,
    pub scenarios: Vec<ScenarioResult>,
}

impl BenchmarkReport {
    pub fn from_results(scenarios: Vec<ScenarioResult>) -> Self {
        let total = scenarios.len();
        let passed = scenarios.iter().filter(|item| item.passed).count();
        let failed = total - passed;
        let verified = scenarios
            .iter()
            .filter(|item| item.verification_passed)
            .count();
        let recovery_total = scenarios.iter().filter(|item| item.recovery).count();
        let recovery_passed = scenarios
            .iter()
            .filter(|item| item.recovery && item.recovered)
            .count();
        let total_tool_calls: usize = scenarios.iter().map(|item| item.tool_calls).sum();
        let total_tool_failures: usize = scenarios.iter().map(|item| item.tool_failures).sum();
        let verification_pass_rate = ratio(verified, total);
        let recovery_rate = ratio(recovery_passed, recovery_total);
        let avg_tool_calls = if total == 0 {
            0.0
        } else {
            round3(total_tool_calls as f64 / total as f64)
        };
        Self {
            format: REPORT_FORMAT.to_string(),
            version: REPORT_VERSION,
            total,
            passed,
            failed,
            verification_pass_rate,
            recovery_total,
            recovery_passed,
            recovery_rate,
            total_tool_calls,
            avg_tool_calls,
            total_tool_failures,
            scenarios,
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        let mut text = serde_json::to_string_pretty(self)
            .map_err(|err| format!("failed to encode benchmark report: {err}"))?;
        text.push('\n');
        Ok(text)
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|err| format!("failed to create report directory: {err}"))?;
            }
        }
        fs::write(path, self.to_json()?)
            .map_err(|err| format!("failed to write benchmark report: {err}"))
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path)
            .map_err(|err| format!("failed to read baseline report '{}': {err}", path.display()))?;
        let report: Self = serde_json::from_str(&text).map_err(|err| {
            format!("invalid baseline report '{}': {err}", path.display())
        })?;
        if report.format != REPORT_FORMAT && report.format != LEGACY_REPORT_FORMAT {
            return Err(format!("unsupported report format: {}", report.format));
        }
        if report.version != REPORT_VERSION {
            return Err(format!(
                "unsupported report version {}; expected {REPORT_VERSION}",
                report.version
            ));
        }
        Ok(report)
    }
}

pub const DRIFT_REPORT_FORMAT: &str = "opuscad-eval-drift-report";
pub const DRIFT_REPORT_VERSION: u32 = 1;

/// Aggregate metric drift between current and baseline reports.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MetricDrift {
    pub metric: String,
    pub current: f64,
    pub baseline: f64,
    pub delta: f64,
}

/// Per-scenario drift summary between current and baseline reports.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScenarioDrift {
    pub id: String,
    pub passed: bool,
    pub tool_calls_delta: i64,
    pub tool_failures_delta: i64,
    pub feature_count_delta: i64,
    pub volume_delta: f64,
    pub changed: bool,
}

/// Result of comparing the current report against a stored baseline.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BaselineComparison {
    pub format: String,
    pub version: u32,
    pub matches: bool,
    pub differences: Vec<String>,
    pub metrics: Vec<MetricDrift>,
    pub scenarios: Vec<ScenarioDrift>,
}

impl BaselineComparison {
    pub fn to_json(&self) -> Result<String, String> {
        let mut text = serde_json::to_string_pretty(self)
            .map_err(|err| format!("failed to encode drift report: {err}"))?;
        text.push('\n');
        Ok(text)
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|err| format!("failed to create drift report directory: {err}"))?;
            }
        }
        fs::write(path, self.to_json()?)
            .map_err(|err| format!("failed to write drift report: {err}"))
    }
}

pub fn compare_reports(current: &BenchmarkReport, baseline: &BenchmarkReport) -> BaselineComparison {
    let mut differences: Vec<String> = Vec::new();
    if current.format != baseline.format {
        differences.push(format!(
            "format: current {} != baseline {}",
            current.format, baseline.format
        ));
    }
    if current.version != baseline.version {
        differences.push(format!(
            "version: current {} != baseline {}",
            current.version, baseline.version
        ));
    }
    compare_usize(&mut differences, "total", current.total, baseline.total);
    compare_usize(&mut differences, "passed", current.passed, baseline.passed);
    compare_usize(&mut differences, "failed", current.failed, baseline.failed);
    compare_usize(
        &mut differences,
        "recovery_total",
        current.recovery_total,
        baseline.recovery_total,
    );
    compare_usize(
        &mut differences,
        "recovery_passed",
        current.recovery_passed,
        baseline.recovery_passed,
    );
    compare_usize(
        &mut differences,
        "total_tool_calls",
        current.total_tool_calls,
        baseline.total_tool_calls,
    );
    compare_usize(
        &mut differences,
        "total_tool_failures",
        current.total_tool_failures,
        baseline.total_tool_failures,
    );
    compare_rate(
        &mut differences,
        "verification_pass_rate",
        current.verification_pass_rate,
        baseline.verification_pass_rate,
    );
    compare_rate(
        &mut differences,
        "recovery_rate",
        current.recovery_rate,
        baseline.recovery_rate,
    );
    compare_rate(
        &mut differences,
        "avg_tool_calls",
        current.avg_tool_calls,
        baseline.avg_tool_calls,
    );
    compare_scenarios(&mut differences, current, baseline);
    let metrics = vec![
        metric_drift("total", current.total as f64, baseline.total as f64),
        metric_drift("passed", current.passed as f64, baseline.passed as f64),
        metric_drift("failed", current.failed as f64, baseline.failed as f64),
        metric_drift(
            "verification_pass_rate",
            current.verification_pass_rate,
            baseline.verification_pass_rate,
        ),
        metric_drift(
            "recovery_rate",
            current.recovery_rate,
            baseline.recovery_rate,
        ),
        metric_drift(
            "total_tool_calls",
            current.total_tool_calls as f64,
            baseline.total_tool_calls as f64,
        ),
        metric_drift("avg_tool_calls", current.avg_tool_calls, baseline.avg_tool_calls),
        metric_drift(
            "total_tool_failures",
            current.total_tool_failures as f64,
            baseline.total_tool_failures as f64,
        ),
    ];
    let scenarios = build_scenario_drifts(current, baseline);
    BaselineComparison {
        format: DRIFT_REPORT_FORMAT.to_string(),
        version: DRIFT_REPORT_VERSION,
        matches: differences.is_empty(),
        differences,
        metrics,
        scenarios,
    }
}

fn metric_drift(metric: &str, current: f64, baseline: f64) -> MetricDrift {
    MetricDrift {
        metric: metric.to_string(),
        current: round3(current),
        baseline: round3(baseline),
        delta: round3(current - baseline),
    }
}

fn build_scenario_drifts(current: &BenchmarkReport, baseline: &BenchmarkReport) -> Vec<ScenarioDrift> {
    let mut drifts: Vec<ScenarioDrift> = current
        .scenarios
        .iter()
        .map(|scenario| {
            let base = baseline
                .scenarios
                .iter()
                .find(|item| item.id == scenario.id);
            let (tool_calls_base, tool_failures_base, feature_count_base, volume_base) = base
                .map(|item| {
                    (
                        item.tool_calls as i64,
                        item.tool_failures as i64,
                        item.feature_count as i64,
                        item.final_volume,
                    )
                })
                .unwrap_or((0, 0, 0, 0.0));
            let volume_delta = round3(scenario.final_volume - volume_base);
            let changed = match base {
                Some(item) => {
                    scenario.passed != item.passed
                        || scenario.verification_passed != item.verification_passed
                        || scenario.recovered != item.recovered
                        || scenario.tool_calls != item.tool_calls
                        || scenario.tool_failures != item.tool_failures
                        || scenario.feature_count != item.feature_count
                        || scenario.final_shape != item.final_shape
                        || volume_delta.abs() > 1e-9
                }
                None => true,
            };
            ScenarioDrift {
                id: scenario.id.clone(),
                passed: scenario.passed,
                tool_calls_delta: scenario.tool_calls as i64 - tool_calls_base,
                tool_failures_delta: scenario.tool_failures as i64 - tool_failures_base,
                feature_count_delta: scenario.feature_count as i64 - feature_count_base,
                volume_delta,
                changed,
            }
        })
        .collect();
    for base in &baseline.scenarios {
        if !current.scenarios.iter().any(|item| item.id == base.id) {
            drifts.push(ScenarioDrift {
                id: base.id.clone(),
                passed: false,
                tool_calls_delta: -(base.tool_calls as i64),
                tool_failures_delta: -(base.tool_failures as i64),
                feature_count_delta: -(base.feature_count as i64),
                volume_delta: -base.final_volume,
                changed: true,
            });
        }
    }
    drifts
}

fn compare_scenarios(
    differences: &mut Vec<String>,
    current: &BenchmarkReport,
    baseline: &BenchmarkReport,
) {
    for scenario in &current.scenarios {
        let Some(base) = baseline
            .scenarios
            .iter()
            .find(|item| item.id == scenario.id)
        else {
            differences.push(format!("scenario {}: missing from baseline", scenario.id));
            continue;
        };
        let id = &scenario.id;
        if scenario.passed != base.passed {
            differences.push(format!(
                "scenario {id} passed: current {} != baseline {}",
                scenario.passed, base.passed
            ));
        }
        if scenario.verification_passed != base.verification_passed {
            differences.push(format!(
                "scenario {id} verification_passed: current {} != baseline {}",
                scenario.verification_passed, base.verification_passed
            ));
        }
        if scenario.recovered != base.recovered {
            differences.push(format!(
                "scenario {id} recovered: current {} != baseline {}",
                scenario.recovered, base.recovered
            ));
        }
        if scenario.tool_calls != base.tool_calls {
            differences.push(format!(
                "scenario {id} tool_calls: current {} != baseline {}",
                scenario.tool_calls, base.tool_calls
            ));
        }
        if scenario.tool_failures != base.tool_failures {
            differences.push(format!(
                "scenario {id} tool_failures: current {} != baseline {}",
                scenario.tool_failures, base.tool_failures
            ));
        }
        if scenario.feature_count != base.feature_count {
            differences.push(format!(
                "scenario {id} feature_count: current {} != baseline {}",
                scenario.feature_count, base.feature_count
            ));
        }
        if scenario.final_shape != base.final_shape {
            differences.push(format!(
                "scenario {id} final_shape: current '{}' != baseline '{}'",
                scenario.final_shape, base.final_shape
            ));
        }
        if (round3(scenario.final_volume) - round3(base.final_volume)).abs() > 1e-9 {
            differences.push(format!(
                "scenario {id} final_volume: current {:.3} != baseline {:.3}",
                scenario.final_volume, base.final_volume
            ));
        }
    }
    for base in &baseline.scenarios {
        if !current.scenarios.iter().any(|item| item.id == base.id) {
            differences.push(format!("scenario {}: missing from current report", base.id));
        }
    }
}

fn compare_usize(differences: &mut Vec<String>, label: &str, current: usize, baseline: usize) {
    if current != baseline {
        differences.push(format!(
            "{label}: current {current} != baseline {baseline}"
        ));
    }
}

fn compare_rate(differences: &mut Vec<String>, label: &str, current: f64, baseline: f64) {
    if (round3(current) - round3(baseline)).abs() > 1e-9 {
        differences.push(format!(
            "{label}: current {:.3} != baseline {:.3}",
            current, baseline
        ));
    }
}

fn ratio(part: usize, total: usize) -> f64 {
    if total == 0 {
        0.0
    } else {
        round3(part as f64 / total as f64)
    }
}

pub fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}
