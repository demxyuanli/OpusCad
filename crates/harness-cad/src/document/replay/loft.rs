//! Loft and path-sweep wire construction and section-loft replay helpers.

use occt_core::gp::{GpAx3, GpDir, GpPln, GpPnt, GpPnt2d};
use occt_topo::brep_builder_api::{make_polygon, make_wire_from_points2d};
use occt_topo::brep_offset_api_thru_sections::BRepOffsetApiThruSections;
use occt_topo::shape::{TopoShape, Wire};
use occt_topo::topo_tools::faces_of;

use crate::feature::{
    normalize_loft_sections, resolve_sketch_holes, resolve_sketch_path, resolve_sketch_profile,
    resolved_frame, LoftSection, LocalFrame, Plane, SketchConstraint, SketchEntity,
};

use super::super::support::feature_error;
use super::sketch::subtract_hole_solid;

const LOFT_TOL_3D: f64 = 1e-6;

pub(super) fn loft_solid_through_wires(
    position: usize,
    feature: &crate::feature::Feature,
    wires: &[Wire],
    ruled: bool,
    context: &str,
) -> Result<TopoShape, String> {
    let mut thru = BRepOffsetApiThruSections::new(true, ruled, LOFT_TOL_3D);
    for wire in wires {
        thru.add_wire(wire);
    }
    thru.build()
        .map_err(|err| feature_error(position, feature, &format!("{context} failed: {err}")))?;
    let shape = thru.shape().cloned().ok_or_else(|| {
        feature_error(position, feature, &format!("{context} produced no shape"))
    })?;
    if faces_of(&shape).is_empty() {
        return Err(feature_error(
            position,
            feature,
            &format!("{context} produced no faces"),
        ));
    }
    Ok(shape)
}

fn offset_plane_frame(
    plane: Plane,
    offset: f64,
    local_frame: Option<&LocalFrame>,
) -> Result<GpPln, String> {
    let resolved = resolved_frame(plane, local_frame)?;
    let normal = resolved.normal();
    let z_dir = GpDir::new(normal[0], normal[1], normal[2])
        .map_err(|err| format!("invalid sketch plane normal: {err}"))?;
    let x_dir = GpDir::new(
        resolved.u_axis[0],
        resolved.u_axis[1],
        resolved.u_axis[2],
    )
    .map_err(|err| format!("invalid sketch plane x axis: {err}"))?;
    let origin = GpPnt::new(
        resolved.origin[0] + normal[0] * offset,
        resolved.origin[1] + normal[1] * offset,
        resolved.origin[2] + normal[2] * offset,
    );
    let ax3 = GpAx3::new(origin, z_dir, &x_dir)
        .map_err(|err| format!("failed to build offset sketch plane: {err}"))?;
    Ok(GpPln::new(ax3))
}

fn loop_wire_on_plane(
    position: usize,
    feature: &crate::feature::Feature,
    plane: Plane,
    offset: f64,
    local_frame: Option<&LocalFrame>,
    profile: &[[f64; 2]],
    context: &str,
) -> Result<Wire, String> {
    let frame = offset_plane_frame(plane, offset, local_frame)
        .map_err(|err| feature_error(position, feature, &err))?;
    let points: Vec<GpPnt2d> = profile
        .iter()
        .map(|point| GpPnt2d::new(point[0], point[1]))
        .collect();
    make_wire_from_points2d(&frame, &points, true)
        .map_err(|err| feature_error(position, feature, &format!("{context} failed: {err}")))
}

fn build_loft_loop_wires(
    position: usize,
    feature: &crate::feature::Feature,
    plane: Plane,
    local_frame: Option<&LocalFrame>,
    sections: &[LoftSection],
    hole_index: Option<usize>,
) -> Result<Vec<Wire>, String> {
    let mut wires = Vec::with_capacity(sections.len());
    for (index, section) in sections.iter().enumerate() {
        let context = match hole_index {
            Some(hole) => format!("loft section {} hole {hole}", index + 1),
            None => format!("loft section {}", index + 1),
        };
        let profile = match hole_index {
            Some(hole) => section
                .holes
                .get(hole)
                .ok_or_else(|| feature_error(position, feature, "loft hole section is missing"))?,
            None => &section.profile,
        };
        wires.push(loop_wire_on_plane(
            position,
            feature,
            plane,
            section.offset,
            local_frame,
            profile,
            &context,
        )?);
    }
    Ok(wires)
}

