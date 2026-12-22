//! Headless evaluation and regression benchmark harness for the CAD agent.

pub mod executor;
mod mcp_scenarios;
pub mod provider;
pub mod report;
pub mod scenarios;
mod scenarios_ext;
mod session_archive;
pub(crate) mod verification;

pub use executor::{ApprovalPolicy, FaultSpec, FaultTarget, HeadlessExecutor};
pub use provider::{RecoveryPlan, RecoveryStep, ScenarioProvider};
pub use report::{
    compare_reports, BaselineComparison, BenchmarkReport, MetricDrift, ScenarioDrift,
    ScenarioResult, DRIFT_REPORT_FORMAT, DRIFT_REPORT_VERSION, REPORT_FORMAT, REPORT_VERSION,
};
pub use scenarios::{all_scenarios, run_benchmark, run_scenario, Scenario};
