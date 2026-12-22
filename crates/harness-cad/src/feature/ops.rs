//! Transform construction and parameter validation helpers for features.

use occt_core::gp::{GpAx1, GpAx2, GpDir, GpPnt, GpTrsf, GpVec};

use super::MirrorPlane;

pub fn is_identity_transform(translate: &[f64; 3], rotate_deg: &[f64; 3]) -> bool {
    translate.iter().all(|value| *value == 0.0) && rotate_deg.iter().all(|value| *value == 0.0)
}

/// Validate parameters shared by fillet replay and feature edits.
pub(crate) fn validate_fillet(radius: f64, edges: &[usize]) -> Result<(), String> {
    if !radius.is_finite() || radius <= 0.0 {
        return Err(format!(
            "fillet radius must be a positive finite value, got {radius}"
        ));
    }
    if edges.is_empty() {
        return Err("fillet needs at least one edge index".to_string());
    }
    for (position, index) in edges.iter().enumerate() {
        if edges[..position].contains(index) {
            return Err(format!("fillet edge index {index} is duplicated"));
        }
    }
    Ok(())
}

pub(crate) fn validate_chamfer(distance: f64, edges: &[usize]) -> Result<(), String> {
    if !distance.is_finite() || distance <= 0.0 {
        return Err(format!(
            "chamfer distance must be a positive finite value, got {distance}"
        ));
    }
    validate_edge_indices("chamfer", edges)
}

pub(crate) fn validate_edge_indices(op: &str, edges: &[usize]) -> Result<(), String> {
    if edges.is_empty() {
        return Err(format!("{op} needs at least one edge index"));
    }
    for (position, index) in edges.iter().enumerate() {
        if edges[..position].contains(index) {
            return Err(format!("{op} edge index {index} is duplicated"));
        }
    }
    Ok(())
}

pub(crate) fn validate_shell(thickness: f64, opening_faces: &[usize]) -> Result<(), String> {
    if !thickness.is_finite() || thickness <= 0.0 {
        return Err(format!(
            "shell thickness must be a positive finite value, got {thickness}"
        ));
    }
    if opening_faces.is_empty() {
        return Err("shell needs at least one opening face index".to_string());
    }
    for (position, index) in opening_faces.iter().enumerate() {
        if opening_faces[..position].contains(index) {
            return Err(format!("shell opening face index {index} is duplicated"));
        }
    }
    Ok(())
}

pub(crate) fn validate_wedge(dx: f64, dy: f64, dz: f64, ltx: f64) -> Result<(), String> {
    for (name, value) in [("dx", dx), ("dy", dy), ("dz", dz)] {
        if !value.is_finite() || value <= 0.0 {
            return Err(format!(
                "wedge {name} must be a positive finite value, got {value}"
            ));
        }
    }
    if !ltx.is_finite() || ltx < 0.0 || ltx > dx {
        return Err(format!(
            "wedge ltx must be between 0 and dx ({dx}), got {ltx}"
        ));
    }
    Ok(())
}

pub(crate) fn validate_multi_transform(
    op: &str,
    count: u32,
    translate: &[f64; 3],
    rotate_deg: &[f64; 3],
) -> Result<(), String> {
    if count < 2 || count > 64 {
        return Err(format!("{op} count must be between 2 and 64, got {count}"));
    }
    if is_identity_transform(translate, rotate_deg) {
        return Err(format!(
            "{op} requires a non-zero step translate or rotate_deg"
        ));
    }
    build_transform(translate, rotate_deg)?;
    Ok(())
}

/// Build a transform that mirrors across the plane through the origin.
pub fn build_mirror_transform(plane: MirrorPlane) -> Result<GpTrsf, String> {
    let normal = plane.normal();
    let z_dir = GpDir::new(normal[0], normal[1], normal[2])
        .map_err(|err| format!("invalid mirror plane normal: {err}"))?;
    let ax2 = GpAx2::from_axis(GpPnt::zero(), z_dir);
    let mut trsf = GpTrsf::identity();
    trsf.set_mirror_ax2(&ax2);
    Ok(trsf)
}

/// Compose rotations about X then Y then Z followed by a translation.
pub fn build_transform(translate: &[f64; 3], rotate_deg: &[f64; 3]) -> Result<GpTrsf, String> {
    for value in translate.iter().chain(rotate_deg.iter()) {
        if !value.is_finite() {
            return Err("transform values must be finite numbers".to_string());
        }
    }
    let mut trsf = GpTrsf::identity();
    let axes: [(&str, [f64; 3], f64); 3] = [
        ("X", [1.0, 0.0, 0.0], rotate_deg[0]),
        ("Y", [0.0, 1.0, 0.0], rotate_deg[1]),
        ("Z", [0.0, 0.0, 1.0], rotate_deg[2]),
    ];
    for (name, direction, angle_deg) in axes {
        if angle_deg == 0.0 {
            continue;
        }
        let dir = GpDir::new(direction[0], direction[1], direction[2])
            .map_err(|err| format!("invalid rotation axis {name}: {err}"))?;
        let axis = GpAx1::new(GpPnt::zero(), dir);
        let mut rotation = GpTrsf::identity();
        rotation
            .set_rotation_ax1(&axis, angle_deg.to_radians())
            .map_err(|err| format!("failed to build rotation about {name}: {err}"))?;
        trsf.multiply(&rotation);
    }
    if translate.iter().any(|value| *value != 0.0) {
        trsf.set_translation_part(&GpVec::new(translate[0], translate[1], translate[2]));
    }
    Ok(trsf)
}
