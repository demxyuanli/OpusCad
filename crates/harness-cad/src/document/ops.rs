//! Feature mutation, target resolution, history, and export operations.

use super::{format_feature_id, CadDocument};
use crate::feature::{
    is_identity_transform, validate_chamfer, validate_fillet, validate_multi_transform,
    validate_shell, BooleanOp, BooleanOperand, Feature, FeatureEdit, FeatureTarget,
    HistoryFeature,
};
use crate::io::{ExportFormat, ExportInfo};
use crate::model::build_from_shape;

impl CadDocument {
    pub fn apply_boolean(&mut self, op: BooleanOp, operand: &BooleanOperand) -> Result<(), String> {
        let mut features = self.features.clone();
        features.push(Feature::Boolean {
            operation: op,
            operand: operand.clone(),
        });
        self.replace_features(features)
    }

    pub fn apply_transform(
        &mut self,
        translate: [f64; 3],
        rotate_deg: [f64; 3],
    ) -> Result<(), String> {
        if is_identity_transform(&translate, &rotate_deg) {
            return Err("transform requires a non-zero translate or rotate_deg".to_string());
        }
        let mut features = self.features.clone();
        features.push(Feature::Transform {
            translate,
            rotate_deg,
        });
        self.replace_features(features)
    }

    /// Append a constant-radius fillet on the selected 0-based edge indices.
    pub fn apply_fillet(&mut self, radius: f64, edges: &[usize]) -> Result<(), String> {
        validate_fillet(radius, edges)?;
        let mut features = self.features.clone();
        features.push(Feature::Fillet {
            radius,
            edges: edges.to_vec(),
        });
        self.replace_features(features)
    }

    /// Append a constant-distance chamfer on the selected 0-based edge indices.
    pub fn apply_chamfer(&mut self, distance: f64, edges: &[usize]) -> Result<(), String> {
        validate_chamfer(distance, edges)?;
        let mut features = self.features.clone();
        features.push(Feature::Chamfer {
            distance,
            edges: edges.to_vec(),
        });
        self.replace_features(features)
    }

    /// Append a hollow shell opening the selected 0-based face indices.
    pub fn apply_shell(&mut self, thickness: f64, opening_faces: &[usize]) -> Result<(), String> {
        validate_shell(thickness, opening_faces)?;
        let mut features = self.features.clone();
        features.push(Feature::Shell {
            thickness,
            opening_faces: opening_faces.to_vec(),
        });
        self.replace_features(features)
    }

    /// Append a fused linear or circular pattern of the active shape.
    pub fn apply_pattern(
        &mut self,
        count: u32,
        translate: [f64; 3],
        rotate_deg: [f64; 3],
    ) -> Result<(), String> {
        validate_multi_transform("pattern", count, &translate, &rotate_deg)?;
        let mut features = self.features.clone();
        features.push(Feature::Pattern {
            count,
            translate,
            rotate_deg,
        });
        self.replace_features(features)
    }

    /// Append a mirror operation across an origin plane.
    pub fn apply_mirror(
        &mut self,
        plane: crate::feature::MirrorPlane,
        keep_original: bool,
    ) -> Result<(), String> {
        let mut features = self.features.clone();
        features.push(Feature::Mirror {
            plane,
            keep_original,
        });
        self.replace_features(features)
    }

    /// Append a swept sequence of transformed copies fused into the active shape.
    pub fn apply_sweep(
        &mut self,
        steps: u32,
        translate: [f64; 3],
        rotate_deg: [f64; 3],
    ) -> Result<(), String> {
        validate_multi_transform("sweep", steps, &translate, &rotate_deg)?;
        let mut features = self.features.clone();
        features.push(Feature::Sweep {
            steps,
            translate,
            rotate_deg,
        });
        self.replace_features(features)
    }

