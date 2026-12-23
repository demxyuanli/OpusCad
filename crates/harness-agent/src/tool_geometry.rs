//! Geometry tool dispatch for primitives, booleans, and parametric features.

use harness_cad::{BooleanOp, MirrorPlane, Plane, RevolveAxis};
use serde_json::Value;

use crate::tool_args::{
    build_output, parse_boolean_args, parse_fillet_args, read_count, read_deflection, read_edges,
    read_index_list, read_loft_sections, read_number, read_optional_constraints, read_profile,
    read_profiles, read_string, read_vec3, spec_from_args, tool_kind,
};
use crate::tools::{ToolExecutor, ToolOutcome};

fn read_sketch_operation(args: &Value) -> Result<BooleanOp, String> {
    match read_string(args, "operation")? {
        Some(text) => BooleanOp::parse(&text)
            .ok_or_else(|| format!("sketch operation must be fuse, cut, or common, got '{text}'")),
        None => Ok(BooleanOp::Fuse),
    }
}

fn fail(message: impl Into<String>) -> Option<ToolOutcome> {
    Some(ToolOutcome {
        ok: false,
        output: message.into(),
        image_data_url: None,
    })
}

fn build_outcome(result: Result<harness_cad::CadBuild, String>) -> Option<ToolOutcome> {
    Some(match result {
        Ok(build) => ToolOutcome {
            ok: true,
            output: build_output(&build),
            image_data_url: None,
        },
        Err(err) => ToolOutcome {
            ok: false,
            output: err,
            image_data_url: None,
        },
    })
}