pub(super) fn build_loft_shape(
    position: usize,
    feature: &crate::feature::Feature,
    plane: Plane,
    sections: &[LoftSection],
    local_frame: Option<&LocalFrame>,
    ruled: bool,
) -> Result<TopoShape, String> {
    let normalized = normalize_loft_sections(sections)
        .map_err(|err| feature_error(position, feature, &err))?;
    let wires = build_loft_loop_wires(
        position,
        feature,
        plane,
        local_frame,
        &normalized,
        None,
    )?;
    let mut shape = loft_solid_through_wires(position, feature, &wires, ruled, "loft")?;
    let hole_count = normalized
        .first()
        .map(|section| section.holes.len())
        .unwrap_or(0);
    for hole_index in 0..hole_count {
        let hole_wires = build_loft_loop_wires(
            position,
            feature,
            plane,
            local_frame,
            &normalized,
            Some(hole_index),
        )?;
        let hole_solid = loft_solid_through_wires(
            position,
            feature,
            &hole_wires,
            ruled,
            &format!("loft hole {hole_index}"),
        )?;
        shape = subtract_hole_solid(
            position,
            feature,
            shape,
            &hole_solid,
            &format!("loft hole {hole_index} cut"),
        )?;
    }
    Ok(shape)
}

fn plane_basis(plane: Plane) -> ([f64; 3], [f64; 3], [f64; 3]) {
    let (u_axis, v_axis) = plane.axes();
    (u_axis.direction(), v_axis.direction(), plane.normal())
}

fn frame_basis(plane: Plane, local_frame: Option<&LocalFrame>) -> Result<([f64; 3], [f64; 3], [f64; 3], [f64; 3]), String> {
    match local_frame {
        Some(frame) => {
            let resolved = frame.validated()?;
            Ok((
                resolved.u_axis,
                resolved.v_axis,
                resolved.normal(),
                resolved.origin,
            ))
        }
        None => {
            let (u_global, v_global, normal) = plane_basis(plane);
            Ok((u_global, v_global, normal, [0.0, 0.0, 0.0]))
        }
    }
}

fn normalize2(vector: [f64; 2]) -> Option<[f64; 2]> {
    let length = (vector[0] * vector[0] + vector[1] * vector[1]).sqrt();
    if !length.is_finite() || length <= 1e-12 {
        return None;
    }
    Some([vector[0] / length, vector[1] / length])
}

fn station_tangents(path: &[[f64; 2]], position: usize, feature: &crate::feature::Feature) -> Result<Vec<[f64; 2]>, String> {
    let mut segments: Vec<[f64; 2]> = Vec::with_capacity(path.len() - 1);
    for index in 0..path.len() - 1 {
        let dx = path[index + 1][0] - path[index][0];
        let dy = path[index + 1][1] - path[index][1];
        segments.push(normalize2([dx, dy]).ok_or_else(|| {
            feature_error(position, feature, "path segment direction is degenerate")
        })?);
    }
    let mut tangents = Vec::with_capacity(path.len());
    for index in 0..path.len() {
        let tangent = if index == 0 {
            segments[0]
        } else if index == path.len() - 1 {
            segments[segments.len() - 1]
        } else {
            let previous = segments[index - 1];
            let next = segments[index];
            let sum = [
                previous[0] + next[0],
                previous[1] + next[1],
            ];
            normalize2(sum).ok_or_else(|| {
                feature_error(
                    position,
                    feature,
                    &format!("sketch path doubles back at point {index}; sweep tangent is undefined"),
                )
            })?
        };
        tangents.push(tangent);
    }
    Ok(tangents)
}

