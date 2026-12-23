//! Named parameters and expression bindings on the active CAD document.

use crate::expr;
use crate::feature::FeatureTarget;
use crate::parameters::{
    binding_edit, is_bindable_parameter, validate_parameter_expression, validate_parameter_name,
    ParameterBinding, ParameterDef, BINDABLE_PARAMETERS, MAX_BINDINGS, MAX_PARAMETERS,
};

use super::CadDocument;

impl CadDocument {
    /// Add or update a named parameter expression and replay dependent features.
    pub fn set_parameter(&mut self, name: &str, expression: &str) -> Result<f64, String> {
        let name = validate_parameter_name(name)?;
        let expression = validate_parameter_expression(expression)?;
        let mut parameters = self.parameters.clone();
        match parameters.iter_mut().find(|def| def.name == name) {
            Some(def) => def.expression = expression,
            None => {
                if parameters.len() >= MAX_PARAMETERS {
                    return Err(format!(
                        "parameter limit reached: at most {MAX_PARAMETERS} parameters are supported"
                    ));
                }
                parameters.push(ParameterDef {
                    name: name.clone(),
                    expression,
                });
            }
        }
        let features = self.features.clone();
        let feature_ids = self.feature_ids.clone();
        let feature_names = self.feature_names.clone();
        let next_feature_id = self.next_feature_id;
        let bindings = self.bindings.clone();
        self.apply_state(
            features,
            feature_ids,
            feature_names,
            next_feature_id,
            parameters,
            bindings,
        )?;
        self.parameter_values
            .get(&name)
            .copied()
            .ok_or_else(|| format!("parameter '{name}' was not evaluated"))
    }

    /// Remove a named parameter when no other parameter or binding references it.
    pub fn remove_parameter(&mut self, name: &str) -> Result<(), String> {
        let name = validate_parameter_name(name)?;
        if !self.parameters.iter().any(|def| def.name == name) {
            return Err(format!("parameter '{name}' was not found"));
        }
        for def in &self.parameters {
            if def.name == name {
                continue;
            }
            let idents = expr::identifiers(&def.expression)
                .map_err(|err| format!("parameter '{}': {err}", def.name))?;
            if idents.contains(&name) {
                return Err(format!(
                    "parameter '{name}' is referenced by parameter '{}'",
                    def.name
                ));
            }
        }
        for binding in &self.bindings {
            let idents = expr::identifiers(&binding.expression).map_err(|err| {
                format!(
                    "binding on feature {} parameter '{}': {err}",
                    binding.feature, binding.parameter
                )
            })?;
            if idents.contains(&name) {
                return Err(format!(
                    "parameter '{name}' is referenced by feature {} parameter '{}'",
                    binding.feature, binding.parameter
                ));
            }
        }
        let parameters: Vec<ParameterDef> = self
            .parameters
            .iter()
            .filter(|def| def.name != name)
            .cloned()
            .collect();
        let features = self.features.clone();
        let feature_ids = self.feature_ids.clone();
        let feature_names = self.feature_names.clone();
        let next_feature_id = self.next_feature_id;
        let bindings = self.bindings.clone();
        self.apply_state(
            features,
            feature_ids,
            feature_names,
            next_feature_id,
            parameters,
            bindings,
        )
    }

    /// Bind one feature parameter to an expression and replay the document.
    pub fn bind_feature_parameter(
        &mut self,
        target: &FeatureTarget,
        parameter: &str,
        expression: &str,
    ) -> Result<usize, String> {
        let index = self.resolve_feature(target)?;
        let parameter = parameter.trim();
        if !is_bindable_parameter(parameter) {
            return Err(format!(
                "unsupported binding parameter '{parameter}'; bindable parameters: {}, constraint_<index>_value",
                BINDABLE_PARAMETERS.join(", ")
            ));
        }
        let expression = validate_parameter_expression(expression)?;
        let feature_id = self
            .feature_ids
            .get(index - 1)
            .cloned()
            .ok_or_else(|| format!("feature index {index} has no stable id"))?;
        let mut bindings = self.bindings.clone();
        match bindings
            .iter_mut()
            .find(|item| item.feature == feature_id && item.parameter == parameter)
        {
            Some(binding) => binding.expression = expression,
            None => {
                if bindings.len() >= MAX_BINDINGS {
                    return Err(format!(
                        "binding limit reached: at most {MAX_BINDINGS} bindings are supported"
                    ));
                }
                bindings.push(ParameterBinding {
                    feature: feature_id,
                    parameter: parameter.to_string(),
                    expression,
                });
            }
        }
        let features = self.features.clone();
        let feature_ids = self.feature_ids.clone();
        let feature_names = self.feature_names.clone();
        let next_feature_id = self.next_feature_id;
        let parameters = self.parameters.clone();
        self.apply_state(
            features,
            feature_ids,
            feature_names,
            next_feature_id,
            parameters,
            bindings,
        )?;
        Ok(index)
    }

    /// Remove a binding and freeze its current evaluated value into the feature literal.
    pub fn unbind_feature_parameter(
        &mut self,
        target: &FeatureTarget,
        parameter: &str,
    ) -> Result<usize, String> {
        let index = self.resolve_feature(target)?;
        let parameter = parameter.trim();
        let feature_id = self
            .feature_ids
            .get(index - 1)
            .cloned()
            .ok_or_else(|| format!("feature index {index} has no stable id"))?;
        let slot = index - 1;
        let Some(binding) = self
            .bindings
            .iter()
            .find(|item| item.feature == feature_id && item.parameter == parameter)
            .cloned()
        else {
            return Err(format!(
                "feature {feature_id} parameter '{parameter}' is not bound"
            ));
        };
        let value = expr::evaluate(&binding.expression, &self.parameter_values).map_err(|err| {
            format!(
                "binding on feature {} parameter '{parameter}': {err}",
                binding.feature
            )
        })?;
        let mut features = self.features.clone();
        let label = features
            .get(slot)
            .map(|feature| feature.label())
            .unwrap_or_default();
        let edit = binding_edit(&features[slot], parameter, value)
            .map_err(|err| format!("feature {index} ({label}): {err}"))?;
        features[slot]
            .apply_edit(&edit)
            .map_err(|err| format!("feature {index} ({label}): {err}"))?;
        let bindings: Vec<ParameterBinding> = self
            .bindings
            .iter()
            .filter(|item| !(item.feature == feature_id && item.parameter == parameter))
            .cloned()
            .collect();
        let feature_ids = self.feature_ids.clone();
        let feature_names = self.feature_names.clone();
        let next_feature_id = self.next_feature_id;
        let parameters = self.parameters.clone();
        self.apply_state(
            features,
            feature_ids,
            feature_names,
            next_feature_id,
            parameters,
            bindings,
        )?;
        Ok(index)
    }
}
