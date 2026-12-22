//! Extended benchmark scenarios covering parametric features, queries, viewport, and plugins.

mod features;
mod plans;
mod tools;

use crate::scenarios::Scenario;

pub(crate) fn extended_scenarios() -> Vec<Scenario> {
    let mut scenarios = features::feature_scenarios();
    scenarios.extend(tools::tool_scenarios());
    scenarios
}
