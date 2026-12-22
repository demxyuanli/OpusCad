//! Stateful B-Rep document built by replaying a parametric feature history.

use std::fs;
use std::path::Path;

use occt_topo::shape::TopoShape;

use crate::feature::{
    validate_wedge, Feature, ProjectFile, ProjectInfo, MIN_PROJECT_VERSION, PROJECT_FORMAT,
    PROJECT_VERSION,
};
use crate::io::{ImportFormat, ImportedShape};
use crate::model::BuildMeta;
use crate::spec::CadSpec;

mod ops;
mod replay;
mod support;

use support::{
    extend_feature_metadata, format_feature_id, normalize_feature_metadata,
};

/// Active B-Rep document: a replayable feature program plus its derived shape and metadata.
#[derive(Clone, Debug)]
pub struct CadDocument {
    features: Vec<Feature>,
    feature_ids: Vec<String>,
    feature_names: Vec<Option<String>>,
    next_feature_id: u32,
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
    ) -> Result<Self, String> {
        let replayed = Self::replay(
            &features,
            deflection,
            import_root,
            cached_import_shape.as_ref(),
        )?;
        let (feature_ids, feature_names, next_feature_id) =
            normalize_feature_metadata(features.len(), feature_ids, feature_names, next_feature_id);
        Ok(Self {
            features,
            feature_ids,
            feature_names,
            next_feature_id,
            deflection,
            base_shape: replayed.base_shape,
            shape: replayed.shape,
            spec: replayed.spec,
            meta: replayed.meta,
        })
    }

    pub fn from_spec(spec: CadSpec) -> Result<Self, String> {
        let features = vec![Feature::Primitive { spec }];
        Self::from_features(features, spec.deflection, None, None, Vec::new(), Vec::new(), 0)
    }

    /// Build a document whose first feature is a right-angular wedge.
    pub fn from_wedge(dx: f64, dy: f64, dz: f64, ltx: f64, deflection: f64) -> Result<Self, String> {
        validate_wedge(dx, dy, dz, ltx)?;
        let features = vec![Feature::Wedge { dx, dy, dz, ltx }];
        Self::from_features(features, deflection, None, None, Vec::new(), Vec::new(), 0)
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
        )
    }

    pub fn from_project(project: ProjectFile, import_root: Option<&Path>) -> Result<Self, String> {
        if project.format != PROJECT_FORMAT {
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

    fn replace_features(&mut self, features: Vec<Feature>) -> Result<(), String> {
        let cached_base = match features.first() {
            Some(Feature::Import { .. }) => Some(self.base_shape.clone()),
            _ => None,
        };
        let replayed = Self::replay(&features, self.deflection, None, cached_base.as_ref())?;
        let (feature_ids, feature_names, next_feature_id) = extend_feature_metadata(
            features.len(),
            &self.feature_ids,
            &self.feature_names,
            self.next_feature_id,
        );
        self.features = features;
        self.feature_ids = feature_ids;
        self.feature_names = feature_names;
        self.next_feature_id = next_feature_id;
        self.base_shape = replayed.base_shape;
        self.shape = replayed.shape;
        self.spec = replayed.spec;
        self.meta = replayed.meta;
        Ok(())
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

}
