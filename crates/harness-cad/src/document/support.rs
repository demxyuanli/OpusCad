//! Shared helpers for feature metadata, replay errors, and fused copies.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use occt_topo::shape::TopoShape;

use crate::feature::Feature;

pub(super) const BOOL_TOL: f64 = 1e-6;

pub(super) fn format_feature_id(number: u32) -> String {
    format!("F-{:03}", number)
}

pub(super) fn normalize_feature_metadata(
    feature_count: usize,
    feature_ids: Vec<String>,
    feature_names: Vec<Option<String>>,
    next_feature_id: u32,
) -> (Vec<String>, Vec<Option<String>>, u32) {
    let mut ids = feature_ids;
    let mut names = feature_names;
    if ids.len() != feature_count || ids.iter().any(|id| id.trim().is_empty()) {
        ids = (1..=feature_count as u32)
            .map(format_feature_id)
            .collect();
    }
    let mut seen = BTreeSet::new();
    for id in &ids {
        if !seen.insert(id.clone()) {
            ids = (1..=feature_count as u32)
                .map(format_feature_id)
                .collect();
            break;
        }
    }
    names.truncate(feature_count);
    while names.len() < feature_count {
        names.push(None);
    }
    let derived_next = feature_count as u32 + 1;
    let next_id = if next_feature_id == 0 {
        derived_next
    } else {
        next_feature_id.max(derived_next)
    };
    (ids, names, next_id)
}

pub(super) fn extend_feature_metadata(
    feature_count: usize,
    current_ids: &[String],
    current_names: &[Option<String>],
    next_feature_id: u32,
) -> (Vec<String>, Vec<Option<String>>, u32) {
    let mut ids = current_ids.to_vec();
    let mut names = current_names.to_vec();
    let mut next_id = next_feature_id.max(1);
    while ids.len() < feature_count {
        ids.push(format_feature_id(next_id));
        next_id += 1;
        names.push(None);
    }
    ids.truncate(feature_count);
    names.truncate(feature_count);
    while names.len() < feature_count {
        names.push(None);
    }
    (ids, names, next_id)
}

pub(super) fn fuse_copy(
    shape: &TopoShape,
    copy: &TopoShape,
    context: &str,
) -> Result<TopoShape, String> {
    let fused = occt_topo::bop_builder::boolean(
        shape,
        copy,
        occt_topo::bop_builder::BoolOp::Fuse,
        BOOL_TOL,
    )
    .map_err(|err| format!("{context}: {err}"))?;
    if fused.faces.is_empty() {
        return Err(format!("{context}: fused shape has no faces"));
    }
    Ok(fused.shape)
}

pub(super) fn feature_error(index: usize, feature: &Feature, message: &str) -> String {
    format!("feature {index} ({}): {message}", feature.label())
}

pub(super) fn resolve_relative_import(base: &Path, relative: &str) -> Result<PathBuf, String> {
    let trimmed = relative.trim();
    if trimmed.is_empty() {
        return Err("import path is empty".to_string());
    }
    let path = Path::new(trimmed);
    if path.is_absolute()
        || path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(format!(
            "import path must stay relative to the sandbox root: {trimmed}"
        ));
    }
    let joined = base.join(path);
    if !joined.is_file() {
        return Err(format!("import file not found: {trimmed}"));
    }
    Ok(joined)
}
