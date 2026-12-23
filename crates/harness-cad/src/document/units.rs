//! Explicit document unit conversion with length-feature rescaling.

use std::collections::{BTreeMap, BTreeSet};

use occt_core::gp::{GpPnt, GpTrsf};
use occt_topo::shape::TopoShape;
use occt_topo::shape_ops::transformed_copy;

use super::CadDocument;
use crate::expr;
use crate::feature::{rescale_feature, Feature};
use crate::parameters::{ParameterBinding, ParameterDef};
use crate::sketch::{parse_constraint_binding, SketchConstraint};
use crate::unit::Unit;

fn binding_is_length(
    binding: &ParameterBinding,
    features: &[Feature],
    feature_ids: &[String],
) -> Result<bool, String> {
    match binding.parameter.as_str() {
        "width" | "depth" | "height" | "radius" | "top_radius" | "major_radius"
        | "minor_radius" | "hole_radius" | "distance" | "thickness" | "ltx" | "translate_x"
        | "translate_y" | "translate_z" => Ok(true),
        "angle_deg" | "rotate_x" | "rotate_y" | "rotate_z" | "count" | "steps" | "axis" => {
            Ok(false)
        }
        other if parse_constraint_binding(other).is_some() => {
            let index = feature_ids
                .iter()
                .position(|id| id == &binding.feature)
                .ok_or_else(|| format!("binding references unknown feature '{}'", binding.feature))?;
            let constraint_index = parse_constraint_binding(other).unwrap_or(0);
            let feature = features
                .get(index)
                .ok_or_else(|| format!("feature '{}' is missing from the history", binding.feature))?;
            let constraints = feature.sketch_constraints().ok_or_else(|| {
                format!(
                    "feature '{}' has no sketch constraints for binding '{}'",
                    binding.feature, other
                )
            })?;
            let constraint = constraints.get(constraint_index).ok_or_else(|| {
                format!(
                    "feature '{}' has no constraint {} for binding '{}'",
                    binding.feature,
                    constraint_index + 1,
                    other
                )
            })?;
            Ok(matches!(
                constraint,
                SketchConstraint::Length { .. } | SketchConstraint::Distance { .. }
            ))
        }
        other => Err(format!(
            "binding parameter '{other}' is not unit-classified; unbind it before converting units"
        )),
    }
}

fn expand_parameter_closure(
    seed: &BTreeSet<String>,
    expressions: &BTreeMap<String, String>,
) -> Result<BTreeSet<String>, String> {
    let mut closure = seed.clone();
    let mut pending: Vec<String> = seed.iter().cloned().collect();
    while let Some(name) = pending.pop() {
        let Some(expression) = expressions.get(&name) else {
            continue;
        };
        for ident in expr::identifiers(expression)? {
            if closure.insert(ident.clone()) {
                pending.push(ident);
            }
        }
    }
    Ok(closure)
}

fn rescale_parameter_expressions(
    features: &[Feature],
    feature_ids: &[String],
    parameters: &mut [ParameterDef],
    bindings: &mut [ParameterBinding],
    factor: f64,
) -> Result<(), String> {
    let mut length_idents: BTreeSet<String> = BTreeSet::new();
    let mut nonlength_idents: BTreeSet<String> = BTreeSet::new();
    let mut length_bindings: Vec<usize> = Vec::new();
    for (index, binding) in bindings.iter().enumerate() {
        let idents = expr::identifiers(&binding.expression).map_err(|err| {
            format!(
                "binding on feature {} parameter '{}': {err}",
                binding.feature, binding.parameter
            )
        })?;
        if binding_is_length(binding, features, feature_ids)? {
            length_bindings.push(index);
            length_idents.extend(idents);
        } else {
            nonlength_idents.extend(idents);
        }
    }
    let expressions: BTreeMap<String, String> = parameters
        .iter()
        .map(|def| (def.name.clone(), def.expression.clone()))
        .collect();
    let length_closure = expand_parameter_closure(&length_idents, &expressions)?;
    let nonlength_closure = expand_parameter_closure(&nonlength_idents, &expressions)?;
    let mixed: Vec<String> = length_closure
        .intersection(&nonlength_closure)
        .cloned()
        .collect();
    if let Some(name) = mixed.first() {
        return Err(format!(
            "parameter '{name}' is referenced by both length and non-length bindings; resolve the mixed usage before converting units"
        ));
    }
    for def in parameters.iter_mut() {
        if nonlength_closure.contains(&def.name) {
            continue;
        }
        def.expression = expr::scale_number_literals(&def.expression, factor)
            .map_err(|err| format!("parameter '{}': {err}", def.name))?;
    }
    for index in length_bindings {
        let binding = &mut bindings[index];
        binding.expression = expr::scale_number_literals(&binding.expression, factor).map_err(|err| {
            format!(
                "binding on feature {} parameter '{}': {err}",
                binding.feature, binding.parameter
            )
        })?;
    }
    Ok(())
}

