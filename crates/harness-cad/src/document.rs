//! Stateful B-Rep document built by replaying a parametric feature history.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use occt_topo::shape::TopoShape;

use crate::feature::{
    normalize_constrained_profile, normalize_loft_sections, normalize_sketch_holes,
    normalize_sketch_path, validate_extrude, validate_revolve, validate_wedge, BooleanOp, Feature,
    LoftSection, Plane, ProjectFile, ProjectInfo, RevolveAxis, SketchConstraint,
    LEGACY_PROJECT_FORMAT, MIN_PROJECT_VERSION, PROJECT_FORMAT, PROJECT_VERSION,
};
use crate::io::{ImportFormat, ImportedShape};
use crate::model::BuildMeta;
use crate::parameters::{
    evaluate_parameters, parameter_infos, resolve_bound_features, ParameterBinding, ParameterDef,
    ParameterInfo,
};
use crate::spec::CadSpec;

mod ops;
mod parameters;
mod replay;
mod support;

use support::{extend_feature_metadata, format_feature_id, normalize_feature_metadata};

/// Active B-Rep document: a replayable feature program plus its derived shape and metadata.
#[derive(Clone, Debug)]
pub struct CadDocument {
    features: Vec<Feature>,
    resolved_features: Vec<Feature>,
    feature_ids: Vec<String>,
    feature_names: Vec<Option<String>>,
    next_feature_id: u32,
    parameters: Vec<ParameterDef>,
    bindings: Vec<ParameterBinding>,
    parameter_values: BTreeMap<String, f64>,
    deflection: f64,
    base_shape: TopoShape,
    shape: TopoShape,
    spec: CadSpec,
    meta: BuildMeta,
}

impl CadDocument {
    fn from_features(
        features: Vec<Feature>,
        deflection: f64,
        import_root: Option<&Path>,
        cached_import_shape: Option<TopoShape>,
        feature_ids: Vec<String>,
        feature_names: Vec<Option<String>>,
        next_feature_id: u32,
        parameters: Vec<ParameterDef>,
        bindings: Vec<ParameterBinding>,
    ) -> Result<Self, String> {
        let (feature_ids, feature_names, next_feature_id) =
            normalize_feature_metadata(features.len(), feature_ids, feature_names, next_feature_id);
        let parameter_values = evaluate_parameters(&parameters)?;
        let resolved_features =
            resolve_bound_features(&features, &feature_ids, &bindings, &parameter_values)?;
        let replayed = Self::replay(
            &resolved_features,
            deflection,
            import_root,
            cached_import_shape.as_ref(),
        )?;
        Ok(Self {
            features,
            resolved_features,
            feature_ids,
            feature_names,
            next_feature_id,
            parameters,
            bindings,
            parameter_values,
            deflection,
            base_shape: replayed.base_shape,
            shape: replayed.shape,
            spec: replayed.spec,
            meta: replayed.meta,
        })
    }

    pub fn from_spec(spec: CadSpec) -> Result<Self, String> {
        let features = vec![Feature::Primitive { spec }];
        Self::from_features(
            features,
            spec.deflection,
            None,
            None,
            Vec::new(),
            Vec::new(),
            0,
            Vec::new(),
            Vec::new(),
        )
    }

    /// Build a document whose first feature is a right-angular wedge.
    pub fn from_wedge(dx: f64, dy: f64, dz: f64, ltx: f64, deflection: f64) -> Result<Self, String> {
        validate_wedge(dx, dy, dz, ltx)?;
        let features = vec![Feature::Wedge { dx, dy, dz, ltx }];
        Self::from_features(
            features,
            deflection,
            None,
            None,
            Vec::new(),
            Vec::new(),
            0,
            Vec::new(),
            Vec::new(),
        )
    }

    /// Build a document whose first feature extrudes a closed 2D sketch profile.
    pub fn from_extrude(
        plane: Plane,
        profile: Vec<[f64; 2]>,
        height: f64,
        deflection: f64,
    ) -> Result<Self, String> {
        Self::from_extrude_with(
            plane,
            profile,
            Vec::new(),
            Vec::new(),
            BooleanOp::Fuse,
            height,
            deflection,
        )
    }

    /// Build a document whose first feature extrudes a profile with optional
    /// constraints, inner hole loops, and operation; the first feature always
    /// uses the fuse operation.
    pub fn from_extrude_with(
        plane: Plane,
        profile: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        constraints: Vec<SketchConstraint>,
        operation: BooleanOp,
        height: f64,
        deflection: f64,
    ) -> Result<Self, String> {
        if operation != BooleanOp::Fuse {
            return Err(format!(
                "extrude {} requires an active model; only fuse is allowed as the first feature",
                operation.as_str()
            ));
        }
        let profile = normalize_constrained_profile(&profile, &constraints)?;
        let holes = normalize_sketch_holes(&profile, &holes)?;
        validate_extrude(height)?;
        let features = vec![Feature::Extrude {
            plane,
            profile,
            holes,
            constraints,
            operation,
            height,
        }];
        Self::from_features(
            features,
            deflection,
            None,
            None,
            Vec::new(),
            Vec::new(),
            0,
            Vec::new(),
            Vec::new(),
        )
    }