pub(crate) fn execute_geometry_tool(
    canonical: &str,
    args: &Value,
    executor: &mut dyn ToolExecutor,
) -> Option<ToolOutcome> {
    if let Some(kind) = tool_kind(canonical) {
        let spec = match spec_from_args(kind, args) {
            Ok(spec) => spec,
            Err(err) => return fail(err),
        };
        if let Err(err) = spec.validate() {
            return fail(err);
        }
        return build_outcome(executor.build_cad(&spec));
    }

    match canonical {
        "geometry_build_wedge" => {
            let dx = match read_number(args, "dx") {
                Ok(Some(value)) => value,
                Ok(None) => return fail("missing required number argument: dx"),
                Err(err) => return fail(err),
            };
            let dy = match read_number(args, "dy") {
                Ok(Some(value)) => value,
                Ok(None) => return fail("missing required number argument: dy"),
                Err(err) => return fail(err),
            };
            let dz = match read_number(args, "dz") {
                Ok(Some(value)) => value,
                Ok(None) => return fail("missing required number argument: dz"),
                Err(err) => return fail(err),
            };
            let ltx = match read_number(args, "ltx") {
                Ok(Some(value)) => value,
                Ok(None) => 2.0,
                Err(err) => return fail(err),
            };
            let deflection = match read_number(args, "deflection") {
                Ok(Some(value)) => value,
                Ok(None) => 0.05,
                Err(err) => return fail(err),
            };
            if !(deflection > 0.0 && deflection <= 1.0) {
                return fail(format!(
                    "parameter deflection must be in (0, 1], got {deflection}"
                ));
            }
            for (name, value) in [("dx", dx), ("dy", dy), ("dz", dz)] {
                if !value.is_finite() || value <= 0.0 {
                    return fail(format!("wedge {name} must be positive, got {value}"));
                }
            }
            if !ltx.is_finite() || ltx < 0.0 || ltx > dx {
                return fail(format!(
                    "wedge ltx must be between 0 and dx ({dx}), got {ltx}"
                ));
            }
            return build_outcome(executor.build_wedge(dx, dy, dz, ltx, deflection));
        }
        "geometry_extrude" => {
            let plane_text = match read_string(args, "plane") {
                Ok(Some(text)) => text,
                Ok(None) => return fail("missing required string argument: plane"),
                Err(err) => return fail(err),
            };
            let plane = match Plane::parse(&plane_text) {
                Some(plane) => plane,
                None => return fail(format!("sketch plane must be xy, yz, or zx, got '{plane_text}'")),
            };
            let profile = match read_profile(args, "profile") {
                Ok(Some(profile)) => profile,
                Ok(None) => return fail("missing required array argument: profile"),
                Err(err) => return fail(err),
            };
            let height = match read_number(args, "height") {
                Ok(Some(value)) => value,
                Ok(None) => return fail("missing required number argument: height"),
                Err(err) => return fail(err),
            };
            if !height.is_finite() || height <= 0.0 {
                return fail(format!("extrude height must be positive, got {height}"));
            }
            let holes = match read_profiles(args, "holes") {
                Ok(Some(holes)) => holes,
                Ok(None) => Vec::new(),
                Err(err) => return fail(err),
            };
            let constraints = match read_optional_constraints(args, "constraints") {
                Ok(Some(constraints)) => constraints,
                Ok(None) => Vec::new(),
                Err(err) => return fail(err),
            };
            let operation = match read_sketch_operation(args) {
                Ok(operation) => operation,
                Err(err) => return fail(err),
            };
            let deflection = match read_deflection(args) {
                Ok(value) => value,
                Err(err) => return fail(err),
            };
            return build_outcome(executor.extrude(
                plane,
                profile,
                holes,
                constraints,
                operation,
                height,
                deflection,
            ));
        }
        "geometry_revolve" => {
            let plane_text = match read_string(args, "plane") {
                Ok(Some(text)) => text,
                Ok(None) => return fail("missing required string argument: plane"),
                Err(err) => return fail(err),
            };
            let plane = match Plane::parse(&plane_text) {
                Some(plane) => plane,
                None => return fail(format!("sketch plane must be xy, yz, or zx, got '{plane_text}'")),
            };
            let profile = match read_profile(args, "profile") {
                Ok(Some(profile)) => profile,
                Ok(None) => return fail("missing required array argument: profile"),
                Err(err) => return fail(err),
            };
            let axis_text = match read_string(args, "axis") {
                Ok(Some(text)) => text,
                Ok(None) => return fail("missing required string argument: axis"),
                Err(err) => return fail(err),
            };
            let axis = match RevolveAxis::parse(&axis_text) {
                Some(axis) => axis,
                None => return fail(format!("revolve axis must be x, y, or z, got '{axis_text}'")),
            };
            let angle_deg = match read_number(args, "angle_deg") {
                Ok(Some(value)) => value,
                Ok(None) => 360.0,
                Err(err) => return fail(err),
            };
            if !angle_deg.is_finite() || angle_deg <= 0.0 || angle_deg > 360.0 {
                return fail(format!(
                    "revolve angle_deg must be in (0, 360], got {angle_deg}"
                ));
            }
            let holes = match read_profiles(args, "holes") {
                Ok(Some(holes)) => holes,
                Ok(None) => Vec::new(),
                Err(err) => return fail(err),
            };
            let constraints = match read_optional_constraints(args, "constraints") {
                Ok(Some(constraints)) => constraints,
                Ok(None) => Vec::new(),
                Err(err) => return fail(err),
            };
            let operation = match read_sketch_operation(args) {
                Ok(operation) => operation,
                Err(err) => return fail(err),
            };
            let deflection = match read_deflection(args) {
                Ok(value) => value,
                Err(err) => return fail(err),
            };
            return build_outcome(executor.revolve(
                plane,
                profile,
                holes,
                constraints,
                operation,
                axis,
                angle_deg,
                deflection,
            ));
        }
        "geometry_loft" => {
            let plane_text = match read_string(args, "plane") {
                Ok(Some(text)) => text,
                Ok(None) => return fail("missing required string argument: plane"),
                Err(err) => return fail(err),
            };
            let plane = match Plane::parse(&plane_text) {
                Some(plane) => plane,
                None => return fail(format!("sketch plane must be xy, yz, or zx, got '{plane_text}'")),
            };
            let sections = match read_loft_sections(args, "sections") {
                Ok(Some(sections)) => sections,
                Ok(None) => return fail("missing required array argument: sections"),
                Err(err) => return fail(err),
            };
            let operation = match read_sketch_operation(args) {
                Ok(operation) => operation,
                Err(err) => return fail(err),
            };
            let ruled = match crate::tool_args::read_bool(args, "ruled") {
                Ok(value) => value.unwrap_or(false),
                Err(err) => return fail(err),
            };
            let deflection = match read_deflection(args) {
                Ok(value) => value,
                Err(err) => return fail(err),
            };
            return build_outcome(executor.loft(plane, sections, operation, ruled, deflection));
        }
        "geometry_path_sweep" => {
            let plane_text = match read_string(args, "plane") {
                Ok(Some(text)) => text,
                Ok(None) => return fail("missing required string argument: plane"),
                Err(err) => return fail(err),
            };
            let plane = match Plane::parse(&plane_text) {
                Some(plane) => plane,
                None => return fail(format!("sketch plane must be xy, yz, or zx, got '{plane_text}'")),
            };
            let profile = match read_profile(args, "profile") {
                Ok(Some(profile)) => profile,
                Ok(None) => return fail("missing required array argument: profile"),
                Err(err) => return fail(err),
            };
            let path = match read_profile(args, "path") {
                Ok(Some(path)) => path,
                Ok(None) => return fail("missing required array argument: path"),
                Err(err) => return fail(err),
            };
            let holes = match read_profiles(args, "holes") {
                Ok(Some(holes)) => holes,
                Ok(None) => Vec::new(),
                Err(err) => return fail(err),
            };
            let constraints = match read_optional_constraints(args, "constraints") {
                Ok(Some(constraints)) => constraints,
                Ok(None) => Vec::new(),
                Err(err) => return fail(err),
            };
            let operation = match read_sketch_operation(args) {
                Ok(operation) => operation,
                Err(err) => return fail(err),
            };
            let ruled = match crate::tool_args::read_bool(args, "ruled") {
                Ok(value) => value.unwrap_or(false),
                Err(err) => return fail(err),
            };
            let deflection = match read_deflection(args) {
                Ok(value) => value,
                Err(err) => return fail(err),
            };
            return build_outcome(executor.path_sweep(
                plane, profile, holes, constraints, path, operation, ruled, deflection,
            ));
        }
        "geometry_boolean" => {
            let (op, operand) = match parse_boolean_args(args) {
                Ok(parsed) => parsed,
                Err(err) => return fail(err),
            };
            if let Err(err) = operand.spec.validate() {
                return fail(err);
            }
            return build_outcome(executor.boolean(op, &operand));
        }
        "geometry_transform" => {
            let translate = match read_vec3(args, "translate") {
                Ok(value) => value.unwrap_or([0.0; 3]),
                Err(err) => return fail(err),
            };
            let rotate_deg = match read_vec3(args, "rotate_deg") {
                Ok(value) => value.unwrap_or([0.0; 3]),
                Err(err) => return fail(err),
            };
            return build_outcome(executor.transform(translate, rotate_deg));
        }
        "geometry_fillet" => {
            let (radius, edges) = match parse_fillet_args(args) {
                Ok(parsed) => parsed,
                Err(err) => return fail(err),
            };
            return build_outcome(executor.fillet(radius, &edges));
        }
        "geometry_chamfer" => {
            let distance = match read_number(args, "distance") {
                Ok(Some(value)) => value,
                Ok(None) => return fail("missing required number argument: distance"),
                Err(err) => return fail(err),
            };
            if !distance.is_finite() || distance <= 0.0 {
                return fail(format!(
                    "chamfer distance must be a positive finite value, got {distance}"
                ));
            }
            let edges = match read_edges(args, "edges") {
                Ok(Some(edges)) => edges,
                Ok(None) => return fail("chamfer needs at least one edge index"),
                Err(err) => return fail(err),
            };
            return build_outcome(executor.chamfer(distance, &edges));
        }
        "geometry_shell" => {
            let thickness = match read_number(args, "thickness") {
                Ok(Some(value)) => value,
                Ok(None) => return fail("missing required number argument: thickness"),
                Err(err) => return fail(err),
            };
            if !thickness.is_finite() || thickness <= 0.0 {
                return fail(format!(
                    "shell thickness must be a positive finite value, got {thickness}"
                ));
            }
            let opening_faces = match read_index_list(args, "opening_faces", "opening face") {
                Ok(Some(faces)) => faces,
                Ok(None) => return fail("shell needs at least one opening face index"),
                Err(err) => return fail(err),
            };
            return build_outcome(executor.shell(thickness, &opening_faces));
        }
        "geometry_pattern" => {
            let count = match read_count(args, "count") {
                Ok(Some(value)) => value,
                Ok(None) => return fail("missing required integer argument: count"),
                Err(err) => return fail(err),
            };
            let translate = match read_vec3(args, "translate") {
                Ok(value) => value.unwrap_or([0.0; 3]),
                Err(err) => return fail(err),
            };
            let rotate_deg = match read_vec3(args, "rotate_deg") {
                Ok(value) => value.unwrap_or([0.0; 3]),
                Err(err) => return fail(err),
            };
            if count < 2 || count > 64 {
                return fail(format!("pattern count must be between 2 and 64, got {count}"));
            }
            return build_outcome(executor.pattern(count, translate, rotate_deg));
        }
        "geometry_mirror" => {
            let plane_text = match read_string(args, "plane") {
                Ok(Some(text)) => text,
                Ok(None) => return fail("missing required string argument: plane"),
                Err(err) => return fail(err),
            };
            let plane = match MirrorPlane::parse(&plane_text) {
                Some(plane) => plane,
                None => return fail(format!("mirror plane must be xy, yz, or zx, got '{plane_text}'")),
            };
            let keep_original = match crate::tool_args::read_bool(args, "keep_original") {
                Ok(value) => value.unwrap_or(false),
                Err(err) => return fail(err),
            };
            return build_outcome(executor.mirror(plane, keep_original));
        }
        "geometry_sweep" => {
            let steps = match read_count(args, "steps") {
                Ok(Some(value)) => value,
                Ok(None) => return fail("missing required integer argument: steps"),
                Err(err) => return fail(err),
            };
            let translate = match read_vec3(args, "translate") {
                Ok(value) => value.unwrap_or([0.0; 3]),
                Err(err) => return fail(err),
            };
            let rotate_deg = match read_vec3(args, "rotate_deg") {
                Ok(value) => value.unwrap_or([0.0; 3]),
                Err(err) => return fail(err),
            };
            if steps < 2 || steps > 64 {
                return fail(format!("sweep steps must be between 2 and 64, got {steps}"));
            }
            return build_outcome(executor.sweep(steps, translate, rotate_deg));
        }
        _ => None,
    }
}