fn scale_topology_copy(shape: &TopoShape, factor: f64) -> Result<TopoShape, String> {
    if (factor - 1.0).abs() < f64::EPSILON {
        return Ok(shape.clone());
    }
    let mut transform = GpTrsf::identity();
    transform
        .set_scale(&GpPnt::new(0.0, 0.0, 0.0), factor)
        .map_err(|err| format!("failed to build unit scale transform: {err}"))?;
    transformed_copy(shape, &transform)
}

impl CadDocument {
    /// Explicitly convert the document into `target` units, rescaling all
    /// length-valued feature fields, parameter constants, bindings, deflection,
    /// and cached imported geometry. Failure leaves the document unchanged.
    pub fn convert_unit(&mut self, target: Unit) -> Result<(), String> {
        if self.unit == target {
            return Ok(());
        }
        let factor = target.scale_from(self.unit);
        let backup = self.clone();
        let result = (|| -> Result<(), String> {
            let mut features = self.features.clone();
            for feature in &mut features {
                rescale_feature(feature, factor);
            }
            let mut parameters = self.parameters.clone();
            let mut bindings = self.bindings.clone();
            rescale_parameter_expressions(
                &features,
                &self.feature_ids,
                &mut parameters,
                &mut bindings,
                factor,
            )?;
            let first_is_import = matches!(features.first(), Some(Feature::Import { .. }));
            if first_is_import {
                self.base_shape = scale_topology_copy(&self.base_shape, factor)?;
            }
            self.unit = target;
            self.deflection *= factor;
            self.apply_state(
                features,
                self.feature_ids.clone(),
                self.feature_names.clone(),
                self.next_feature_id,
                parameters,
                bindings,
            )
        })();
        if result.is_err() {
            *self = backup;
        }
        result
    }

