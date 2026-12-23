//! Geometry tool dispatch for primitives, booleans, and parametric features.

use harness_cad::{BooleanOp, LocalFrame, MirrorPlane, Plane, RevolveAxis, SketchEntity};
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

fn read_sketch_entities(args: &Value, key: &str) -> Result<Vec<SketchEntity>, String> {
    let Some(value) = args.get(key) else {
        return Ok(Vec::new());
    };
    if value.is_null() {
        return Ok(Vec::new());
    }
    let items = value
        .as_array()
        .ok_or_else(|| format!("argument '{key}' must be an array of sketch entities"))?;
    if items.len() > 64 {
        return Err(format!(
            "argument '{key}' supports at most 64 sketch entities, got {}",
            items.len()
        ));
    }
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            serde_json::from_value::<SketchEntity>(item.clone())
                .map_err(|err| format!("argument '{key}[{index}]' is not a valid sketch entity: {err}"))
        })
        .collect()
}

fn read_hole_entities(args: &Value, key: &str) -> Result<Vec<Vec<SketchEntity>>, String> {
    let Some(value) = args.get(key) else {
        return Ok(Vec::new());
    };
    if value.is_null() {
        return Ok(Vec::new());
    }
    let loops = value
        .as_array()
        .ok_or_else(|| format!("argument '{key}' must be an array of entity loops"))?;
    if loops.len() > 16 {
        return Err(format!(
            "argument '{key}' supports at most 16 hole entity loops, got {}",
            loops.len()
        ));
    }
    let mut out = Vec::with_capacity(loops.len());
    for (index, loop_value) in loops.iter().enumerate() {
        let mut wrapped = serde_json::Map::new();
        wrapped.insert(key.to_string(), loop_value.clone());
        let parsed = read_sketch_entities(&Value::Object(wrapped), key)
            .map_err(|err| format!("hole_entities[{index}]: {err}"))?;
        if parsed.is_empty() {
            return Err(format!("hole_entities[{index}] must not be empty"));
        }
        out.push(parsed);
    }
    Ok(out)
}

fn read_sketch_frame(args: &Value, plane: Plane) -> Result<Option<LocalFrame>, String> {
    let frame_value = args.get("frame");
    let offset = match read_number(args, "plane_offset") {
        Ok(value) => value.unwrap_or(0.0),
        Err(err) => return Err(err),
    };
    let has_frame = frame_value.is_some_and(|value| !value.is_null());
    if !has_frame && offset == 0.0 {
        return Ok(None);
    }
    let mut frame = if has_frame {
        let value = frame_value.cloned().unwrap_or(Value::Null);
        serde_json::from_value::<LocalFrame>(value)
            .map_err(|err| format!("argument 'frame' is not a valid local frame: {err}"))?
            .validated()?
    } else {
        let (u_axis, v_axis) = plane.axes();
        LocalFrame {
            origin: [0.0, 0.0, 0.0],
            u_axis: u_axis.direction(),
            v_axis: v_axis.direction(),
        }
    };
    if offset != 0.0 {
        if !offset.is_finite() {
            return Err("plane_offset must be a finite number".to_string());
        }
        let normal = frame.normal();
        frame.origin[0] += normal[0] * offset;
        frame.origin[1] += normal[1] * offset;
        frame.origin[2] += normal[2] * offset;
    }
    Ok(Some(frame))
}

fn read_profile_or_entities(
    args: &Value,
    profile_key: &str,
    entities_key: &str,
) -> Result<(Vec<[f64; 2]>, Vec<SketchEntity>), String> {
    let profile = read_profile(args, profile_key)?;
    let entities = read_sketch_entities(args, entities_key)?;
    if entities.is_empty() {
        let profile = profile.ok_or_else(|| {
            format!(
                "missing required array argument: {profile_key} (or entity list '{entities_key}')"
            )
        })?;
        return Ok((profile, entities));
    }
    Ok((profile.unwrap_or_default(), entities))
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
            let (profile, entities) =
                match read_profile_or_entities(args, "profile", "entities") {
                    Ok(value) => value,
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
            let hole_entities = match read_hole_entities(args, "hole_entities") {
                Ok(value) => value,
                Err(err) => return fail(err),
            };
            let frame = match read_sketch_frame(args, plane) {
                Ok(value) => value,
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
                entities,
                hole_entities,
                frame,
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
            let (profile, entities) =
                match read_profile_or_entities(args, "profile", "entities") {
                    Ok(value) => value,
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
            let hole_entities = match read_hole_entities(args, "hole_entities") {
                Ok(value) => value,
                Err(err) => return fail(err),
            };
            let frame = match read_sketch_frame(args, plane) {
                Ok(value) => value,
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
                entities,
                hole_entities,
                frame,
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
            let frame = match read_sketch_frame(args, plane) {
                Ok(value) => value,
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
            return build_outcome(executor.loft(
                plane, sections, frame, operation, ruled, deflection,
            ));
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
            let (profile, entities) =
                match read_profile_or_entities(args, "profile", "entities") {
                    Ok(value) => value,
                    Err(err) => return fail(err),
                };
            let (path, path_entities) =
                match read_profile_or_entities(args, "path", "path_entities") {
                    Ok(value) => value,
                    Err(err) => return fail(err),
                };
            let holes = match read_profiles(args, "holes") {
                Ok(Some(holes)) => holes,
                Ok(None) => Vec::new(),
                Err(err) => return fail(err),
            };
            let hole_entities = match read_hole_entities(args, "hole_entities") {
                Ok(value) => value,
                Err(err) => return fail(err),
            };
            let frame = match read_sketch_frame(args, plane) {
                Ok(value) => value,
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
                deflection,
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
        "geometry_face_measure" => {
            let selection_id = match read_string(args, "selection_id") {
                Ok(value) => value,
                Err(err) => return fail(err),
            };
            let face_id = match read_count(args, "face_id") {
                Ok(value) => value,
                Err(err) => return fail(err),
            };
            return match executor.face_measure(selection_id.as_deref(), face_id) {
                Ok(output) => Some(ToolOutcome {
                    ok: true,
                    output,
                    image_data_url: None,
                }),
                Err(err) => fail(err),
            };
        }
        "geometry_face_shell" => {
            let selection_id = match read_string(args, "selection_id") {
                Ok(value) => value,
                Err(err) => return fail(err),
            };
            let face_id = match read_count(args, "face_id") {
                Ok(value) => value,
                Err(err) => return fail(err),
            };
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
            return match executor.face_shell(selection_id.as_deref(), face_id, thickness) {
                Ok((build, target)) => Some(ToolOutcome {
                    ok: true,
                    output: format!(
                        "{}\nface_target: {}\ntarget_face_id: {}\ntarget_selection_id: {}\ntarget_revision: {}\nface_shell: ok",
                        build_output(&build),
                        target.describe(),
                        target.face_id,
                        target.selection_id,
                        target.revision_id
                    ),
                    image_data_url: None,
                }),
                Err(err) => fail(err),
            };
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
