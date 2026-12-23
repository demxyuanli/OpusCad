//! Feature mutation, target resolution, history, and export operations.

use super::{format_feature_id, CadDocument};
use crate::feature::{
    is_identity_transform, normalize_loft_sections, resolve_sketch_holes, resolve_sketch_path,
    resolve_sketch_profile, validate_chamfer, validate_extrude, validate_fillet,
    validate_multi_transform, validate_revolve, validate_shell, BooleanOp, BooleanOperand,
    Feature, FeatureEdit, FeatureTarget, HistoryFeature, LoftSection, LocalFrame, Plane,
    RevolveAxis, SketchConstraint, SketchEntity,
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

    /// Append an extruded sketch profile fused into the active model.
    pub fn apply_extrude(
        &mut self,
        plane: Plane,
        profile: Vec<[f64; 2]>,
        height: f64,
    ) -> Result<(), String> {
        self.apply_extrude_with(
            plane,
            profile,
            Vec::new(),
            Vec::new(),
            BooleanOp::Fuse,
            height,
        )
    }

    /// Append an extruded sketch profile with optional constraints, holes, and a
    /// fuse, cut, or common operation against the active model.
    pub fn apply_extrude_with(
        &mut self,
        plane: Plane,
        profile: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        constraints: Vec<SketchConstraint>,
        operation: BooleanOp,
        height: f64,
    ) -> Result<(), String> {
        self.apply_extrude_sketch(
            plane,
            profile,
            holes,
            constraints,
            Vec::new(),
            Vec::new(),
            None,
            operation,
            height,
        )
    }

    /// Append an extruded sketch supporting entity-defined loops and a local
    /// sketch coordinate system.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_extrude_sketch(
        &mut self,
        plane: Plane,
        profile: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        constraints: Vec<SketchConstraint>,
        entities: Vec<SketchEntity>,
        hole_entities: Vec<Vec<SketchEntity>>,
        frame: Option<LocalFrame>,
        operation: BooleanOp,
        height: f64,
    ) -> Result<(), String> {
        if let Some(frame) = &frame {
            frame.validated()?;
        }
        let profile = resolve_sketch_profile(&profile, &constraints, &entities)?;
        let holes = resolve_sketch_holes(&profile, &holes, &hole_entities)?;
        validate_extrude(height)?;
        let mut features = self.features.clone();
        features.push(Feature::Extrude {
            plane,
            profile,
            holes,
            constraints,
            entities,
            hole_entities,
            frame,
            operation,
            height,
        });
        self.replace_features(features)
    }

    /// Append a revolved sketch profile fused into the active model.
    pub fn apply_revolve(
        &mut self,
        plane: Plane,
        profile: Vec<[f64; 2]>,
        axis: RevolveAxis,
        angle_deg: f64,
    ) -> Result<(), String> {
        self.apply_revolve_with(
            plane,
            profile,
            Vec::new(),
            Vec::new(),
            BooleanOp::Fuse,
            axis,
            angle_deg,
        )
    }

    /// Append a revolved sketch profile with optional constraints, holes, and a
    /// fuse, cut, or common operation against the active model.
    pub fn apply_revolve_with(
        &mut self,
        plane: Plane,
        profile: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        constraints: Vec<SketchConstraint>,
        operation: BooleanOp,
        axis: RevolveAxis,
        angle_deg: f64,
    ) -> Result<(), String> {
        self.apply_revolve_sketch(
            plane,
            profile,
            holes,
            constraints,
            Vec::new(),
            Vec::new(),
            None,
            operation,
            axis,
            angle_deg,
        )
    }

    /// Append a revolved sketch supporting entity-defined loops and a local
    /// sketch coordinate system.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_revolve_sketch(
        &mut self,
        plane: Plane,
        profile: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        constraints: Vec<SketchConstraint>,
        entities: Vec<SketchEntity>,
        hole_entities: Vec<Vec<SketchEntity>>,
        frame: Option<LocalFrame>,
        operation: BooleanOp,
        axis: RevolveAxis,
        angle_deg: f64,
    ) -> Result<(), String> {
        if let Some(frame) = &frame {
            frame.validated()?;
        }
        let profile = resolve_sketch_profile(&profile, &constraints, &entities)?;
        let holes = resolve_sketch_holes(&profile, &holes, &hole_entities)?;
        validate_revolve(plane, &profile, axis, angle_deg)?;
        for (index, hole) in holes.iter().enumerate() {
            validate_revolve(plane, hole, axis, angle_deg)
                .map_err(|err| format!("hole {index}: {err}"))?;
        }
        let mut features = self.features.clone();
        features.push(Feature::Revolve {
            plane,
            profile,
            holes,
            constraints,
            entities,
            hole_entities,
            frame,
            operation,
            axis,
            angle_deg,
        });
        self.replace_features(features)
    }

    /// Append a lofted sketch between multiple offset sections.
    pub fn apply_loft(
        &mut self,
        plane: Plane,
        sections: Vec<LoftSection>,
        ruled: bool,
    ) -> Result<(), String> {
        self.apply_loft_with(plane, sections, BooleanOp::Fuse, ruled)
    }

    /// Append a lofted sketch with an explicit combine operation.
    pub fn apply_loft_with(
        &mut self,
        plane: Plane,
        sections: Vec<LoftSection>,
        operation: BooleanOp,
        ruled: bool,
    ) -> Result<(), String> {
        self.apply_loft_framed(plane, sections, None, operation, ruled)
    }

    /// Append a lofted sketch with an optional local frame applied to all
    /// section offsets and profiles.
    pub fn apply_loft_framed(
        &mut self,
        plane: Plane,
        sections: Vec<LoftSection>,
        frame: Option<LocalFrame>,
        operation: BooleanOp,
        ruled: bool,
    ) -> Result<(), String> {
        if let Some(frame) = &frame {
            frame.validated()?;
        }
        let sections = normalize_loft_sections(&sections)?;
        let mut features = self.features.clone();
        features.push(Feature::Loft {
            plane,
            sections,
            frame,
            operation,
            ruled,
        });
        self.replace_features(features)
    }

    /// Append a sketch profile swept along an open planar path.
    pub fn apply_path_sweep(
        &mut self,
        plane: Plane,
        profile: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        constraints: Vec<SketchConstraint>,
        path: Vec<[f64; 2]>,
        operation: BooleanOp,
        ruled: bool,
    ) -> Result<(), String> {
        self.apply_path_sweep_sketch(
            plane,
            profile,
            holes,
            constraints,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            None,
            path,
            operation,
            ruled,
        )
    }

    /// Append a path sweep supporting entity-defined profiles, holes, paths,
    /// and a local sketch coordinate system.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_path_sweep_sketch(
        &mut self,
        plane: Plane,
        profile: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        constraints: Vec<SketchConstraint>,
        entities: Vec<SketchEntity>,
        hole_entities: Vec<Vec<SketchEntity>>,
        path_entities: Vec<SketchEntity>,
        frame: Option<LocalFrame>,
        path: Vec<[f64; 2]>,
        operation: BooleanOp,
        ruled: bool,
    ) -> Result<(), String> {
        if let Some(frame) = &frame {
            frame.validated()?;
        }
        let profile = resolve_sketch_profile(&profile, &constraints, &entities)?;
        let holes = resolve_sketch_holes(&profile, &holes, &hole_entities)?;
        let path = resolve_sketch_path(&path, &path_entities)?;
        let mut features = self.features.clone();
        features.push(Feature::PathSweep {
            plane,
            profile,
            holes,
            constraints,
            entities,
            hole_entities,
            path_entities,
            frame,
            path,
            operation,
            ruled,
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
            let feature_id = self.feature_ids.get(slot).cloned().unwrap_or_default();
            for field in edit.provided_fields() {
                if field == "name" {
                    continue;
                }
                let candidates: Vec<&str> = match field {
                    "translate" => vec!["translate_x", "translate_y", "translate_z"],
                    "rotate_deg" => vec!["rotate_x", "rotate_y", "rotate_z"],
                    other => vec![other],
                };
                if let Some(binding) = candidates.iter().find_map(|name| {
                    self.bindings
                        .iter()
                        .find(|item| item.feature == feature_id && item.parameter == *name)
                }) {
                    return Err(format!(
                        "feature {index}: parameter '{}' is bound to expression '{}'; edit the parameter or unbind it first",
                        binding.parameter, binding.expression
                    ));
                }
                if field == "constraints" {
                    if let Some(binding) = self.bindings.iter().find(|item| {
                        item.feature == feature_id
                            && crate::sketch::is_constraint_binding(&item.parameter)
                    }) {
                        return Err(format!(
                            "feature {index}: parameter '{}' is bound to expression '{}'; edit the parameter or unbind it first",
                            binding.parameter, binding.expression
                        ));
                    }
                }
            }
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
            .map(|(index, feature)| {
                let display = self.resolved_features.get(index).unwrap_or(feature);
                HistoryFeature {
                    index: index + 1,
                    id: self
                        .feature_ids
                        .get(index)
                        .cloned()
                        .unwrap_or_else(|| format_feature_id(index as u32 + 1)),
                    name: self.feature_names.get(index).cloned().flatten(),
                    kind: display.kind().to_string(),
                    label: display.label(),
                    editable: feature.editable(),
                    detail: Some(display.clone()),
                }
            })
            .collect()
    }

    pub fn to_build(&self) -> Result<crate::model::CadBuild, String> {
        if let Some(build) = &self.cached_build {
            return Ok(build.clone());
        }
        let mut build = build_from_shape(&self.shape, &self.spec, self.meta.clone())?;
        build.document_id = self.document_id.clone();
        build.revision_id = self.revision_id;
        build.unit = self.unit;
        Ok(build)
    }

    pub fn export(
        &self,
        format: ExportFormat,
        path: &std::path::Path,
        deflection: f64,
    ) -> Result<ExportInfo, String> {
        crate::io::export_shape_in_unit(
            &self.shape,
            format,
            path,
            deflection,
            &self.meta.label,
            self.unit,
        )
    }
}