    /// Build a document whose first feature revolves a closed 2D sketch profile.
    pub fn from_revolve(
        plane: Plane,
        profile: Vec<[f64; 2]>,
        axis: RevolveAxis,
        angle_deg: f64,
        deflection: f64,
    ) -> Result<Self, String> {
        Self::from_revolve_with(
            plane,
            profile,
            Vec::new(),
            Vec::new(),
            BooleanOp::Fuse,
            axis,
            angle_deg,
            deflection,
        )
    }

    /// Build a document whose first feature revolves a profile with optional
    /// constraints, inner hole loops, and operation; the first feature always
    /// uses the fuse operation.
    pub fn from_revolve_with(
        plane: Plane,
        profile: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        constraints: Vec<SketchConstraint>,
        operation: BooleanOp,
        axis: RevolveAxis,
        angle_deg: f64,
        deflection: f64,
    ) -> Result<Self, String> {
        if operation != BooleanOp::Fuse {
            return Err(format!(
                "revolve {} requires an active model; only fuse is allowed as the first feature",
                operation.as_str()
            ));
        }
        let profile = normalize_constrained_profile(&profile, &constraints)?;
        let holes = normalize_sketch_holes(&profile, &holes)?;
        validate_revolve(plane, &profile, axis, angle_deg)?;
        for (index, hole) in holes.iter().enumerate() {
            validate_revolve(plane, hole, axis, angle_deg)
                .map_err(|err| format!("hole {index}: {err}"))?;
        }
        let features = vec![Feature::Revolve {
            plane,
            profile,
            holes,
            constraints,
            operation,
            axis,
            angle_deg,
        }];
        Self::from_features(
            features,
            deflection,
            None,
            None,
            Vec::new(),
            Vec::new(),
            0,
            Vec::new(),
            Vec::new(),
        )
    }

    /// Build a document whose first feature lofts between sketch sections.
    pub fn from_loft(
        plane: Plane,
        sections: Vec<LoftSection>,
        deflection: f64,
    ) -> Result<Self, String> {
        Self::from_loft_with(plane, sections, BooleanOp::Fuse, false, deflection)
    }

    /// Build a document whose first feature lofts between sketch sections.
    pub fn from_loft_with(
        plane: Plane,
        sections: Vec<LoftSection>,
        operation: BooleanOp,
        ruled: bool,
        deflection: f64,
    ) -> Result<Self, String> {
        if operation != BooleanOp::Fuse {
            return Err(format!(
                "loft {} requires an active model; only fuse is allowed as the first feature",
                operation.as_str()
            ));
        }
        let sections = normalize_loft_sections(&sections)?;
        let features = vec![Feature::Loft {
            plane,
            sections,
            operation,
            ruled,
        }];
        Self::from_features(
            features,
            deflection,
            None,
            None,
            Vec::new(),
            Vec::new(),
            0,
            Vec::new(),
            Vec::new(),
        )
    }

    /// Build a document whose first feature sweeps a sketch profile along a path.
    pub fn from_path_sweep(
        plane: Plane,
        profile: Vec<[f64; 2]>,
        path: Vec<[f64; 2]>,
        deflection: f64,
    ) -> Result<Self, String> {
        Self::from_path_sweep_with(
            plane,
            profile,
            Vec::new(),
            Vec::new(),
            path,
            BooleanOp::Fuse,
            false,
            deflection,
        )
    }

    /// Build a document whose first feature sweeps a sketch profile along a path.
    pub fn from_path_sweep_with(
        plane: Plane,
        profile: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        constraints: Vec<SketchConstraint>,
        path: Vec<[f64; 2]>,
        operation: BooleanOp,
        ruled: bool,
        deflection: f64,
    ) -> Result<Self, String> {
        if operation != BooleanOp::Fuse {
            return Err(format!(
                "path_sweep {} requires an active model; only fuse is allowed as the first feature",
                operation.as_str()
            ));
        }
        let profile = normalize_constrained_profile(&profile, &constraints)?;
        let holes = normalize_sketch_holes(&profile, &holes)?;
        let path = normalize_sketch_path(&path)?;
        let features = vec![Feature::PathSweep {
            plane,
            profile,
            holes,
            constraints,
            path,
            operation,
            ruled,
        }];
        Self::from_features(
            features,
            deflection,
            None,
            None,
            Vec::new(),
            Vec::new(),
            0,
            Vec::new(),
            Vec::new(),
        )
    }

