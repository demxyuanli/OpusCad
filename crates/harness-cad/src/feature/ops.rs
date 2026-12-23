//! Transform construction and parameter validation helpers for features.

use occt_core::gp::{GpAx1, GpAx2, GpAx3, GpDir, GpPln, GpPnt, GpTrsf, GpVec};

use super::{LocalFrame, LoftSection, MirrorPlane, Plane, RevolveAxis};
use crate::sketch::{
    sketch_entities_to_path, sketch_entities_to_profile, solve_sketch_profile, validate_constraints,
    SketchConstraint, SketchEntity,
};

pub(crate) const MIN_PROFILE_POINTS: usize = 3;
pub(crate) const MAX_PROFILE_POINTS: usize = 256;
pub(crate) const MAX_PROFILE_HOLES: usize = 16;
pub(crate) const MAX_LOFT_SECTIONS: usize = 32;
pub(crate) const MIN_PATH_POINTS: usize = 2;
pub(crate) const MAX_PATH_POINTS: usize = 64;
const MAX_TOTAL_PROFILE_POINTS: usize = 1024;
const PROFILE_EPS: f64 = 1e-9;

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

/// Normalize a closed 2D sketch polygon by dropping a repeated closing point
/// and validate that it is finite, non-degenerate, and within size limits.
pub(crate) fn normalize_sketch_profile(raw: &[[f64; 2]]) -> Result<Vec<[f64; 2]>, String> {
    for (index, point) in raw.iter().enumerate() {
        if !point[0].is_finite() || !point[1].is_finite() {
            return Err(format!(
                "profile point {index} must have finite coordinates"
            ));
        }
    }
    let mut points = raw.to_vec();
    if points.len() >= 4 {
        let first = points[0];
        let last = *points.last().unwrap_or(&first);
        if (first[0] - last[0]).abs() <= 1e-9 && (first[1] - last[1]).abs() <= 1e-9 {
            points.pop();
        }
    }
    if points.len() < MIN_PROFILE_POINTS {
        return Err(format!(
            "sketch profile needs at least {MIN_PROFILE_POINTS} distinct points, got {}",
            points.len()
        ));
    }
    if points.len() > MAX_PROFILE_POINTS {
        return Err(format!(
            "sketch profile supports at most {MAX_PROFILE_POINTS} points, got {}",
            points.len()
        ));
    }
    for index in 0..points.len() {
        let next = (index + 1) % points.len();
        let dx = points[next][0] - points[index][0];
        let dy = points[next][1] - points[index][1];
        if (dx * dx + dy * dy).sqrt() <= 1e-9 {
            return Err(format!(
                "sketch profile has coincident consecutive points ({index}, {next})"
            ));
        }
    }
    let mut twice_area = 0.0;
    for index in 0..points.len() {
        let next = (index + 1) % points.len();
        twice_area += points[index][0] * points[next][1] - points[next][0] * points[index][1];
    }
    if twice_area.abs() * 0.5 <= 1e-9 {
        return Err("sketch profile must enclose a non-zero area".to_string());
    }
    Ok(points)
}

