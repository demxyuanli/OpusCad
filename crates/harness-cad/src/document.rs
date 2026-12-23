//! Stateful B-Rep document built by replaying a parametric feature history.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use occt_topo::shape::TopoShape;

use crate::feature::{
    normalize_loft_sections, resolve_sketch_holes, resolve_sketch_path, resolve_sketch_profile,
    validate_extrude, validate_revolve, validate_wedge, BooleanOp, Feature, LocalFrame,
    LoftSection, Plane, ProjectFile, ProjectInfo, RevolveAxis, SketchConstraint, SketchEntity,
    LEGACY_PROJECT_FORMAT, MIN_PROJECT_VERSION, PROJECT_FORMAT, PROJECT_VERSION,
};
use crate::feature::ImportCacheMetadata;
use crate::io::{
    deserialize_shape_brep, serialize_shape_brep, sha256_file_hex, sha256_hex, ImportFormat,
    ImportedShape,
};
use crate::model::BuildMeta;
use crate::parameters::{
    evaluate_parameters, parameter_infos, resolve_bound_features, ParameterBinding, ParameterDef,
    ParameterInfo,
};
use crate::spec::CadSpec;
use crate::unit::Unit;

mod ops;
mod parameters;
mod replay;
mod support;
mod units;

use support::{extend_feature_metadata, format_feature_id, normalize_feature_metadata};

use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DOCUMENT_SERIAL: AtomicU64 = AtomicU64::new(1);

fn next_document_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let serial = NEXT_DOCUMENT_SERIAL.fetch_add(1, Ordering::Relaxed);
    format!("doc-{nanos:x}-{serial:x}")
}

/// Active B-Rep document: a replayable feature program plus its derived shape and metadata.
#[derive(Clone, Debug)]
pub struct CadDocument {
    document_id: String,
    revision_id: u64,
    unit: Unit,
    unit_migration: Option<String>,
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
    import_source: Option<ImportCacheMetadata>,
    shape: TopoShape,
    spec: CadSpec,
    meta: BuildMeta,
    cached_build: Option<crate::model::CadBuild>,
}

impl CadDocument {
    pub fn document_id(&self) -> &str {
        &self.document_id
    }

    pub fn revision_id(&self) -> u64 {
        self.revision_id
    }

    pub fn unit(&self) -> Unit {
        self.unit
    }

    /// Records the default-unit migration applied when loading a v1-v5 project.
    pub fn unit_migration_source(&self) -> Option<&str> {
        self.unit_migration.as_deref()
    }

    /// Bump the revision for a pending mutation; callers commit only after
    /// verification and viewport presentation succeed.
    pub fn prepare_revision(&mut self) -> u64 {
        self.revision_id = self.revision_id.saturating_add(1);
        self.revision_id
    }

    /// Restore a persisted identity when loading a workspace or checkpoint.
    pub fn set_identity(&mut self, document_id: Option<String>, revision_id: u64) {
        if let Some(id) = document_id {
            if !id.trim().is_empty() {
                self.document_id = id;
            }
        }
        self.revision_id = revision_id;
        if let Some(build) = self.cached_build.as_mut() {
            build.document_id = self.document_id.clone();
            build.revision_id = revision_id;
        }
    }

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
        Self::from_features_in_unit(
            features,
            deflection,
            import_root,
            cached_import_shape,
            feature_ids,
            feature_names,
            next_feature_id,
            parameters,
            bindings,
            Unit::Millimeter,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn from_features_in_unit(
        features: Vec<Feature>,
        deflection: f64,
        import_root: Option<&Path>,
        cached_import_shape: Option<TopoShape>,
        feature_ids: Vec<String>,
        feature_names: Vec<Option<String>>,
        next_feature_id: u32,
        parameters: Vec<ParameterDef>,
        bindings: Vec<ParameterBinding>,
        unit: Unit,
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
            unit,
        )?;
        Ok(Self {
            document_id: next_document_id(),
            revision_id: 0,
            unit,
            unit_migration: None,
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
            import_source: None,
            shape: replayed.shape,
            spec: replayed.spec,
            meta: replayed.meta,
            cached_build: None,
        })
    }

