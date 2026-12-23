//! Sketch extrude/revolve helpers for parametric document replay.

use occt_core::gp::{GpPnt2d, GpVec};
use occt_topo::bop_builder::{boolean, BoolOp};
use occt_topo::shape::TopoShape;
use occt_topo::topo_tools::faces_of;

use crate::feature::{
    normalize_constrained_profile, normalize_sketch_holes, revolve_axis, sketch_plane,
    validate_extrude, validate_revolve, BooleanOp, Feature, Plane, RevolveAxis,
};
use crate::sketch::SketchConstraint;

use super::super::support::{feature_error, fuse_copy, BOOL_TOL};

pub(super) fn extrude_profile_solid(
    position: usize,
    feature: &Feature,
    frame: &occt_core::gp::GpPln,
    plane: Plane,
    profile: &[[f64; 2]],
    height: f64,
    context: &str,
) -> Result<TopoShape, String> {
    let points: Vec<GpPnt2d> = profile
        .iter()
        .map(|point| GpPnt2d::new(point[0], point[1]))
        .collect();
    let normal = plane.normal();
    let displacement = GpVec::new(
        normal[0] * height,
        normal[1] * height,
        normal[2] * height,
    );
    let solid = occt_topo::brep_builder_api::make_prism_solid_from_profile2d(
        frame,
        &points,
        &displacement,
    )
    .map_err(|err| feature_error(position, feature, &format!("{context} failed: {err}")))?;
    let shape: TopoShape = solid.into();
    if faces_of(&shape).is_empty() {
        return Err(feature_error(
            position,
            feature,
            &format!("{context} produced no faces"),
        ));
    }
    Ok(shape)
}

pub(super) fn revolve_profile_solid(
    position: usize,
    feature: &Feature,
    frame: &occt_core::gp::GpPln,
    profile: &[[f64; 2]],
    line: &occt_core::gp::GpAx1,
    angle_deg: f64,
    context: &str,
) -> Result<TopoShape, String> {
    let points: Vec<GpPnt2d> = profile
        .iter()
        .map(|point| GpPnt2d::new(point[0], point[1]))
        .collect();
    let solid = occt_topo::brep_builder_api::make_revol_solid_from_profile2d(
        frame,
        &points,
        line,
        angle_deg.to_radians(),
    )
    .map_err(|err| feature_error(position, feature, &format!("{context} failed: {err}")))?;
    let shape: TopoShape = solid.into();
    if faces_of(&shape).is_empty() {
        return Err(feature_error(
            position,
            feature,
            &format!("{context} produced no faces"),
        ));
    }
    Ok(shape)
}

pub(super) fn subtract_hole_solid(
    position: usize,
    feature: &Feature,
    shape: TopoShape,
    hole_solid: &TopoShape,
    context: &str,
) -> Result<TopoShape, String> {
    let cut = boolean(&shape, hole_solid, BoolOp::Cut, BOOL_TOL)
        .map_err(|err| feature_error(position, feature, &format!("{context} failed: {err}")))?;
    if cut.faces.is_empty() {
        return Err(feature_error(
            position,
            feature,
            &format!("{context} produced no faces"),
        ));
    }
    Ok(cut.shape)
}

pub(super) fn build_extrude_shape(
    position: usize,
    feature: &Feature,
    plane: Plane,
    profile: &[[f64; 2]],
    holes: &[Vec<[f64; 2]>],
    constraints: &[SketchConstraint],
    height: f64,
) -> Result<TopoShape, String> {
    let normalized = normalize_constrained_profile(profile, constraints)
        .map_err(|err| feature_error(position, feature, &err))?;
    let normalized_holes = normalize_sketch_holes(&normalized, holes)
        .map_err(|err| feature_error(position, feature, &err))?;
    validate_extrude(height).map_err(|err| feature_error(position, feature, &err))?;
    let frame = sketch_plane(plane).map_err(|err| feature_error(position, feature, &err))?;
    let mut shape = extrude_profile_solid(
        position,
        feature,
        &frame,
        plane,
        &normalized,
        height,
        "extrude",
    )?;
    for (index, hole) in normalized_holes.iter().enumerate() {
        let hole_solid = extrude_profile_solid(
            position,
            feature,
            &frame,
            plane,
            hole,
            height,
            &format!("extrude hole {index}"),
        )?;
        shape = subtract_hole_solid(
            position,
            feature,
            shape,
            &hole_solid,
            &format!("extrude hole {index} cut"),
        )?;
    }
    Ok(shape)
}

pub(super) fn build_revolve_shape(
    position: usize,
    feature: &Feature,
    plane: Plane,
    profile: &[[f64; 2]],
    holes: &[Vec<[f64; 2]>],
    constraints: &[SketchConstraint],
    axis: RevolveAxis,
    angle_deg: f64,
) -> Result<TopoShape, String> {
    let normalized = normalize_constrained_profile(profile, constraints)
        .map_err(|err| feature_error(position, feature, &err))?;
    let normalized_holes = normalize_sketch_holes(&normalized, holes)
        .map_err(|err| feature_error(position, feature, &err))?;
    validate_revolve(plane, &normalized, axis, angle_deg)
        .map_err(|err| feature_error(position, feature, &err))?;
    for (index, hole) in normalized_holes.iter().enumerate() {
        validate_revolve(plane, hole, axis, angle_deg)
            .map_err(|err| feature_error(position, feature, &format!("hole {index}: {err}")))?;
    }
    let frame = sketch_plane(plane).map_err(|err| feature_error(position, feature, &err))?;
    let line = revolve_axis(axis).map_err(|err| feature_error(position, feature, &err))?;
    let mut shape = revolve_profile_solid(
        position,
        feature,
        &frame,
        &normalized,
        &line,
        angle_deg,
        "revolve",
    )?;
    for (index, hole) in normalized_holes.iter().enumerate() {
        let hole_solid = revolve_profile_solid(
            position,
            feature,
            &frame,
            hole,
            &line,
            angle_deg,
            &format!("revolve hole {index}"),
        )?;
        shape = subtract_hole_solid(
            position,
            feature,
            shape,
            &hole_solid,
            &format!("revolve hole {index} cut"),
        )?;
    }
    Ok(shape)
}

pub(super) fn apply_sketch_operation(
    position: usize,
    feature: &Feature,
    shape: &TopoShape,
    solid: &TopoShape,
    operation: BooleanOp,
    context: &str,
) -> Result<TopoShape, String> {
    if operation == BooleanOp::Fuse {
        return fuse_copy(shape, solid, &format!("{context} fuse"))
            .map_err(|err| feature_error(position, feature, &err));
    }
    let result = boolean(shape, solid, operation.to_occt(), BOOL_TOL).map_err(|err| {
        feature_error(
            position,
            feature,
            &format!("{context} {}: {err}", operation.as_str()),
        )
    })?;
    if result.faces.is_empty() {
        return Err(feature_error(
            position,
            feature,
            &format!(
                "{context} {} produced no faces; the sketch may not intersect the active model",
                operation.as_str()
            ),
        ));
    }
    Ok(result.shape)
}

pub(super) fn require_first_sketch_operation(
    position: usize,
    feature: &Feature,
    operation: BooleanOp,
    context: &str,
) -> Result<(), String> {
    if operation == BooleanOp::Fuse {
        return Ok(());
    }
    Err(feature_error(
        position,
        feature,
        &format!(
            "{context} {} requires an active model; only fuse is allowed as the first feature",
            operation.as_str()
        ),
    ))
}
