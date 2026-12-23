//! Editable feature parameter patches applied without replaying history.

use super::{
    build_transform, is_identity_transform, normalize_loft_sections, resolve_sketch_holes,
    resolve_sketch_path, resolve_sketch_profile, validate_chamfer, validate_extrude,
    validate_fillet, validate_multi_transform, validate_revolve, validate_shell, validate_wedge,
    Feature, FeatureEdit,
};
use crate::spec::CadSpec;

impl Feature {
    pub fn apply_edit(&mut self, edit: &FeatureEdit) -> Result<(), String> {
        match self {
            Self::Primitive { spec } => {
                const ALLOWED: [&str; 10] = [
                    "name", "width", "depth", "height", "radius", "top_radius",
                    "major_radius", "minor_radius", "hole_radius", "deflection",
                ];
                reject_disallowed(edit, "primitive", &ALLOWED)?;
                let mut provided = false;
                assign_spec_edit(spec, edit, &mut provided)?;
                if !provided {
                    return Err("no editable parameters were provided".to_string());
                }
                spec.validate()?;
            }
            Self::Boolean { operation, operand } => {
                const ALLOWED: [&str; 13] = [
                    "name", "operation", "operand_kind", "width", "depth", "height",
                    "radius", "top_radius", "major_radius", "minor_radius", "hole_radius",
                    "translate", "rotate_deg",
                ];
                reject_disallowed(edit, "boolean", &ALLOWED)?;
                let mut provided = false;
                if let Some(op) = edit.operation {
                    *operation = op;
                    provided = true;
                }
                if let Some(kind) = edit.operand_kind {
                    if operand.spec.kind != kind {
                        let mut replacement = CadSpec::for_kind(kind);
                        replacement.deflection = operand.spec.deflection;
                        operand.spec = replacement;
                    }
                    provided = true;
                }
                assign_spec_edit(&mut operand.spec, edit, &mut provided)?;
                if let Some(translate) = edit.translate {
                    for value in translate {
                        if !value.is_finite() {
                            return Err("translate values must be finite numbers".to_string());
                        }
                    }
                    operand.translate = translate;
                    provided = true;
                }
                if let Some(rotate_deg) = edit.rotate_deg {
                    for value in rotate_deg {
                        if !value.is_finite() {
                            return Err("rotate_deg values must be finite numbers".to_string());
                        }
                    }
                    operand.rotate_deg = rotate_deg;
                    provided = true;
                }
                if !provided {
                    return Err("no editable parameters were provided".to_string());
                }
                operand.spec.validate()?;
                build_transform(&operand.translate, &operand.rotate_deg)?;
            }
            Self::Transform {
                translate,
                rotate_deg,
            } => {
                const ALLOWED: [&str; 3] = ["name", "translate", "rotate_deg"];
                reject_disallowed(edit, "transform", &ALLOWED)?;
                let mut provided = false;
                if let Some(next) = edit.translate {
                    for value in next {
                        if !value.is_finite() {
                            return Err("translate values must be finite numbers".to_string());
                        }
                    }
                    *translate = next;
                    provided = true;
                }
                if let Some(next) = edit.rotate_deg {
                    for value in next {
                        if !value.is_finite() {
                            return Err("rotate_deg values must be finite numbers".to_string());
                        }
                    }
                    *rotate_deg = next;
                    provided = true;
                }
                if !provided {
                    return Err("transform features accept translate or rotate_deg".to_string());
                }
                if is_identity_transform(translate, rotate_deg) {
                    return Err("transform requires a non-zero translate or rotate_deg".to_string());
                }
                build_transform(translate, rotate_deg)?;
            }
            Self::Fillet { radius, edges } => {
                const ALLOWED: [&str; 3] = ["name", "radius", "edges"];
                reject_disallowed(edit, "fillet", &ALLOWED)?;
                let mut provided = false;
                if let Some(next) = edit.radius {
                    if !next.is_finite() || next <= 0.0 {
                        return Err(format!(
                            "fillet radius must be a positive finite value, got {next}"
                        ));
                    }
                    *radius = next;
                    provided = true;
                }
                if let Some(next) = &edit.edges {
                    validate_fillet(*radius, next)?;
                    *edges = next.clone();
                    provided = true;
                }
                if !provided {
                    return Err("no editable parameters were provided".to_string());
                }
                validate_fillet(*radius, edges)?;
            }
            Self::Chamfer { distance, edges } => {
                const ALLOWED: [&str; 3] = ["name", "distance", "edges"];
                reject_disallowed(edit, "chamfer", &ALLOWED)?;
                let mut provided = false;
                if let Some(next) = edit.distance {
                    *distance = next;
                    provided = true;
                }
                if let Some(next) = &edit.edges {
                    *edges = next.clone();
                    provided = true;
                }
                if !provided {
                    return Err("no editable parameters were provided".to_string());
                }
                validate_chamfer(*distance, edges)?;
            }
            Self::Shell {
                thickness,
                opening_faces,
            } => {
                const ALLOWED: [&str; 3] = ["name", "thickness", "opening_faces"];
                reject_disallowed(edit, "shell", &ALLOWED)?;
                let mut provided = false;
                if let Some(next) = edit.thickness {
                    *thickness = next;
                    provided = true;
                }
                if let Some(next) = &edit.opening_faces {
                    *opening_faces = next.clone();
                    provided = true;
                }
                if !provided {
                    return Err("no editable parameters were provided".to_string());
                }
                validate_shell(*thickness, opening_faces)?;
            }
            Self::Wedge { dx, dy, dz, ltx } => {
                const ALLOWED: [&str; 5] = ["name", "width", "depth", "height", "ltx"];
                reject_disallowed(edit, "wedge", &ALLOWED)?;
                let mut provided = false;
                if let Some(next) = edit.width {
                    *dx = next;
                    provided = true;
                }
                if let Some(next) = edit.depth {
                    *dy = next;
                    provided = true;
                }
                if let Some(next) = edit.height {
                    *dz = next;
                    provided = true;
                }
                if let Some(next) = edit.ltx {
                    *ltx = next;
                    provided = true;
                }
                if !provided {
                    return Err("no editable parameters were provided".to_string());
                }
                validate_wedge(*dx, *dy, *dz, *ltx)?;
            }
            Self::Pattern {
                count,
                translate,
                rotate_deg,
            } => {
                const ALLOWED: [&str; 4] = ["name", "count", "translate", "rotate_deg"];
                reject_disallowed(edit, "pattern", &ALLOWED)?;
                let mut provided = false;
                if let Some(next) = edit.count {
                    *count = next;
                    provided = true;
                }
                if let Some(next) = edit.translate {
                    *translate = next;
                    provided = true;
                }
                if let Some(next) = edit.rotate_deg {
                    *rotate_deg = next;
                    provided = true;
                }
                if !provided {
                    return Err("no editable parameters were provided".to_string());
                }
                validate_multi_transform("pattern", *count, translate, rotate_deg)?;
            }
            Self::Mirror {
                plane,
                keep_original,
            } => {
                const ALLOWED: [&str; 3] = ["name", "plane", "keep_original"];
                reject_disallowed(edit, "mirror", &ALLOWED)?;
                let mut provided = false;
                if let Some(next) = edit.plane {
                    *plane = next;
                    provided = true;
                }
                if let Some(next) = edit.keep_original {
                    *keep_original = next;
                    provided = true;
                }
                if !provided {
                    return Err("no editable parameters were provided".to_string());
                }
            }
            Self::Sweep {
                steps,
                translate,
                rotate_deg,
            } => {
                const ALLOWED: [&str; 4] = ["name", "steps", "translate", "rotate_deg"];
                reject_disallowed(edit, "sweep", &ALLOWED)?;
                let mut provided = false;
                if let Some(next) = edit.steps {
                    *steps = next;
                    provided = true;
                }
                if let Some(next) = edit.translate {
                    *translate = next;
                    provided = true;
                }
                if let Some(next) = edit.rotate_deg {
                    *rotate_deg = next;
                    provided = true;
                }
                if !provided {
                    return Err("no editable parameters were provided".to_string());
                }
                validate_multi_transform("sweep", *steps, translate, rotate_deg)?;
            }
            Self::Extrude {
                plane,
                profile,
                holes,
                constraints,
                entities,
                hole_entities,
                frame,
                operation,
                height,
            } => {
                const ALLOWED: [&str; 10] = [
                    "name",
                    "plane",
                    "profile",
                    "holes",
                    "constraints",
                    "entities",
                    "hole_entities",
                    "frame",
                    "height",
                    "operation",
                ];
                reject_disallowed(edit, "extrude", &ALLOWED)?;
                let mut provided = false;
                if let Some(next) = edit.plane {
                    *plane = next;
                    provided = true;
                }
                if let Some(next) = &edit.profile {
                    *profile = next.clone();
                    entities.clear();
                    provided = true;
                }
                if let Some(next) = &edit.holes {
                    *holes = next.clone();
                    hole_entities.clear();
                    provided = true;
                }
                if let Some(next) = &edit.constraints {
                    *constraints = next.clone();
                    provided = true;
                }
                if let Some(next) = &edit.entities {
                    *entities = next.clone();
                    provided = true;
                }
                if let Some(next) = &edit.hole_entities {
                    *hole_entities = next.clone();
                    provided = true;
                }
                if let Some(next) = &edit.frame {
                    next.validated()?;
                    *frame = Some(next.clone());
                    provided = true;
                }
                if let Some(next) = edit.height {
                    *height = next;
                    provided = true;
                }
                if let Some(next) = edit.operation {
                    *operation = next;
                    provided = true;
                }
                if !provided {
                    return Err("no editable parameters were provided".to_string());
                }
                validate_extrude(*height)?;
                *profile = resolve_sketch_profile(profile, constraints, entities)?;
                *holes = resolve_sketch_holes(profile, holes, hole_entities)?;
            }
            Self::Revolve {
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
            } => {
                const ALLOWED: [&str; 11] = [
                    "name",
                    "plane",
                    "profile",
                    "holes",
                    "constraints",
                    "entities",
                    "hole_entities",
                    "frame",
                    "operation",
                    "axis",
                    "angle_deg",
                ];
                reject_disallowed(edit, "revolve", &ALLOWED)?;
                let mut provided = false;
                if let Some(next) = edit.plane {
                    *plane = next;
                    provided = true;
                }
                if let Some(next) = &edit.profile {
                    *profile = next.clone();
                    entities.clear();
                    provided = true;
                }
                if let Some(next) = &edit.holes {
                    *holes = next.clone();
                    hole_entities.clear();
                    provided = true;
                }
                if let Some(next) = &edit.constraints {
                    *constraints = next.clone();
                    provided = true;
                }
                if let Some(next) = &edit.entities {
                    *entities = next.clone();
                    provided = true;
                }
                if let Some(next) = &edit.hole_entities {
                    *hole_entities = next.clone();
                    provided = true;
                }
                if let Some(next) = &edit.frame {
                    next.validated()?;
                    *frame = Some(next.clone());
                    provided = true;
                }
                if let Some(next) = edit.operation {
                    *operation = next;
                    provided = true;
                }
                if let Some(next) = edit.axis {
                    *axis = next;
                    provided = true;
                }
                if let Some(next) = edit.angle_deg {
                    *angle_deg = next;
                    provided = true;
                }
                if !provided {
                    return Err("no editable parameters were provided".to_string());
                }
                let normalized = resolve_sketch_profile(profile, constraints, entities)?;
                let normalized_holes = resolve_sketch_holes(&normalized, holes, hole_entities)?;
                validate_revolve(*plane, &normalized, *axis, *angle_deg)?;
                for (index, hole) in normalized_holes.iter().enumerate() {
                    validate_revolve(*plane, hole, *axis, *angle_deg)
                        .map_err(|err| format!("hole {index}: {err}"))?;
                }
                *profile = normalized;
                *holes = normalized_holes;
            }
            Self::Loft {
                plane,
                sections,
                frame,
                operation,
                ruled,
            } => {
                const ALLOWED: [&str; 6] =
                    ["name", "plane", "sections", "frame", "operation", "ruled"];
                reject_disallowed(edit, "loft", &ALLOWED)?;
                let mut provided = false;
                if let Some(next) = edit.plane {
                    *plane = next;
                    provided = true;
                }
                if let Some(next) = &edit.sections {
                    *sections = next.clone();
                    provided = true;
                }
                if let Some(next) = &edit.frame {
                    next.validated()?;
                    *frame = Some(next.clone());
                    provided = true;
                }
                if let Some(next) = edit.operation {
                    *operation = next;
                    provided = true;
                }
                if let Some(next) = edit.ruled {
                    *ruled = next;
                    provided = true;
                }
                if !provided {
                    return Err("no editable parameters were provided".to_string());
                }
                *sections = normalize_loft_sections(sections)?;
            }
            Self::PathSweep {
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
            } => {
                const ALLOWED: [&str; 12] = [
                    "name",
                    "plane",
                    "profile",
                    "holes",
                    "constraints",
                    "entities",
                    "hole_entities",
                    "path_entities",
                    "frame",
                    "path",
                    "operation",
                    "ruled",
                ];
                reject_disallowed(edit, "path_sweep", &ALLOWED)?;
                let mut provided = false;
                if let Some(next) = edit.plane {
                    *plane = next;
                    provided = true;
                }
                if let Some(next) = &edit.profile {
                    *profile = next.clone();
                    entities.clear();
                    provided = true;
                }
                if let Some(next) = &edit.holes {
                    *holes = next.clone();
                    hole_entities.clear();
                    provided = true;
                }
                if let Some(next) = &edit.constraints {
                    *constraints = next.clone();
                    provided = true;
                }
                if let Some(next) = &edit.entities {
                    *entities = next.clone();
                    provided = true;
                }
                if let Some(next) = &edit.hole_entities {
                    *hole_entities = next.clone();
                    provided = true;
                }
                if let Some(next) = &edit.path_entities {
                    *path_entities = next.clone();
                    provided = true;
                }
                if let Some(next) = &edit.path {
                    *path = next.clone();
                    path_entities.clear();
                    provided = true;
                }
                if let Some(next) = &edit.frame {
                    next.validated()?;
                    *frame = Some(next.clone());
                    provided = true;
                }
                if let Some(next) = edit.operation {
                    *operation = next;
                    provided = true;
                }
                if let Some(next) = edit.ruled {
                    *ruled = next;
                    provided = true;
                }
                if !provided {
                    return Err("no editable parameters were provided".to_string());
                }
                *profile = resolve_sketch_profile(profile, constraints, entities)?;
                *holes = resolve_sketch_holes(profile, holes, hole_entities)?;
                *path = resolve_sketch_path(path, path_entities)?;
            }
            Self::Import { .. } => {
                return Err("import features cannot be edited".to_string());
            }
        }
        Ok(())
    }
}

