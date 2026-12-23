//! Named document parameters, expression evaluation, and feature bindings.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::expr;
use crate::feature::{Feature, FeatureEdit, RevolveAxis};
use crate::sketch::{binding_constraints, is_constraint_binding};

pub const MAX_PARAMETERS: usize = 64;
pub const MAX_BINDINGS: usize = 128;
pub const MAX_PARAMETER_NAME_LEN: usize = 32;
pub const CONSTRAINT_BINDABLE_PREFIX: &str = "constraint_";

/// Scalar numeric feature parameters that can be bound to an expression.
pub const SCALAR_PARAMETERS: [&str; 12] = [
    "width",
    "depth",
    "height",
    "radius",
    "top_radius",
    "major_radius",
    "minor_radius",
    "hole_radius",
    "distance",
    "thickness",
    "ltx",
    "angle_deg",
];

/// Vector component parameters that can be bound to an expression.
pub const VECTOR_PARAMETERS: [&str; 6] = [
    "translate_x",
    "translate_y",
    "translate_z",
    "rotate_x",
    "rotate_y",
    "rotate_z",
];

/// Integer parameters that can be bound to an expression evaluating to a whole number.
pub const INTEGER_PARAMETERS: [&str; 2] = ["count", "steps"];

/// Enum parameter bound through a numeric selector (1 = x, 2 = y, 3 = z).
pub const AXIS_PARAMETERS: [&str; 1] = ["axis"];

/// Every feature parameter that can be bound to an expression, excluding
/// dynamic sketch constraint bindings named `constraint_<index>_value`.
pub const BINDABLE_PARAMETERS: [&str; 21] = [
    "width",
    "depth",
    "height",
    "radius",
    "top_radius",
    "major_radius",
    "minor_radius",
    "hole_radius",
    "distance",
    "thickness",
    "ltx",
    "angle_deg",
    "translate_x",
    "translate_y",
    "translate_z",
    "rotate_x",
    "rotate_y",
    "rotate_z",
    "count",
    "steps",
    "axis",
];

/// Whether a parameter name is a static feature parameter or a dynamic
/// sketch constraint binding (`constraint_<1-based index>_value`).
pub fn is_bindable_parameter(parameter: &str) -> bool {
    BINDABLE_PARAMETERS.contains(&parameter) || is_constraint_binding(parameter)
}

/// One named document parameter stored as an expression.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParameterDef {
    pub name: String,
    pub expression: String,
}

/// Binds one scalar feature parameter to an expression over document parameters.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParameterBinding {
    pub feature: String,
    pub parameter: String,
    pub expression: String,
}

/// Evaluated parameter value returned to tools and the UI.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParameterInfo {
    pub name: String,
    pub expression: String,
    pub value: f64,
}

pub fn validate_parameter_name(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty() {
        return Err("parameter name must not be empty".to_string());
    }
    if name.chars().count() > MAX_PARAMETER_NAME_LEN {
        return Err(format!(
            "parameter name must be at most {MAX_PARAMETER_NAME_LEN} characters"
        ));
    }
    let mut chars = name.chars();
    let first = chars.next().unwrap_or('_');
    if !(first.is_ascii_alphabetic() || first == '_') {
        return Err(format!(
            "parameter name '{name}' must start with a letter or underscore"
        ));
    }
    if !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_') {
        return Err(format!(
            "parameter name '{name}' may contain only letters, digits, and underscores"
        ));
    }
    if expr::is_reserved_identifier(name) {
        return Err(format!("parameter name '{name}' is reserved"));
    }
    Ok(name.to_string())
}

pub fn validate_parameter_expression(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("parameter expression must not be empty".to_string());
    }
    expr::validate(trimmed)?;
    Ok(trimmed.to_string())
}

fn visit_parameter(
    name: &str,
    defs: &BTreeMap<String, String>,
    dependencies: &BTreeMap<String, BTreeSet<String>>,
    states: &mut BTreeMap<String, u8>,
    stack: &mut Vec<String>,
    order: &mut Vec<String>,
) -> Result<(), String> {
    match states.get(name).copied().unwrap_or(0) {
        2 => return Ok(()),
        1 => {
            let start = stack.iter().position(|item| item == name).unwrap_or(0);
            let mut chain: Vec<String> = stack[start..].to_vec();
            chain.push(name.to_string());
            return Err(format!(
                "parameter cycle detected: {}",
                chain.join(" -> ")
            ));
        }
        _ => {}
    }
    states.insert(name.to_string(), 1);
    stack.push(name.to_string());
    if let Some(deps) = dependencies.get(name) {
        for dep in deps {
            if !defs.contains_key(dep) {
                return Err(format!(
                    "parameter '{name}' references unknown parameter '{dep}'"
                ));
            }
            visit_parameter(dep, defs, dependencies, states, stack, order)?;
        }
    }
    let _ = stack.pop();
    states.insert(name.to_string(), 2);
    order.push(name.to_string());
    Ok(())
}