    pub fn set_unit(&mut self, target: Unit) -> Result<(), String> {
        self.convert_unit(target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feature::{ProjectFile, PROJECT_FORMAT, PROJECT_VERSION};
    use crate::model::CadBuild;
    use crate::spec::{CadKind, CadSpec};

    fn box_spec() -> CadSpec {
        let mut spec = CadSpec::for_kind(CadKind::Box);
        spec.width = 10.0;
        spec.depth = 20.0;
        spec.height = 30.0;
        spec.deflection = 0.05;
        spec
    }

    #[test]
    fn unit_parse_strict_and_tolerance_scaling() {
        assert_eq!(Unit::parse("mm").unwrap(), Unit::Millimeter);
        assert_eq!(Unit::parse("inch").unwrap(), Unit::Inch);
        assert!(Unit::parse("MM").is_err());
        assert!(Unit::parse("cm").is_err());
        assert!((Unit::Inch.to_mm_factor() - 25.4).abs() < 1e-12);
        assert!((Unit::Inch.tolerance_from_mm(1.0e-6) - 1.0e-6 / 25.4).abs() < 1e-18);
        assert!((Unit::Inch.tolerance_to_mm(Unit::Inch.tolerance_from_mm(1.0e-6)) - 1.0e-6).abs() < 1e-18);
    }

    #[test]
    fn mm_inch_conversion_roundtrip_rescales_geometry_and_parameters() {
        let mut document = super::super::CadDocument::from_spec(box_spec()).unwrap();
        assert_eq!(document.unit(), Unit::Millimeter);
        let target = crate::feature::FeatureTarget::Index(1);
        document.set_parameter("w", "10+2").unwrap();
        document.bind_feature_parameter(&target, "width", "w").unwrap();
        let before: CadBuild = document.to_build().unwrap();
        let mm_volume = before.volume;
        let mm_deflection = document.to_project().deflection;
        document.convert_unit(Unit::Inch).unwrap();
        assert_eq!(document.unit(), Unit::Inch);
        let after: CadBuild = document.to_build().unwrap();
        assert_eq!(after.unit, Unit::Inch);
        assert!((after.bbox_max[0] - 12.0 / 25.4).abs() < 1e-9);
        assert!((document.to_project().deflection - mm_deflection / 25.4).abs() < 1e-12);
        assert!((after.volume - mm_volume / 25.4_f64.powi(3)).abs() < 1e-6);
        let project = document.to_project();
        assert_eq!(project.version, PROJECT_VERSION);
        assert_eq!(project.unit, Some(Unit::Inch));
        assert_eq!(project.revision_id, Some(document.revision_id()));
        let w_expr = &project
            .parameters
            .iter()
            .find(|def| def.name == "w")
            .expect("w parameter")
            .expression;
        let w_value = expr::evaluate(w_expr, &BTreeMap::new()).unwrap();
        assert!((w_value - 12.0 / 25.4).abs() < 1e-9, "w_expr={w_expr}");
        document.convert_unit(Unit::Millimeter).unwrap();
        assert_eq!(document.unit(), Unit::Millimeter);
        let restored: CadBuild = document.to_build().unwrap();
        assert!((restored.bbox_max[0] - 12.0).abs() < 1e-9);
        assert!((restored.volume - mm_volume).abs() < 1e-6);
        assert_eq!(restored.unit, Unit::Millimeter);
    }

    #[test]
    fn unit_conversion_is_accessible_via_set_unit_alias() {
        let mut document = super::super::CadDocument::from_spec(box_spec()).unwrap();
        document.set_unit(Unit::Inch).unwrap();
        assert_eq!(document.unit(), Unit::Inch);
    }

    #[test]
    fn legacy_v5_project_migrates_to_mm_and_v6_requires_unit() {
        let document = super::super::CadDocument::from_spec(box_spec()).unwrap();
        let project = document.to_project();
        let mut legacy = serde_json::to_value(&project).unwrap();
        legacy["version"] = serde_json::json!(5);
        legacy.as_object_mut().unwrap().remove("unit");
        legacy.as_object_mut().unwrap().remove("revision_id");
        let legacy_project: ProjectFile = serde_json::from_value(legacy).unwrap();
        let migrated = super::super::CadDocument::from_project(legacy_project, None).unwrap();
        assert_eq!(migrated.unit(), Unit::Millimeter);
        assert_eq!(migrated.unit_migration_source(), Some("defaulted_to_mm_from_v5"));

        let mut missing_unit = serde_json::to_value(&project).unwrap();
        missing_unit["version"] = serde_json::json!(6);
        missing_unit.as_object_mut().unwrap().remove("unit");
        let project_missing: ProjectFile = serde_json::from_value(missing_unit).unwrap();
        assert!(super::super::CadDocument::from_project(project_missing, None).is_err());

        let invalid = format!(
            r#"{{"format":"{PROJECT_FORMAT}","version":6,"unit":"cm","deflection":0.05,"features":[]}}"#
        );
        assert!(serde_json::from_str::<ProjectFile>(&invalid).is_err());
    }
}
