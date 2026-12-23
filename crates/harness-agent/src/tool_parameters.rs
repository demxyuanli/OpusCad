//! Parameter expression tool dispatch and report formatting.

use harness_cad::CadDocument;
use serde_json::Value;

use crate::tool_args::{build_output, parse_feature_target, read_string};
use crate::tools::{ToolExecutor, ToolOutcome};

fn fail(message: impl Into<String>) -> Option<ToolOutcome> {
    Some(ToolOutcome {
        ok: false,
        output: message.into(),
        image_data_url: None,
    })
}

fn ok(output: String) -> Option<ToolOutcome> {
    Some(ToolOutcome {
        ok: true,
        output,
        image_data_url: None,
    })
}

fn change_outcome(
    result: Result<(harness_cad::CadBuild, String), String>,
) -> Option<ToolOutcome> {
    match result {
        Ok((build, detail)) => ok(format!("{detail}\n{}", build_output(&build))),
        Err(err) => fail(err),
    }
}

/// Readable report of document parameters and feature bindings.
pub fn parameters_report(document: &CadDocument) -> String {
    let infos = document.parameter_infos();
    let bindings = document.bindings();
    let mut lines = vec![
        format!("parameters_count: {}", infos.len()),
        format!("bindings_count: {}", bindings.len()),
    ];
    for info in &infos {
        lines.push(format!(
            "parameter {}: {:.3} = {}",
            info.name, info.value, info.expression
        ));
    }
    for binding in bindings {
        lines.push(format!(
            "binding {}.{}: {}",
            binding.feature, binding.parameter, binding.expression
        ));
    }
    lines.join("\n")
}

pub fn parameter_set_detail(
    name: &str,
    expression: &str,
    value: f64,
    document: &CadDocument,
) -> String {
    format!(
        "parameter: {name}\nexpression: {expression}\nvalue: {value:.3}\nparameters_count: {}\nbindings_count: {}",
        document.parameters().len(),
        document.bindings().len()
    )
}

pub fn parameter_delete_detail(name: &str, document: &CadDocument) -> String {
    format!(
        "deleted_parameter: {name}\nparameters_count: {}\nbindings_count: {}",
        document.parameters().len(),
        document.bindings().len()
    )
}

pub fn binding_change_detail(
    feature_index: usize,
    feature_id: &str,
    parameter: &str,
    expression: &str,
    value: f64,
    document: &CadDocument,
) -> String {
    format!(
        "feature: {feature_index}\nfeature_id: {feature_id}\nparameter: {parameter}\nexpression: {expression}\nbinding_value: {value:.3}\nparameters_count: {}\nbindings_count: {}",
        document.parameters().len(),
        document.bindings().len()
    )
}

pub fn unbind_detail(
    feature_index: usize,
    feature_id: &str,
    parameter: &str,
    value: f64,
    document: &CadDocument,
) -> String {
    format!(
        "feature: {feature_index}\nfeature_id: {feature_id}\nparameter: {parameter}\nvalue: {value:.3}\nparameters_count: {}\nbindings_count: {}",
        document.parameters().len(),
        document.bindings().len()
    )
}

/// Evaluate a binding expression against the document parameter values.
pub fn binding_value(expression: &str, document: &CadDocument) -> Result<f64, String> {
    harness_cad::expr::evaluate(expression, document.parameter_values())
}

pub(crate) fn execute_parameter_tool(
    canonical: &str,
    args: &Value,
    executor: &mut dyn ToolExecutor,
) -> Option<ToolOutcome> {
    match canonical {
        "parameter_set" => {
            let name = match read_string(args, "name") {
                Ok(Some(value)) => value,
                Ok(None) => return fail("missing required string argument: name"),
                Err(err) => return fail(err),
            };
            let expression = match read_string(args, "expression") {
                Ok(Some(value)) => value,
                Ok(None) => return fail("missing required string argument: expression"),
                Err(err) => return fail(err),
            };
            return change_outcome(executor.set_parameter(&name, &expression));
        }
        "parameter_list" => match executor.list_parameters() {
            Ok(output) => return ok(output),
            Err(err) => return fail(err),
        },
        "parameter_delete" => {
            let name = match read_string(args, "name") {
                Ok(Some(value)) => value,
                Ok(None) => return fail("missing required string argument: name"),
                Err(err) => return fail(err),
            };
            return change_outcome(executor.remove_parameter(&name));
        }
        "feature_bind" => {
            let target = match parse_feature_target(args) {
                Ok(target) => target,
                Err(err) => return fail(err),
            };
            let parameter = match read_string(args, "parameter") {
                Ok(Some(value)) => value,
                Ok(None) => return fail("missing required string argument: parameter"),
                Err(err) => return fail(err),
            };
            let expression = match read_string(args, "expression") {
                Ok(Some(value)) => value,
                Ok(None) => return fail("missing required string argument: expression"),
                Err(err) => return fail(err),
            };
            return change_outcome(executor.bind_feature_parameter(
                &target, &parameter, &expression,
            ));
        }
        "feature_unbind" => {
            let target = match parse_feature_target(args) {
                Ok(target) => target,
                Err(err) => return fail(err),
            };
            let parameter = match read_string(args, "parameter") {
                Ok(Some(value)) => value,
                Ok(None) => return fail("missing required string argument: parameter"),
                Err(err) => return fail(err),
            };
            return change_outcome(executor.unbind_feature_parameter(&target, &parameter));
        }
        _ => None,
    }
}