/// Evaluate all document parameters in dependency order with cycle detection.
pub fn evaluate_parameters(
    parameters: &[ParameterDef],
) -> Result<BTreeMap<String, f64>, String> {
    if parameters.len() > MAX_PARAMETERS {
        return Err(format!(
            "parameter limit exceeded: at most {MAX_PARAMETERS} parameters are supported"
        ));
    }
    let mut defs: BTreeMap<String, String> = BTreeMap::new();
    for def in parameters {
        let name = validate_parameter_name(&def.name)?;
        let expression = validate_parameter_expression(&def.expression)?;
        if defs.insert(name.clone(), expression).is_some() {
            return Err(format!("parameter '{name}' is defined more than once"));
        }
    }
    let mut dependencies: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (name, expression) in &defs {
        let idents = expr::identifiers(expression)
            .map_err(|err| format!("parameter '{name}': {err}"))?;
        for ident in &idents {
            if !defs.contains_key(ident) {
                return Err(format!(
                    "parameter '{name}' references unknown parameter '{ident}'"
                ));
            }
        }
        dependencies.insert(name.clone(), idents);
    }
    let mut states: BTreeMap<String, u8> = BTreeMap::new();
    let mut stack: Vec<String> = Vec::new();
    let mut order: Vec<String> = Vec::new();
    for def in parameters {
        let name = def.name.trim();
        visit_parameter(
            name,
            &defs,
            &dependencies,
            &mut states,
            &mut stack,
            &mut order,
        )?;
    }
    let mut values: BTreeMap<String, f64> = BTreeMap::new();
    for name in order {
        let expression = defs
            .get(&name)
            .ok_or_else(|| format!("parameter '{name}' is not defined"))?;
        let value = expr::evaluate(expression, &values)
            .map_err(|err| format!("parameter '{name}': {err}"))?;
        values.insert(name, value);
    }
    Ok(values)
}

fn assign_scalar(edit: &mut FeatureEdit, parameter: &str, value: f64) -> bool {
    let slot = match parameter {
        "width" => &mut edit.width,
        "depth" => &mut edit.depth,
        "height" => &mut edit.height,
        "radius" => &mut edit.radius,
        "top_radius" => &mut edit.top_radius,
        "major_radius" => &mut edit.major_radius,
        "minor_radius" => &mut edit.minor_radius,
        "hole_radius" => &mut edit.hole_radius,
        "distance" => &mut edit.distance,
        "thickness" => &mut edit.thickness,
        "ltx" => &mut edit.ltx,
        "angle_deg" => &mut edit.angle_deg,
        _ => return false,
    };
    *slot = Some(value);
    true
}

fn vector_component(parameter: &str) -> Option<(&'static str, usize)> {
    match parameter {
        "translate_x" => Some(("translate", 0)),
        "translate_y" => Some(("translate", 1)),
        "translate_z" => Some(("translate", 2)),
        "rotate_x" => Some(("rotate", 0)),
        "rotate_y" => Some(("rotate", 1)),
        "rotate_z" => Some(("rotate", 2)),
        _ => None,
    }
}

fn feature_translate(feature: &Feature) -> Option<[f64; 3]> {
    match feature {
        Feature::Boolean { operand, .. } => Some(operand.translate),
        Feature::Transform { translate, .. }
        | Feature::Pattern { translate, .. }
        | Feature::Sweep { translate, .. } => Some(*translate),
        _ => None,
    }
}

fn feature_rotate_deg(feature: &Feature) -> Option<[f64; 3]> {
    match feature {
        Feature::Boolean { operand, .. } => Some(operand.rotate_deg),
        Feature::Transform { rotate_deg, .. }
        | Feature::Pattern { rotate_deg, .. }
        | Feature::Sweep { rotate_deg, .. } => Some(*rotate_deg),
        _ => None,
    }
}

fn integer_binding_value(parameter: &str, value: f64) -> Result<u32, String> {
    if !value.is_finite() || (value - value.round()).abs() > 1e-9 {
        return Err(format!(
            "binding parameter '{parameter}' must evaluate to an integer, got {value}"
        ));
    }
    let rounded = value.round();
    if rounded < 0.0 || rounded > u32::MAX as f64 {
        return Err(format!(
            "binding parameter '{parameter}' is out of range, got {rounded}"
        ));
    }
    Ok(rounded as u32)
}