    pub fn from_import(
        imported: ImportedShape,
        deflection: f64,
        stored_path: Option<String>,
        format: Option<ImportFormat>,
    ) -> Result<Self, String> {
        let feature = Feature::Import {
            label: imported.label.clone(),
            source: imported.source.clone(),
            kind: imported.kind.clone(),
            title: imported.title.clone(),
            path: stored_path,
            format: format.map(|value| value.as_str().to_string()),
        };
        Self::from_features(
            vec![feature],
            deflection,
            None,
            Some(imported.shape),
            Vec::new(),
            Vec::new(),
            0,
            Vec::new(),
            Vec::new(),
        )
    }

    pub fn from_project(project: ProjectFile, import_root: Option<&Path>) -> Result<Self, String> {
        if project.format != PROJECT_FORMAT && project.format != LEGACY_PROJECT_FORMAT {
            return Err(format!("unsupported project format: {}", project.format));
        }
        if project.version < MIN_PROJECT_VERSION || project.version > PROJECT_VERSION {
            return Err(format!(
                "unsupported project version {}; supported versions are {MIN_PROJECT_VERSION}..={PROJECT_VERSION}",
                project.version
            ));
        }
        Self::from_features(
            project.features,
            project.deflection,
            import_root,
            None,
            project.feature_ids,
            project.feature_names,
            project.next_feature_id,
            project.parameters,
            project.bindings,
        )
    }

    pub fn to_project(&self) -> ProjectFile {
        ProjectFile {
            format: PROJECT_FORMAT.to_string(),
            version: PROJECT_VERSION,
            deflection: self.deflection,
            features: self.features.clone(),
            feature_ids: self.feature_ids.clone(),
            feature_names: self.feature_names.clone(),
            next_feature_id: self.next_feature_id,
            parameters: self.parameters.clone(),
            bindings: self.bindings.clone(),
        }
    }

    pub fn save_project(&self, path: &Path) -> Result<ProjectInfo, String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("failed to create project directory: {err}"))?;
        }
        let mut text = serde_json::to_string_pretty(&self.to_project())
            .map_err(|err| format!("failed to encode project file: {err}"))?;
        text.push('\n');
        fs::write(path, text).map_err(|err| format!("failed to write project file: {err}"))?;
        let bytes = fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
        Ok(ProjectInfo {
            path: path.to_string_lossy().into_owned(),
            bytes,
            feature_count: self.features.len(),
        })
    }

    pub fn load_project(path: &Path, import_root: Option<&Path>) -> Result<Self, String> {
        let text = fs::read_to_string(path)
            .map_err(|err| format!("failed to read project file '{}': {err}", path.display()))?;
        let project: ProjectFile = serde_json::from_str(&text)
            .map_err(|err| format!("invalid project file '{}': {err}", path.display()))?;
        Self::from_project(project, import_root)
    }

    fn apply_state(
        &mut self,
        features: Vec<Feature>,
        feature_ids: Vec<String>,
        feature_names: Vec<Option<String>>,
        next_feature_id: u32,
        parameters: Vec<ParameterDef>,
        bindings: Vec<ParameterBinding>,
    ) -> Result<(), String> {
        let cached_base = match features.first() {
            Some(Feature::Import { .. }) => Some(self.base_shape.clone()),
            _ => None,
        };
        let parameter_values = evaluate_parameters(&parameters)?;
        let resolved_features =
            resolve_bound_features(&features, &feature_ids, &bindings, &parameter_values)?;
        let replayed = Self::replay(
            &resolved_features,
            self.deflection,
            None,
            cached_base.as_ref(),
        )?;
        self.features = features;
        self.resolved_features = resolved_features;
        self.feature_ids = feature_ids;
        self.feature_names = feature_names;
        self.next_feature_id = next_feature_id;
        self.parameters = parameters;
        self.bindings = bindings;
        self.parameter_values = parameter_values;
        self.base_shape = replayed.base_shape;
        self.shape = replayed.shape;
        self.spec = replayed.spec;
        self.meta = replayed.meta;
        Ok(())
    }

    fn replace_features(&mut self, features: Vec<Feature>) -> Result<(), String> {
        let (feature_ids, feature_names, next_feature_id) = extend_feature_metadata(
            features.len(),
            &self.feature_ids,
            &self.feature_names,
            self.next_feature_id,
        );
        let parameters = self.parameters.clone();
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

    pub fn spec(&self) -> &CadSpec {
        &self.spec
    }

    pub fn meta(&self) -> &BuildMeta {
        &self.meta
    }

    pub fn shape(&self) -> &TopoShape {
        &self.shape
    }

    pub fn parameters(&self) -> &[ParameterDef] {
        &self.parameters
    }

    pub fn bindings(&self) -> &[ParameterBinding] {
        &self.bindings
    }

    pub fn parameter_values(&self) -> &BTreeMap<String, f64> {
        &self.parameter_values
    }

    pub fn parameter_infos(&self) -> Vec<ParameterInfo> {
        parameter_infos(&self.parameters, &self.parameter_values)
    }

    pub fn resolved_features(&self) -> &[Feature] {
        &self.resolved_features
    }
}