fn reject_disallowed(edit: &FeatureEdit, op: &str, allowed: &[&str]) -> Result<(), String> {
    reject_disallowed_except(edit, op, allowed, "")
}

fn reject_disallowed_except(
    edit: &FeatureEdit,
    op: &str,
    allowed: &[&str],
    excluded: &str,
) -> Result<(), String> {
    let fields = edit.provided_fields();
    if let Some(field) = fields
        .into_iter()
        .find(|field| *field != excluded && !allowed.contains(field))
    {
        return Err(format!("{op} features do not accept parameter: {field}"));
    }
    Ok(())
}

fn assign_spec_edit(
    spec: &mut CadSpec,
    edit: &FeatureEdit,
    provided: &mut bool,
) -> Result<(), String> {
    let fields: [(&str, Option<f64>, &mut f64); 8] = [
        ("width", edit.width, &mut spec.width),
        ("depth", edit.depth, &mut spec.depth),
        ("height", edit.height, &mut spec.height),
        ("radius", edit.radius, &mut spec.radius),
        ("top_radius", edit.top_radius, &mut spec.top_radius),
        ("major_radius", edit.major_radius, &mut spec.major_radius),
        ("minor_radius", edit.minor_radius, &mut spec.minor_radius),
        ("hole_radius", edit.hole_radius, &mut spec.hole_radius),
    ];
    for (name, value, target) in fields {
        if let Some(next) = value {
            if !next.is_finite() {
                return Err(format!("parameter {name} must be a finite number"));
            }
            *target = next;
            *provided = true;
        }
    }
    Ok(())
}