fn axis_binding_value(value: f64) -> Result<RevolveAxis, String> {
    let code = if value.is_finite() && (value - value.round()).abs() <= 1e-9 {
        Some(value.round() as i64)
    } else {
        None
    };
    match code {
        Some(1) => Ok(RevolveAxis::X),
        Some(2) => Ok(RevolveAxis::Y),
        Some(3) => Ok(RevolveAxis::Z),
        _ => Err(format!(
            "revolve axis binding must evaluate to 1 (x), 2 (y), or 3 (z), got {value}"
        )),
    }
}

/// Build the feature edit patch for one bound parameter value against a feature.
/// Vector components keep the remaining components from the feature literal.
pub(crate) fn binding_edit(
    feature: &Feature,
    parameter: &str,
    value: f64,
) -> Result<FeatureEdit, String> {
    let mut edit = FeatureEdit::default();
    if assign_scalar(&mut edit, parameter, value) {
        return Ok(edit);
    }
    if let Some((field, axis)) = vector_component(parameter) {
        let current = if field == "translate" {
            feature_translate(feature)
        } else {
            feature_rotate_deg(feature)
        };
        let Some(current) = current else {
            return Err(format!(
                "{} features do not accept parameter: {parameter}",
                feature.kind()
            ));
        };
        let mut next = current;
        next[axis] = value;
        if field == "translate" {
            edit.translate = Some(next);
        } else {
            edit.rotate_deg = Some(next);
        }
        return Ok(edit);
    }
    if is_constraint_binding(parameter) {
        let Some(constraints) = feature.sketch_constraints() else {
            return Err(format!(
                "{} features do not accept parameter: {parameter}",
                feature.kind()
            ));
        };
        edit.constraints = Some(binding_constraints(constraints, parameter, value)?);
        return Ok(edit);
    }
    match parameter {
        "count" => {
            edit.count = Some(integer_binding_value(parameter, value)?);
            Ok(edit)
        }
        "steps" => {
            edit.steps = Some(integer_binding_value(parameter, value)?);
            Ok(edit)
        }
        "axis" => {
            edit.axis = Some(axis_binding_value(value)?);
            Ok(edit)
        }
        _ => Err(format!("unsupported binding parameter '{parameter}'")),
    }
}

/// Resolve parameter values and feature bindings into concrete features for replay.
pub fn resolve_bound_features(
    features: &[Feature],
    feature_ids: &[String],
    bindings: &[ParameterBinding],
    values: &BTreeMap<String, f64>,
) -> Result<Vec<Feature>, String> {
    if bindings.len() > MAX_BINDINGS {
        return Err(format!(
            "binding limit exceeded: at most {MAX_BINDINGS} bindings are supported"
        ));
    }
    let mut resolved = features.to_vec();
    if bindings.is_empty() {
        return Ok(resolved);
    }
    let labels: Vec<String> = resolved.iter().map(Feature::label).collect();
    for binding in bindings {
        let slot = feature_ids
            .iter()
            .position(|id| id == &binding.feature)
            .ok_or_else(|| {
                format!(
                    "binding references unknown feature '{}'",
                    binding.feature
                )
            })?;
        let parameter = binding.parameter.trim();
        if !is_bindable_parameter(parameter) {
            return Err(format!(
                "binding on feature {} uses unsupported parameter '{}'; bindable parameters: {}, constraint_<index>_value",
                binding.feature,
                binding.parameter,
                BINDABLE_PARAMETERS.join(", ")
            ));
        }
        let expression = validate_parameter_expression(&binding.expression).map_err(|err| {
            format!(
                "binding on feature {} parameter '{parameter}': {err}",
                binding.feature
            )
        })?;
        let value = expr::evaluate(&expression, values).map_err(|err| {
            format!(
                "binding on feature {} parameter '{parameter}': {err}",
                binding.feature
            )
        })?;
        let feature = resolved
            .get_mut(slot)
            .ok_or_else(|| format!("binding references missing feature index {}", slot + 1))?;
        let label = labels
            .get(slot)
            .cloned()
            .unwrap_or_else(|| feature.label());
        let edit = binding_edit(feature, parameter, value)
            .map_err(|err| format!("feature {} ({label}): {err}", slot + 1))?;
        feature
            .apply_edit(&edit)
            .map_err(|err| format!("feature {} ({label}): {err}", slot + 1))?;
    }
    Ok(resolved)
}

pub fn parameter_infos(
    parameters: &[ParameterDef],
    values: &BTreeMap<String, f64>,
) -> Vec<ParameterInfo> {
    parameters
        .iter()
        .map(|def| ParameterInfo {
            name: def.name.clone(),
            expression: def.expression.clone(),
            value: values.get(&def.name).copied().unwrap_or(0.0),
        })
        .collect()
}