    pub fn from_worker_import(
        result: &crate::worker::WorkerImportResult,
        stored_path: Option<String>,
        format: Option<ImportFormat>,
    ) -> Result<Self, String> {
        let shape = deserialize_shape_brep(&result.brep)?;
        let unit = result.unit;
        let format_text = format
            .map(|value| value.as_str().to_string())
            .or_else(|| result.format.clone());
        let source_metadata = ImportCacheMetadata {
            source_path: stored_path.clone(),
            source_bytes: result.source_bytes,
            source_sha256: result.source_sha256.clone(),
            format: format_text.clone(),
            cache_version: 1,
            cached_brep: None,
            cached_brep_sha256: None,
        };
        let feature = Feature::Import {
            label: result.label.clone(),
            source: result.source.clone(),
            kind: result.kind.clone(),
            title: result.title.clone(),
            path: stored_path,
            format: format_text,
        };
        let mut document = Self::from_features_in_unit(
            vec![feature],
            result.deflection,
            None,
            Some(shape.clone()),
            Vec::new(),
            Vec::new(),
            0,
            Vec::new(),
            Vec::new(),
            unit,
        )?;
        document.import_source = Some(source_metadata);
        let mut build = result.to_build_with_shape(shape);
        build.document_id = document.document_id.clone();
        build.revision_id = document.revision_id;
        build.unit = document.unit;
        document.cached_build = Some(build);
        Ok(document)
    }

