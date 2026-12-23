#![recursion_limit = "256"]
//! CAD agent loop: streaming provider turns, plans, tool calls, and sessions.

pub mod context;
pub mod envelope;
pub mod intent;
pub mod intent_edit;
pub mod local_provider;
pub mod logging;
pub mod audit;
pub mod mode;
pub mod path_policy;
pub mod persistence;
pub mod plan_preview;
pub mod policy;
pub mod runner;
pub mod session;
pub mod session_db;
pub mod session_store;
pub mod task_state;
pub mod text_tool_calls;
pub mod tool_args;
pub mod tool_defs;
pub mod tool_defs_extra;
pub mod tool_geometry;
pub mod tool_parameters;
pub mod tool_query;
pub mod tool_schema;
pub mod tools;
pub mod transcript;
pub mod untrusted;

#[cfg(test)]
mod cancellation_tests;
#[cfg(test)]
mod mode_boundary_tests;

pub use local_provider::LocalProvider;
pub use mode::{mode_denies_tool, requires_plan_confirmation, AgentMode};
pub use policy::{
    tool_requires_high_risk_confirmation, tool_risk, tool_risk_reason,
    tool_risk_reason_with_plugins, tool_risk_with_plugins, ApprovalDecision, ApprovalRequest,
    ToolRisk,
};
pub use runner::{
    confirm_plan, confirm_plan_with_cancel, reject_plan, rewind_to_checkpoint, run_turn,
    run_turn_with_budget, run_turn_with_cancel, TurnBudget,
};
pub use session::{
    CheckpointInfo, HarnessSnapshot, PendingPlan, PlanStep, RuntimeInfo, TimelineEntry,
    ToolDescriptor,
};
pub use task_state::TaskState;
pub use tools::{display_tool_name, normalize_tool_name, ToolExecutor, ToolOutcome};
