//! Headless evaluation and regression benchmark harness for the CAD agent.

pub mod e2e;
pub mod executor;
pub mod fault;
pub mod import_matrix;
mod advanced_sketch_scenarios;
mod mcp_scenarios;
mod parameter_scenarios;
pub mod provider;
pub mod report;
mod selection;
pub mod scenarios;
mod scenarios_ext;
mod security;
mod session_archive;
mod sketch_entities;
mod sketch_scenarios;
pub(crate) mod verification;
pub mod visual;

pub use e2e::{
    compare_e2e_report, run_live_e2e, run_scripted_e2e, E2eBaseline, E2eComparison,
    E2eMetrics, E2eModelInfo, E2eRunReport, E2eScenarioBaseline, E2eScenarioReport,
    E2E_BASELINE_FORMAT, E2E_FAILURE_CATEGORIES, E2E_REPORT_FORMAT, E2E_SUITE_LIVE,
    E2E_SUITE_SCRIPTED, E2E_VERSION,
};
pub use executor::{ApprovalPolicy, CaptureRecord, FaultSpec, FaultTarget, HeadlessExecutor};
pub use fault::{
    run_fault_suite, FaultMetrics, FaultReport, FaultScenarioReport, FAULT_REPORT_FORMAT,
    FAULT_REPORT_VERSION,
};
pub use visual::{
    run_visual_suite, VisualItemReport, VisualMetrics, VisualReport, VISUAL_REPORT_FORMAT,
    VISUAL_REPORT_VERSION,
};
pub use import_matrix::{
    classify_failure, run_import_matrix, ImportMatrixReport, ImportSampleResult, ReferenceMachine,
    REQUIRED_IMPORT_SAMPLES,
};
pub use provider::{RecoveryPlan, RecoveryStep, ScenarioProvider};
pub use selection::{
    run_selection_suite, SelectionMetrics, SelectionReport, SelectionScenarioReport,
    SELECTION_REPORT_FORMAT, SELECTION_REPORT_VERSION,
};
pub use sketch_entities::{
    run_sketch_entities_suite, SketchEntityMetrics, SketchEntityReport,
    SketchEntityScenarioReport, SKETCH_ENTITIES_REPORT_FORMAT, SKETCH_ENTITIES_REPORT_VERSION,
};
pub use security::{
    run_security_suite, SecurityMetrics, SecurityReport, SecurityScenarioReport,
    SECURITY_REPORT_FORMAT, SECURITY_REPORT_VERSION,
};
pub use report::{
    compare_reports, BaselineComparison, BenchmarkReport, MetricDrift, ScenarioDrift,
    ScenarioResult, VisualTag, DRIFT_REPORT_FORMAT, DRIFT_REPORT_VERSION, REPORT_FORMAT,
    REPORT_VERSION,
};
pub use scenarios::{all_scenarios, run_benchmark, run_scenario, Scenario};