    pub fn from_spec_with_unit(spec: CadSpec, unit: Unit) -> Result<Self, String> {
        let features = vec![Feature::Primitive { spec }];
        Self::from_features_in_unit(
            features,
            spec.deflection,
            None,
            None,
            Vec::new(),
            Vec::new(),
            0,
            Vec::new(),
            Vec::new(),
            unit,
        )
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
        Self::from_extrude_sketch(
            plane,
            profile,
            holes,
            constraints,
            Vec::new(),
            Vec::new(),
            None,
            operation,
            height,
            deflection,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn from_extrude_sketch(
        plane: Plane,
        profile: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        constraints: Vec<SketchConstraint>,
        entities: Vec<SketchEntity>,
        hole_entities: Vec<Vec<SketchEntity>>,
        frame: Option<LocalFrame>,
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
        if let Some(frame) = &frame {
            frame.validated()?;
        }
        let profile = resolve_sketch_profile(&profile, &constraints, &entities)?;
        let holes = resolve_sketch_holes(&profile, &holes, &hole_entities)?;
        validate_extrude(height)?;
        let features = vec![Feature::Extrude {
            plane,
            profile,
            holes,
            constraints,
            entities,
            hole_entities,
            frame,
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
        Self::from_revolve_sketch(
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
            deflection,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn from_revolve_sketch(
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
        deflection: f64,
    ) -> Result<Self, String> {
        if operation != BooleanOp::Fuse {
            return Err(format!(
                "revolve {} requires an active model; only fuse is allowed as the first feature",
                operation.as_str()
            ));
        }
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
        let features = vec![Feature::Revolve {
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
        Self::from_loft_framed(plane, sections, None, operation, ruled, deflection)
    }

    pub fn from_loft_framed(
        plane: Plane,
        sections: Vec<LoftSection>,
        frame: Option<LocalFrame>,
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
        if let Some(frame) = &frame {
            frame.validated()?;
        }
        let sections = normalize_loft_sections(&sections)?;
        let features = vec![Feature::Loft {
            plane,
            sections,
            frame,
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
        Self::from_path_sweep_sketch(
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
            deflection,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn from_path_sweep_sketch(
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
        deflection: f64,
    ) -> Result<Self, String> {
        if operation != BooleanOp::Fuse {
            return Err(format!(
                "path_sweep {} requires an active model; only fuse is allowed as the first feature",
                operation.as_str()
            ));
        }
        if let Some(frame) = &frame {
            frame.validated()?;
        }
        let profile = resolve_sketch_profile(&profile, &constraints, &entities)?;
        let holes = resolve_sketch_holes(&profile, &holes, &hole_entities)?;
        let path = resolve_sketch_path(&path, &path_entities)?;
        let features = vec![Feature::PathSweep {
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
        Self::from_import_in_unit(imported, deflection, stored_path, format, Unit::Millimeter)
    }

    pub fn from_import_in_unit(
        imported: ImportedShape,
        deflection: f64,
        stored_path: Option<String>,
        format: Option<ImportFormat>,
        unit: Unit,
    ) -> Result<Self, String> {
        let source_metadata = ImportCacheMetadata {
            source_path: stored_path.clone(),
            source_bytes: imported.source_bytes,
            source_sha256: imported.source_sha256,
            format: format.map(|value| value.as_str().to_string()),
            cache_version: 1,
            cached_brep: None,
            cached_brep_sha256: None,
        };
        let feature = Feature::Import {
            label: imported.label.clone(),
            source: imported.source.clone(),
            kind: imported.kind.clone(),
            title: imported.title.clone(),
            path: stored_path,
            format: format.map(|value| value.as_str().to_string()),
        };
        let mut document = Self::from_features_in_unit(
            vec![feature],
            deflection,
            None,
            Some(imported.shape),
            Vec::new(),
            Vec::new(),
            0,
            Vec::new(),
            Vec::new(),
            unit,
        )?;
        document.import_source = Some(source_metadata);
        Ok(document)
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
        let (unit, migration) = match project.unit {
            Some(unit) => (unit, None),
            None if project.version < 6 => (
                Unit::Millimeter,
                Some(format!("defaulted_to_mm_from_v{}", project.version)),
            ),
            None => {
                return Err(format!(
                    "project version {} requires an explicit 'unit' field ('mm' or 'inch')",
                    project.version
                ))
            }
        };
        let mut cached_shape: Option<TopoShape> = None;
        let mut import_source: Option<ImportCacheMetadata> = None;
        if let Some(cache) = project.import_cache.as_ref() {
            import_source = Some(cache.clone());
            if let Some(brep) = cache.cached_brep.as_deref() {
                if let Some(expected) = cache.cached_brep_sha256.as_deref() {
                    let actual = sha256_hex(brep.as_bytes());
                    if actual != expected {
                        return Err(
                            "import_cache_hash_mismatch: embedded import cache is corrupted"
                                .to_string(),
                        );
                    }
                }
            }
            let source_path = match project.features.first() {
                Some(Feature::Import { path, .. }) => path.as_deref(),
                _ => None,
            };
            let mut source_found = false;
            if let (Some(root), Some(relative)) = (import_root, source_path) {
                let resolved = root.join(relative);
                if resolved.is_file() {
                    source_found = true;
                    if !cache.source_sha256.is_empty() {
                        let actual = sha256_file_hex(&resolved)?;
                        if actual != cache.source_sha256 {
                            return Err(format!(
                                "import_source_hash_mismatch: '{}' changed since it was imported",
                                relative
                            ));
                        }
                    }
                }
            }
            if source_found && cache.cached_brep.is_some() {
                if let Some(brep) = cache.cached_brep.as_deref() {
                    cached_shape = Some(deserialize_shape_brep(brep)?);
                }
            } else if let Some(brep) = cache.cached_brep.as_deref() {
                cached_shape = Some(deserialize_shape_brep(brep)?);
            }
        }
        let mut document = Self::from_features_in_unit(
            project.features,
            project.deflection,
            import_root,
            cached_shape,
            project.feature_ids,
            project.feature_names,
            project.next_feature_id,
            project.parameters,
            project.bindings,
            unit,
        )?;
        document.import_source = import_source;
        document.unit_migration = migration;
        if let Some(revision_id) = project.revision_id {
            document.revision_id = revision_id;
        }
        Ok(document)
    }

    pub fn to_project(&self) -> ProjectFile {
        let import_cache = if matches!(self.features.first(), Some(Feature::Import { .. })) {
            let mut cache = self.import_source.clone().unwrap_or_default();
            cache.cache_version = 1;
            if let Some(Feature::Import {
                path, format, ..
            }) = self.features.first()
            {
                if cache.source_path.is_none() {
                    cache.source_path = path.clone();
                }
                if cache.format.is_none() {
                    cache.format = format.clone();
                }
            }
            let brep = serialize_shape_brep(&self.base_shape);
            cache.cached_brep_sha256 = Some(sha256_hex(brep.as_bytes()));
            cache.cached_brep = Some(brep);
            Some(cache)
        } else {
            None
        };
        ProjectFile {
            format: PROJECT_FORMAT.to_string(),
            version: PROJECT_VERSION,
            unit: Some(self.unit),
            revision_id: Some(self.revision_id),
            deflection: self.deflection,
            features: self.features.clone(),
            feature_ids: self.feature_ids.clone(),
            feature_names: self.feature_names.clone(),
            next_feature_id: self.next_feature_id,
            parameters: self.parameters.clone(),
            bindings: self.bindings.clone(),
            import_cache,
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
            self.unit,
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
        self.cached_build = None;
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