    /// Resolve a feature target to its 1-based history index.
    pub fn resolve_feature(&self, target: &FeatureTarget) -> Result<usize, String> {
        match target {
            FeatureTarget::Index(index) => {
                if *index == 0 || *index > self.features.len() {
                    return Err(format!(
                        "feature index {index} is out of range; the document has {} feature(s)",
                        self.features.len()
                    ));
                }
                Ok(*index)
            }
            FeatureTarget::Id(id) => {
                let needle = id.trim();
                self.feature_ids
                    .iter()
                    .position(|item| item == needle)
                    .map(|index| index + 1)
                    .ok_or_else(|| {
                        format!(
                            "feature id '{needle}' was not found; available ids: {}",
                            self.feature_ids.join(", ")
                        )
                    })
            }
            FeatureTarget::Name(name) => {
                let needle = name.trim();
                self.feature_names
                    .iter()
                    .position(|item| item.as_deref() == Some(needle))
                    .map(|index| index + 1)
                    .ok_or_else(|| {
                        format!("feature name '{needle}' was not found; assign a name with feature_edit")
                    })
            }
        }
    }

    fn validate_feature_name(&self, slot: usize, name: &str) -> Result<String, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("feature name must not be empty".to_string());
        }
        if trimmed.chars().count() > 64 {
            return Err("feature name must be at most 64 characters".to_string());
        }
        for (index, existing) in self.feature_names.iter().enumerate() {
            if index != slot && existing.as_deref() == Some(trimmed) {
                return Err(format!(
                    "feature name '{trimmed}' is already used by feature {}",
                    index + 1
                ));
            }
        }
        Ok(trimmed.to_string())
    }

    /// Edit one feature's parameters by its 1-based history index and replay the document.
    /// On failure the document is left unchanged and the error names the failing feature.
    pub fn edit_feature(&mut self, index: usize, edit: &FeatureEdit) -> Result<(), String> {
        self.edit_feature_at(index, edit)
    }

    fn edit_feature_at(&mut self, index: usize, edit: &FeatureEdit) -> Result<(), String> {
        if index == 0 || index > self.features.len() {
            return Err(format!(
                "feature index {index} is out of range; the document has {} feature(s)",
                self.features.len()
            ));
        }
        if edit.is_empty() {
            return Err("no editable parameters were provided".to_string());
        }
        let slot = index - 1;
        let validated_name = match edit.name.as_deref() {
            Some(name) => Some(self.validate_feature_name(slot, name)?),
            None => None,
        };
        if edit.has_geometry_edits() {
            let mut features = self.features.clone();
            let target = &mut features[slot];
            let label = target.label();
            target
                .apply_edit(edit)
                .map_err(|err| format!("feature {index} ({label}): {err}"))?;
            self.replace_features(features)?;
        }
        if let Some(name) = validated_name {
            self.feature_names[slot] = Some(name);
        }
        Ok(())
    }

    pub fn edit_feature_target(
        &mut self,
        target: &FeatureTarget,
        edit: &FeatureEdit,
    ) -> Result<usize, String> {
        let index = self.resolve_feature(target)?;
        self.edit_feature_at(index, edit)?;
        Ok(index)
    }

    pub fn feature_ids(&self) -> &[String] {
        &self.feature_ids
    }

    pub fn feature_names(&self) -> &[Option<String>] {
        &self.feature_names
    }

    pub fn features(&self) -> &[Feature] {
        &self.features
    }

    pub fn deflection(&self) -> f64 {
        self.deflection
    }

    pub fn history_entries(&self) -> Vec<HistoryFeature> {
        self.features
            .iter()
            .enumerate()
            .map(|(index, feature)| HistoryFeature {
                index: index + 1,
                id: self
                    .feature_ids
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| format_feature_id(index as u32 + 1)),
                name: self.feature_names.get(index).cloned().flatten(),
                kind: feature.kind().to_string(),
                label: feature.label(),
                editable: feature.editable(),
                detail: Some(feature.clone()),
            })
            .collect()
    }

    pub fn to_build(&self) -> Result<crate::model::CadBuild, String> {
        build_from_shape(&self.shape, &self.spec, self.meta.clone())
    }

    pub fn export(
        &self,
        format: ExportFormat,
        path: &std::path::Path,
        deflection: f64,
    ) -> Result<ExportInfo, String> {
        crate::io::export_shape(&self.shape, format, path, deflection, &self.meta.label)
    }
}
