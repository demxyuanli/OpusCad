//! Length rescaling of replayable features for explicit unit conversion.

use super::{Feature, LoftSection};
use crate::sketch::{SketchConstraint, SketchEntity};
use crate::spec::CadSpec;

pub(crate) fn rescale_vec3(values: &mut [f64; 3], factor: f64) {
    for value in values {
        *value *= factor;
    }
}

fn rescale_profile(points: &mut [[f64; 2]], factor: f64) {
    for point in points {
        point[0] *= factor;
        point[1] *= factor;
    }
}

fn rescale_holes(holes: &mut [Vec<[f64; 2]>], factor: f64) {
    for hole in holes {
        rescale_profile(hole, factor);
    }
}

fn rescale_constraints(constraints: &mut [SketchConstraint], factor: f64) {
    for constraint in constraints {
        match constraint {
            SketchConstraint::Length { value, .. } | SketchConstraint::Distance { value, .. } => {
                *value *= factor;
            }
            SketchConstraint::Parallel { .. }
            | SketchConstraint::Perpendicular { .. }
            | SketchConstraint::Tangent { .. }
            | SketchConstraint::Angle { .. } => {}
        }
    }
}

fn rescale_point2(point: &mut [f64; 2], factor: f64) {
    point[0] *= factor;
    point[1] *= factor;
}

fn rescale_entities(entities: &mut [SketchEntity], factor: f64) {
    for entity in entities {
        match entity {
            SketchEntity::Line { start, end } => {
                rescale_point2(start, factor);
                rescale_point2(end, factor);
            }
            SketchEntity::Arc { center, radius, .. }
            | SketchEntity::Circle { center, radius, .. } => {
                rescale_point2(center, factor);
                *radius *= factor;
            }
            SketchEntity::Spline { points, .. } => {
                for point in points {
                    rescale_point2(point, factor);
                }
            }
        }
    }
}

fn rescale_entity_loops(loops: &mut [Vec<SketchEntity>], factor: f64) {
    for loop_entities in loops {
        rescale_entities(loop_entities, factor);
    }
}

fn rescale_frame(frame: &mut Option<super::LocalFrame>, factor: f64) {
    if let Some(frame) = frame {
        rescale_vec3(&mut frame.origin, factor);
    }
}

fn rescale_sections(sections: &mut [LoftSection], factor: f64) {
    for section in sections {
        section.offset *= factor;
        rescale_profile(&mut section.profile, factor);
        rescale_holes(&mut section.holes, factor);
    }
}

pub(crate) fn rescale_spec(spec: &mut CadSpec, factor: f64) {
    spec.width *= factor;
    spec.depth *= factor;
    spec.height *= factor;
    spec.radius *= factor;
    spec.top_radius *= factor;
    spec.major_radius *= factor;
    spec.minor_radius *= factor;
    spec.hole_radius *= factor;
    spec.deflection *= factor;
}

pub(crate) fn rescale_feature(feature: &mut Feature, factor: f64) {
    match feature {
        Feature::Primitive { spec } => rescale_spec(spec, factor),
        Feature::Boolean { operand, .. } => {
            rescale_spec(&mut operand.spec, factor);
            rescale_vec3(&mut operand.translate, factor);
        }
        Feature::Transform { translate, .. } => rescale_vec3(translate, factor),
        Feature::Fillet { radius, .. } => *radius *= factor,
        Feature::Chamfer { distance, .. } => *distance *= factor,
        Feature::Shell { thickness, .. } => *thickness *= factor,
        Feature::Wedge { dx, dy, dz, ltx } => {
            *dx *= factor;
            *dy *= factor;
            *dz *= factor;
            *ltx *= factor;
        }
        Feature::Pattern { translate, .. } | Feature::Sweep { translate, .. } => {
            rescale_vec3(translate, factor);
        }
        Feature::Mirror { .. } => {}
        Feature::Extrude {
            profile,
            holes,
            constraints,
            entities,
            hole_entities,
            frame,
            height,
            ..
        } => {
            rescale_profile(profile, factor);
            rescale_holes(holes, factor);
            rescale_constraints(constraints, factor);
            rescale_entities(entities, factor);
            rescale_entity_loops(hole_entities, factor);
            rescale_frame(frame, factor);
            *height *= factor;
        }
        Feature::Revolve {
            profile,
            holes,
            constraints,
            entities,
            hole_entities,
            frame,
            ..
        } => {
            rescale_profile(profile, factor);
            rescale_holes(holes, factor);
            rescale_constraints(constraints, factor);
            rescale_entities(entities, factor);
            rescale_entity_loops(hole_entities, factor);
            rescale_frame(frame, factor);
        }
        Feature::Loft {
            sections, frame, ..
        } => {
            rescale_sections(sections, factor);
            rescale_frame(frame, factor);
        }
        Feature::PathSweep {
            profile,
            holes,
            constraints,
            entities,
            hole_entities,
            path_entities,
            frame,
            path,
            ..
        } => {
            rescale_profile(profile, factor);
            rescale_holes(holes, factor);
            rescale_constraints(constraints, factor);
            rescale_entities(entities, factor);
            rescale_entity_loops(hole_entities, factor);
            rescale_entities(path_entities, factor);
            rescale_frame(frame, factor);
            rescale_profile(path, factor);
        }
        Feature::Import { .. } => {}
    }
}