fn point_relation_to_polygon(point: [f64; 2], polygon: &[[f64; 2]]) -> u8 {
    let mut inside = false;
    for index in 0..polygon.len() {
        let a = polygon[index];
        let b = polygon[(index + 1) % polygon.len()];
        let cross = (b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0]);
        let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let dot = (point[0] - a[0]) * (b[0] - a[0]) + (point[1] - a[1]) * (b[1] - a[1]);
        if cross.abs() <= PROFILE_EPS * length.max(1.0)
            && dot >= -PROFILE_EPS
            && dot <= length * length + PROFILE_EPS
        {
            return 2;
        }
        let crosses = (a[1] > point[1]) != (b[1] > point[1]);
        if crosses {
            let x = a[0] + (point[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if point[0] < x {
                inside = !inside;
            }
        }
    }
    if inside {
        1
    } else {
        0
    }
}

fn polygon_probes(polygon: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut probes = Vec::with_capacity(polygon.len() * 2);
    for index in 0..polygon.len() {
        let a = polygon[index];
        let b = polygon[(index + 1) % polygon.len()];
        probes.push(a);
        probes.push([(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]);
    }
    probes
}

/// Normalize hole loops and verify that each lies strictly inside the outer
/// profile and does not overlap another hole loop.
pub(crate) fn normalize_sketch_holes(
    outer: &[[f64; 2]],
    raw_holes: &[Vec<[f64; 2]>],
) -> Result<Vec<Vec<[f64; 2]>>, String> {
    if raw_holes.len() > MAX_PROFILE_HOLES {
        return Err(format!(
            "sketch profile supports at most {MAX_PROFILE_HOLES} holes, got {}",
            raw_holes.len()
        ));
    }
    let mut holes: Vec<Vec<[f64; 2]>> = Vec::with_capacity(raw_holes.len());
    let mut total_points = outer.len();
    for (index, raw) in raw_holes.iter().enumerate() {
        let hole = normalize_sketch_profile(raw).map_err(|err| format!("hole {index}: {err}"))?;
        total_points += hole.len();
        for probe in polygon_probes(&hole) {
            if point_relation_to_polygon(probe, outer) != 1 {
                return Err(format!(
                    "hole {index} must lie strictly inside the outer profile"
                ));
            }
        }
        for (previous_index, previous) in holes.iter().enumerate() {
            for probe in polygon_probes(&hole) {
                if point_relation_to_polygon(probe, previous) != 0 {
                    return Err(format!(
                        "holes {previous_index} and {index} overlap or touch"
                    ));
                }
            }
            for probe in polygon_probes(previous) {
                if point_relation_to_polygon(probe, &hole) != 0 {
                    return Err(format!(
                        "holes {previous_index} and {index} overlap or touch"
                    ));
                }
            }
        }
        holes.push(hole);
    }
    if total_points > MAX_TOTAL_PROFILE_POINTS {
        return Err(format!(
            "sketch profile supports at most {MAX_TOTAL_PROFILE_POINTS} total points including holes, got {total_points}"
        ));
    }
    Ok(holes)
}

pub(crate) fn validate_extrude(height: f64) -> Result<(), String> {
    if !height.is_finite() || height == 0.0 {
        return Err(format!(
            "extrude height must be a non-zero finite value, got {height}"
        ));
    }
    Ok(())
}

/// Normalize a closed outer profile, solve its constraints, and normalize the
/// solved result again so degenerate or collapsed solutions are rejected.
pub(crate) fn normalize_constrained_profile(
    raw: &[[f64; 2]],
    constraints: &[SketchConstraint],
) -> Result<Vec<[f64; 2]>, String> {
    let normalized = normalize_sketch_profile(raw)?;
    if constraints.is_empty() {
        return Ok(normalized);
    }
    validate_constraints(normalized.len(), constraints)?;
    let solved = solve_sketch_profile(&normalized, constraints)?;
    normalize_sketch_profile(&solved)
}

/// Resolve entity-defined sketch loops (or raw profile points) and solve
/// constraints on the resolved loop.
pub(crate) fn resolve_sketch_profile(
    raw: &[[f64; 2]],
    constraints: &[SketchConstraint],
    entities: &[SketchEntity],
) -> Result<Vec<[f64; 2]>, String> {
    if entities.is_empty() {
        return normalize_constrained_profile(raw, constraints);
    }
    let resolved = sketch_entities_to_profile(entities)?;
    normalize_constrained_profile(&resolved, constraints)
}

pub(crate) fn resolve_sketch_holes(
    outer: &[[f64; 2]],
    raw_holes: &[Vec<[f64; 2]>],
    hole_entities: &[Vec<SketchEntity>],
) -> Result<Vec<Vec<[f64; 2]>>, String> {
    if hole_entities.is_empty() {
        return normalize_sketch_holes(outer, raw_holes);
    }
    let mut loops = Vec::with_capacity(hole_entities.len());
    for (index, entities) in hole_entities.iter().enumerate() {
        let resolved = sketch_entities_to_profile(entities)
            .map_err(|err| format!("hole entity loop {}: {err}", index + 1))?;
        loops.push(resolved);
    }
    normalize_sketch_holes(outer, &loops)
}

pub(crate) fn resolve_sketch_path(
    raw: &[[f64; 2]],
    path_entities: &[SketchEntity],
) -> Result<Vec<[f64; 2]>, String> {
    if path_entities.is_empty() {
        return normalize_sketch_path(raw);
    }
    let resolved = sketch_entities_to_path(path_entities)?;
    normalize_sketch_path(&resolved)
}

pub(crate) fn normalize_sketch_path(raw: &[[f64; 2]]) -> Result<Vec<[f64; 2]>, String> {
    if raw.len() < MIN_PATH_POINTS {
        return Err(format!(
            "sketch path needs at least {MIN_PATH_POINTS} points, got {}",
            raw.len()
        ));
    }
    if raw.len() > MAX_PATH_POINTS {
        return Err(format!(
            "sketch path supports at most {MAX_PATH_POINTS} points, got {}",
            raw.len()
        ));
    }
    for (index, point) in raw.iter().enumerate() {
        if !point[0].is_finite() || !point[1].is_finite() {
            return Err(format!("path point {index} must have finite coordinates"));
        }
    }
    for index in 0..raw.len() - 1 {
        let dx = raw[index + 1][0] - raw[index][0];
        let dy = raw[index + 1][1] - raw[index][1];
        if (dx * dx + dy * dy).sqrt() <= PROFILE_EPS {
            return Err(format!(
                "sketch path has coincident consecutive points ({index}, {})",
                index + 1
            ));
        }
    }
    let first = raw[0];
    let last = *raw.last().unwrap_or(&first);
    if (first[0] - last[0]).abs() <= PROFILE_EPS && (first[1] - last[1]).abs() <= PROFILE_EPS {
        return Err("sketch path must be an open polyline; first and last points coincide".to_string());
    }
    Ok(raw.to_vec())
}

fn signed_area(points: &[[f64; 2]]) -> f64 {
    let mut twice_area = 0.0;
    for index in 0..points.len() {
        let next = (index + 1) % points.len();
        twice_area += points[index][0] * points[next][1] - points[next][0] * points[index][1];
    }
    twice_area * 0.5
}

pub(crate) fn normalize_loft_sections(
    raw_sections: &[LoftSection],
) -> Result<Vec<LoftSection>, String> {
    if raw_sections.len() < 2 {
        return Err(format!(
            "loft needs at least 2 sketch sections, got {}",
            raw_sections.len()
        ));
    }
    if raw_sections.len() > MAX_LOFT_SECTIONS {
        return Err(format!(
            "loft supports at most {MAX_LOFT_SECTIONS} sketch sections, got {}",
            raw_sections.len()
        ));
    }
    let mut sections: Vec<LoftSection> = Vec::with_capacity(raw_sections.len());
    let mut reference_points: Option<usize> = None;
    let mut reference_orientation: Option<bool> = None;
    let mut reference_holes: Option<usize> = None;
    let mut hole_point_counts: Vec<usize> = Vec::new();
    for (index, section) in raw_sections.iter().enumerate() {
        if !section.offset.is_finite() {
            return Err(format!(
                "loft section {} offset must be a finite number",
                index + 1
            ));
        }
        if let Some(previous) = sections.last() {
            if section.offset <= previous.offset {
                return Err(format!(
                    "loft section offsets must be strictly increasing; section {} offset {} must be greater than {}",
                    index + 1,
                    section.offset,
                    previous.offset
                ));
            }
        }
        let profile = normalize_sketch_profile(&section.profile)
            .map_err(|err| format!("section {}: {err}", index + 1))?;
        let area = signed_area(&profile);
        let positive = area > 0.0;
        match reference_points {
            None => {
                reference_points = Some(profile.len());
                reference_orientation = Some(positive);
            }
            Some(count) => {
                if profile.len() != count {
                    return Err(format!(
                        "loft section {} has {} profile points, expected {count} to match section 1",
                        index + 1,
                        profile.len()
                    ));
                }
                if reference_orientation != Some(positive) {
                    return Err(format!(
                        "loft section {} profile orientation does not match section 1; keep all section loops in the same winding direction",
                        index + 1
                    ));
                }
            }
        }
        let holes = normalize_sketch_holes(&profile, &section.holes)
            .map_err(|err| format!("section {}: {err}", index + 1))?;
        match reference_holes {
            None => {
                reference_holes = Some(holes.len());
                hole_point_counts = holes.iter().map(Vec::len).collect();
            }
            Some(count) => {
                if holes.len() != count {
                    return Err(format!(
                        "loft section {} has {} hole loop(s), expected {count} to match section 1",
                        index + 1,
                        holes.len()
                    ));
                }
                for (hole_index, hole) in holes.iter().enumerate() {
                    if hole.len() != hole_point_counts[hole_index] {
                        return Err(format!(
                            "loft section {} hole {} has {} points, expected {} to match section 1",
                            index + 1,
                            hole_index,
                            hole.len(),
                            hole_point_counts[hole_index]
                        ));
                    }
                }
            }
        }
        sections.push(LoftSection {
            offset: section.offset,
            profile,
            holes,
        });
    }
    Ok(sections)
}

pub(crate) fn validate_revolve(
    plane: Plane,
    profile: &[[f64; 2]],
    axis: RevolveAxis,
    angle_deg: f64,
) -> Result<(), String> {
    if !angle_deg.is_finite() || angle_deg <= 0.0 || angle_deg > 360.0 {
        return Err(format!(
            "revolve angle_deg must be in (0, 360], got {angle_deg}"
        ));
    }
    let (u_axis, v_axis) = plane.axes();
    if axis != u_axis && axis != v_axis {
        return Err(format!(
            "revolve axis {} must lie in the {} plane ({} or {})",
            axis.title(),
            plane.title(),
            u_axis.as_str(),
            v_axis.as_str()
        ));
    }
    // Perpendicular local coordinate to the revolution axis.
    let use_v = axis == u_axis;
    let mut positive = false;
    let mut negative = false;
    for point in profile {
        let coord = if use_v { point[1] } else { point[0] };
        if coord > 1e-9 {
            positive = true;
        }
        if coord < -1e-9 {
            negative = true;
        }
    }
    if positive && negative {
        return Err(format!(
            "revolve profile must lie on one side of the {} axis",
            axis.title()
        ));
    }
    Ok(())
}

/// Default local frame for an origin plane.
pub(crate) fn default_plane_frame(plane: Plane) -> LocalFrame {
    let (u_axis, v_axis) = plane.axes();
    LocalFrame {
        origin: [0.0, 0.0, 0.0],
        u_axis: u_axis.direction(),
        v_axis: v_axis.direction(),
    }
}

/// Resolve a sketch frame from an origin plane plus an optional local frame.
pub(crate) fn resolved_frame(
    plane: Plane,
    frame: Option<&LocalFrame>,
) -> Result<LocalFrame, String> {
    match frame {
        Some(frame) => frame.validated(),
        None => Ok(default_plane_frame(plane)),
    }
}

/// Build the OCCT plane frame for an origin plane and optional local frame.
pub(crate) fn sketch_plane_with_frame(
    plane: Plane,
    frame: Option<&LocalFrame>,
) -> Result<GpPln, String> {
    let resolved = resolved_frame(plane, frame)?;
    let normal = resolved.normal();
    let z_dir = GpDir::new(normal[0], normal[1], normal[2]).map_err(|err| {
        format!("invalid sketch plane {} normal: {err}", plane.title())
    })?;
    let x_dir = GpDir::new(
        resolved.u_axis[0],
        resolved.u_axis[1],
        resolved.u_axis[2],
    )
    .map_err(|err| format!("invalid sketch plane {} x axis: {err}", plane.title()))?;
    let origin = GpPnt::new(
        resolved.origin[0],
        resolved.origin[1],
        resolved.origin[2],
    );
    let ax3 = GpAx3::new(origin, z_dir, &x_dir)
        .map_err(|err| format!("failed to build {} sketch plane: {err}", plane.title()))?;
    Ok(GpPln::new(ax3))
}

/// Build the global revolution axis line through the kernel origin.
pub(crate) fn revolve_axis(axis: RevolveAxis) -> Result<GpAx1, String> {
    let [x, y, z] = axis.direction();
    let dir = GpDir::new(x, y, z)
        .map_err(|err| format!("invalid revolve axis {}: {err}", axis.title()))?;
    Ok(GpAx1::new(GpPnt::zero(), dir))
}

/// Build the revolution axis line in a sketch plane/local frame. The axis
/// passes through the frame origin and follows the matching in-plane local axis.
pub(crate) fn revolve_axis_with_frame(
    plane: Plane,
    frame: Option<&LocalFrame>,
    axis: RevolveAxis,
) -> Result<GpAx1, String> {
    let Some(frame) = frame else {
        return revolve_axis(axis);
    };
    let resolved = frame.validated()?;
    let (u_axis, v_axis) = plane.axes();
    let direction = if axis == u_axis {
        resolved.u_axis
    } else if axis == v_axis {
        resolved.v_axis
    } else {
        return Err(format!(
            "revolve axis {} must lie in the {} sketch plane",
            axis.title(),
            plane.title()
        ));
    };
    let dir = GpDir::new(direction[0], direction[1], direction[2])
        .map_err(|err| format!("invalid revolve axis {}: {err}", axis.title()))?;
    let origin = GpPnt::new(
        resolved.origin[0],
        resolved.origin[1],
        resolved.origin[2],
    );
    Ok(GpAx1::new(origin, dir))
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