fn build_path_station_wires(
    position: usize,
    feature: &crate::feature::Feature,
    plane: Plane,
    local_frame: Option<&LocalFrame>,
    path: &[[f64; 2]],
    tangents: &[[f64; 2]],
    profile: &[[f64; 2]],
    hole_index: Option<usize>,
    normalized_holes: &[Vec<[f64; 2]>],
) -> Result<Vec<Wire>, String> {
    let (u_global, v_global, normal, frame_origin) = frame_basis(plane, local_frame)
        .map_err(|err| feature_error(position, feature, &err))?;
    let profile = match hole_index {
        Some(index) => normalized_holes.get(index).ok_or_else(|| {
            feature_error(position, feature, "path sweep hole loop is missing")
        })?,
        None => profile,
    };
    let mut section_wires = Vec::with_capacity(path.len());
    for (station_index, station) in path.iter().enumerate() {
        let tangent = tangents[station_index];
        let left = [-tangent[1], tangent[0]];
        let b1 = [
            left[0] * u_global[0] + left[1] * v_global[0],
            left[0] * u_global[1] + left[1] * v_global[1],
            left[0] * u_global[2] + left[1] * v_global[2],
        ];
        let origin = [
            frame_origin[0] + station[0] * u_global[0] + station[1] * v_global[0],
            frame_origin[1] + station[0] * u_global[1] + station[1] * v_global[1],
            frame_origin[2] + station[0] * u_global[2] + station[1] * v_global[2],
        ];
        let mut points = Vec::with_capacity(profile.len());
        for point in profile {
            points.push(GpPnt::new(
                origin[0] + point[0] * b1[0] + point[1] * normal[0],
                origin[1] + point[0] * b1[1] + point[1] * normal[1],
                origin[2] + point[0] * b1[2] + point[1] * normal[2],
            ));
        }
        let polygon = make_polygon(&points).map_err(|err| {
            feature_error(
                position,
                feature,
                &format!("path sweep section {station_index} failed: {err}"),
            )
        })?;
        section_wires.push(polygon.wire);
    }
    Ok(section_wires)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_path_sweep_shape(
    position: usize,
    feature: &crate::feature::Feature,
    plane: Plane,
    profile: &[[f64; 2]],
    holes: &[Vec<[f64; 2]>],
    constraints: &[SketchConstraint],
    entities: &[SketchEntity],
    hole_entities: &[Vec<SketchEntity>],
    path_entities: &[SketchEntity],
    local_frame: Option<&LocalFrame>,
    path: &[[f64; 2]],
    ruled: bool,
) -> Result<TopoShape, String> {
    let normalized = resolve_sketch_profile(profile, constraints, entities)
        .map_err(|err| feature_error(position, feature, &err))?;
    let normalized_holes = resolve_sketch_holes(&normalized, holes, hole_entities)
        .map_err(|err| feature_error(position, feature, &err))?;
    let path = resolve_sketch_path(path, path_entities)
        .map_err(|err| feature_error(position, feature, &err))?;
    let tangents = station_tangents(&path, position, feature)?;
    let wires = build_path_station_wires(
        position,
        feature,
        plane,
        local_frame,
        &path,
        &tangents,
        &normalized,
        None,
        &normalized_holes,
    )?;
    let mut shape = loft_solid_through_wires(position, feature, &wires, ruled, "path sweep")?;
    for (hole_index, _) in normalized_holes.iter().enumerate() {
        let hole_wires = build_path_station_wires(
            position,
            feature,
            plane,
            local_frame,
            &path,
            &tangents,
            &normalized,
            Some(hole_index),
            &normalized_holes,
        )?;
        let hole_solid = loft_solid_through_wires(
            position,
            feature,
            &hole_wires,
            ruled,
            &format!("path sweep hole {hole_index}"),
        )?;
        shape = subtract_hole_solid(
            position,
            feature,
            shape,
            &hole_solid,
            &format!("path sweep hole {hole_index} cut"),
        )?;
    }
    Ok(shape)
}
