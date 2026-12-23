//! Tool argument parsing and result formatting helpers.

use harness_cad::{
    BooleanOp, BooleanOperand, CadBuild, CadKind, CadSpec, DocumentHistory, FeatureEdit,
    FeatureTarget, LocalFrame, LoftSection, MirrorPlane, RevolveAxis, SketchConstraint,
    SketchEntity,
};
use serde_json::Value;

pub(crate) const DEFAULT_DEFLECTION: f64 = 0.05;

pub(crate) fn constraint_schema() -> Value {
    serde_json::json!({
        "type": "object",
        "properties": {
            "kind": {
                "type": "string",
                "enum": ["parallel", "perpendicular", "tangent", "length", "distance", "angle"],
                "description": "Constraint kind. parallel/perpendicular/tangent reference two adjacent or arbitrary edges; length references one edge; distance references two vertices; angle references two edges.",
            },
            "edge_a": { "type": "integer", "minimum": 0, "description": "0-based first edge index for parallel, perpendicular, tangent, or angle." },
            "edge_b": { "type": "integer", "minimum": 0, "description": "0-based second edge index for parallel, perpendicular, tangent, or angle." },
            "edge": { "type": "integer", "minimum": 0, "description": "0-based edge index for a length constraint." },
            "vertex_a": { "type": "integer", "minimum": 0, "description": "0-based first vertex index for a distance constraint." },
            "vertex_b": { "type": "integer", "minimum": 0, "description": "0-based second vertex index for a distance constraint." },
            "value": { "type": "number", "description": "Target length or distance; must be positive. Bindable through constraint_<index>_value." },
            "angle_deg": { "type": "number", "description": "Target signed angle in degrees for an angle constraint." },
        },
        "required": ["kind"],
        "additionalProperties": false,
    })
}

pub(crate) fn loft_section_schema() -> Value {
    serde_json::json!({
        "type": "object",
        "properties": {
            "offset": { "type": "number", "description": "Section plane offset along the sketch plane normal; section offsets must be strictly increasing." },
            "profile": {
                "type": "array",
                "minItems": 3,
                "maxItems": 257,
                "items": {
                    "type": "array",
                    "items": { "type": "number" },
                    "minItems": 2,
                    "maxItems": 2,
                },
                "description": "Closed outer polygon [u, v] points in the sketch plane.",
            },
            "holes": {
                "type": "array",
                "items": {
                    "type": "array",
                    "minItems": 3,
                    "maxItems": 257,
                    "items": {
                        "type": "array",
                        "items": { "type": "number" },
                        "minItems": 2,
                        "maxItems": 2,
                    },
                },
                "description": "Optional closed inner hole loops strictly inside this section profile; hole count and point counts must match across all sections.",
            },
        },
        "required": ["offset", "profile"],
        "additionalProperties": false,
    })
}

pub(crate) fn parse_boolean_args(args: &Value) -> Result<(BooleanOp, BooleanOperand), String> {
    let operation = read_string(args, "operation")?
        .ok_or_else(|| "missing required string argument: operation".to_string())?;
    let op = BooleanOp::parse(&operation)
        .ok_or_else(|| format!("unknown boolean operation: {operation}"))?;
    let operand_kind = read_string(args, "operand_kind")?
        .ok_or_else(|| "missing required string argument: operand_kind".to_string())?;
    let kind = CadKind::parse(&operand_kind)
        .filter(|kind| *kind != CadKind::PlateHole)
        .ok_or_else(|| format!("unsupported boolean operand_kind: {operand_kind}"))?;
    let mut spec = CadSpec::for_kind(kind);
    apply_number(&mut spec.width, args, "width")?;
    apply_number(&mut spec.depth, args, "depth")?;
    apply_number(&mut spec.height, args, "height")?;
    apply_number(&mut spec.radius, args, "radius")?;
    apply_number(&mut spec.top_radius, args, "top_radius")?;
    apply_number(&mut spec.major_radius, args, "major_radius")?;
    apply_number(&mut spec.minor_radius, args, "minor_radius")?;
    apply_number(&mut spec.deflection, args, "deflection")?;
    let translate = read_vec3(args, "translate")?.unwrap_or([0.0; 3]);
    let rotate_deg = read_vec3(args, "rotate_deg")?.unwrap_or([0.0; 3]);
    Ok((
        op,
        BooleanOperand {
            spec,
            translate,
            rotate_deg,
        },
    ))
}

pub(crate) fn read_index(args: &Value, key: &str) -> Result<usize, String> {
    let Some(value) = args.get(key) else {
        return Err(format!("missing required integer argument: {key}"));
    };
    let index = match value {
        Value::Number(number) => number
            .as_u64()
            .map(|value| value as usize)
            .filter(|value| *value >= 1)
            .ok_or_else(|| format!("argument '{key}' must be an integer >= 1"))?,
        Value::String(text) => text
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|value| *value >= 1)
            .ok_or_else(|| format!("argument '{key}' must be an integer >= 1"))?,
        _ => return Err(format!("argument '{key}' must be an integer >= 1")),
    };
    Ok(index)
}

pub(crate) fn parse_feature_target(args: &Value) -> Result<FeatureTarget, String> {
    if args.get("index").map(|value| !value.is_null()).unwrap_or(false) {
        return Ok(FeatureTarget::Index(read_index(args, "index")?));
    }
    if let Some(id) = read_string(args, "id")? {
        return Ok(FeatureTarget::Id(id));
    }
    if let Some(name) = read_string(args, "target_name")?.or(read_string(args, "target")?) {
        return Ok(FeatureTarget::Name(name));
    }
    Err("a feature target is required: provide index, id, or target_name".to_string())
}

pub(crate) fn parse_feature_edit_args(args: &Value) -> Result<(FeatureTarget, FeatureEdit), String> {
    let target = parse_feature_target(args)?;
    let operation = match read_string(args, "operation")? {
        Some(text) => Some(
            BooleanOp::parse(&text)
                .ok_or_else(|| format!("unknown boolean operation: {text}"))?,
        ),
        None => None,
    };
    let operand_kind = match read_string(args, "operand_kind")? {
        Some(text) => Some(
            CadKind::parse(&text)
                .filter(|kind| *kind != CadKind::PlateHole)
                .ok_or_else(|| format!("unsupported operand_kind: {text}"))?,
        ),
        None => None,
    };
    let plane = match read_string(args, "plane")? {
        Some(text) => Some(
            MirrorPlane::parse(&text)
                .ok_or_else(|| format!("plane must be xy, yz, or zx, got '{text}'"))?,
        ),
        None => None,
    };
    let axis = match read_string(args, "axis")? {
        Some(text) => Some(
            RevolveAxis::parse(&text)
                .ok_or_else(|| format!("revolve axis must be x, y, or z, got '{text}'"))?,
        ),
        None => None,
    };
    let edit = FeatureEdit {
        name: read_string(args, "name")?,
        operation,
        operand_kind,
        width: read_number(args, "width")?,
        depth: read_number(args, "depth")?,
        height: read_number(args, "height")?,
        radius: read_number(args, "radius")?,
        top_radius: read_number(args, "top_radius")?,
        major_radius: read_number(args, "major_radius")?,
        minor_radius: read_number(args, "minor_radius")?,
        hole_radius: read_number(args, "hole_radius")?,
        translate: read_vec3(args, "translate")?,
        rotate_deg: read_vec3(args, "rotate_deg")?,
        edges: read_edges(args, "edges")?,
        distance: read_number(args, "distance")?,
        thickness: read_number(args, "thickness")?,
        opening_faces: read_index_list(args, "opening_faces", "opening face")?,
        count: read_count(args, "count")?,
        steps: read_count(args, "steps")?,
        ltx: read_number(args, "ltx")?,
        keep_original: read_bool(args, "keep_original")?,
        plane,
        profile: read_profile(args, "profile")?,
        holes: read_profiles(args, "holes")?,
        axis,
        angle_deg: read_number(args, "angle_deg")?,
        constraints: read_optional_constraints(args, "constraints")?,
        sections: read_loft_sections(args, "sections")?,
        path: read_profile(args, "path")?,
        ruled: read_bool(args, "ruled")?,
        entities: read_optional_sketch_entities(args, "entities")?,
        hole_entities: read_optional_hole_entities(args, "hole_entities")?,
        path_entities: read_optional_sketch_entities(args, "path_entities")?,
        frame: read_optional_local_frame(args, "frame")?,
    };
    if edit.is_empty() {
        return Err("no editable parameters were provided".to_string());
    }
    Ok((target, edit))
}

pub(crate) fn read_optional_sketch_entities(
    args: &Value,
    key: &str,
) -> Result<Option<Vec<SketchEntity>>, String> {
    let Some(value) = args.get(key) else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let entities = serde_json::from_value::<Vec<SketchEntity>>(value.clone())
        .map_err(|err| format!("argument '{key}' is not a valid sketch entity list: {err}"))?;
    Ok(Some(entities))
}

pub(crate) fn read_optional_hole_entities(
    args: &Value,
    key: &str,
) -> Result<Option<Vec<Vec<SketchEntity>>>, String> {
    let Some(value) = args.get(key) else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let loops = serde_json::from_value::<Vec<Vec<SketchEntity>>>(value.clone())
        .map_err(|err| format!("argument '{key}' is not a valid hole entity list: {err}"))?;
    Ok(Some(loops))
}

pub(crate) fn read_optional_local_frame(
    args: &Value,
    key: &str,
) -> Result<Option<LocalFrame>, String> {
    let Some(value) = args.get(key) else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let frame = serde_json::from_value::<LocalFrame>(value.clone())
        .map_err(|err| format!("argument '{key}' is not a valid local frame: {err}"))?;
    Ok(Some(frame.validated()?))
}

pub(crate) fn read_count(args: &Value, key: &str) -> Result<Option<u32>, String> {
    let Some(value) = args.get(key) else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let parsed = match value {
        Value::Number(number) => number.as_u64(),
        Value::String(text) => text.trim().parse::<u64>().ok(),
        _ => None,
    }
    .and_then(|value| u32::try_from(value).ok())
    .ok_or_else(|| format!("argument '{key}' must be a non-negative integer"))?;
    Ok(Some(parsed))
}

pub(crate) fn read_bool(args: &Value, key: &str) -> Result<Option<bool>, String> {
    let Some(value) = args.get(key) else {
        return Ok(None);
    };
    match value {
        Value::Null => Ok(None),
        Value::Bool(flag) => Ok(Some(*flag)),
        Value::String(text) => match text.trim().to_ascii_lowercase().as_str() {
            "true" | "yes" | "1" => Ok(Some(true)),
            "false" | "no" | "0" => Ok(Some(false)),
            other => Err(format!("argument '{key}' must be a boolean, got '{other}'")),
        },
        _ => Err(format!("argument '{key}' must be a boolean")),
    }
}

pub(crate) fn parse_fillet_args(args: &Value) -> Result<(f64, Vec<usize>), String> {
    let radius = read_number(args, "radius")?
        .ok_or_else(|| "missing required number argument: radius".to_string())?;
    if !radius.is_finite() || radius <= 0.0 {
        return Err(format!("parameter radius must be positive, got {radius}"));
    }
    let edges = read_edges(args, "edges")?.unwrap_or_else(|| vec![0]);
    Ok((radius, edges))
}

pub(crate) fn read_edges(args: &Value, key: &str) -> Result<Option<Vec<usize>>, String> {
    read_index_list(args, key, "edge")
}

pub(crate) fn read_index_list(
    args: &Value,
    key: &str,
    label: &str,
) -> Result<Option<Vec<usize>>, String> {
    let Some(value) = args.get(key) else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let Some(items) = value.as_array() else {
        return Err(format!(
            "argument '{key}' must be an array of non-negative integers"
        ));
    };
    if items.is_empty() {
        return Err(format!("argument '{key}' must contain at least one {label} index"));
    }
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let parsed = match item {
            Value::Number(number) => number.as_u64(),
            Value::String(text) => text.trim().parse::<u64>().ok(),
            _ => None,
        }
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| {
            format!("argument '{key}[{index}]' must be a non-negative integer")
        })?;
        out.push(parsed);
    }
    Ok(Some(out))
}

pub(crate) fn read_profile(
    args: &Value,
    key: &str,
) -> Result<Option<Vec<[f64; 2]>>, String> {
    let Some(value) = args.get(key) else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let Some(items) = value.as_array() else {
        return Err(format!(
            "argument '{key}' must be an array of [u, v] coordinate pairs"
        ));
    };
    if items.is_empty() {
        return Err(format!("argument '{key}' must contain at least one point"));
    }
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let Some(pair) = item.as_array() else {
            return Err(format!(
                "argument '{key}[{index}]' must be a [u, v] coordinate pair"
            ));
        };
        if pair.len() != 2 {
            return Err(format!(
                "argument '{key}[{index}]' must contain exactly two numbers"
            ));
        }
        let mut point = [0.0f64; 2];
        for (axis, raw) in pair.iter().enumerate() {
            let number = match raw {
                Value::Number(number) => number.as_f64(),
                Value::String(text) => text.trim().parse::<f64>().ok(),
                _ => None,
            }
            .filter(|number| number.is_finite())
            .ok_or_else(|| {
                format!("argument '{key}[{index}][{axis}]' must be a finite number")
            })?;
            point[axis] = number;
        }
        out.push(point);
    }
    Ok(Some(out))
}

/// Parse an array of closed sketch loops (holes), allowing an empty list.
pub(crate) fn read_profiles(
    args: &Value,
    key: &str,
) -> Result<Option<Vec<Vec<[f64; 2]>>>, String> {
    let Some(value) = args.get(key) else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let Some(items) = value.as_array() else {
        return Err(format!(
            "argument '{key}' must be an array of closed [u, v] profiles"
        ));
    };
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        if !item.is_array() {
            return Err(format!(
                "argument '{key}[{index}]' must be an array of [u, v] coordinate pairs"
            ));
        }
        let mut wrapped = serde_json::Map::new();
        wrapped.insert(key.to_string(), item.clone());
        let parsed = read_profile(&Value::Object(wrapped), key)?
            .ok_or_else(|| format!("argument '{key}[{index}]' must not be null"))?;
        out.push(parsed);
    }
    Ok(Some(out))
}

pub(crate) fn read_deflection(args: &Value) -> Result<f64, String> {
    let value = read_number(args, "deflection")?.unwrap_or(DEFAULT_DEFLECTION);
    if !(value > 0.0 && value <= 1.0) {
        return Err(format!(
            "parameter deflection must be in (0, 1], got {value}"
        ));
    }
    Ok(value)
}

pub(crate) fn read_optional_constraints(
    args: &Value,
    key: &str,
) -> Result<Option<Vec<SketchConstraint>>, String> {
    let Some(value) = args.get(key) else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let Some(items) = value.as_array() else {
        return Err(format!(
            "argument '{key}' must be an array of sketch constraint objects"
        ));
    };
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let constraint: SketchConstraint = serde_json::from_value(item.clone()).map_err(|err| {
            format!("argument '{key}[{index}]' is not a valid sketch constraint: {err}")
        })?;
        out.push(constraint);
    }
    Ok(Some(out))
}

pub(crate) fn read_loft_sections(
    args: &Value,
    key: &str,
) -> Result<Option<Vec<LoftSection>>, String> {
    let Some(value) = args.get(key) else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let Some(items) = value.as_array() else {
        return Err(format!(
            "argument '{key}' must be an array of loft section objects"
        ));
    };
    if items.is_empty() {
        return Err(format!("argument '{key}' must contain at least two sections"));
    }
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        if !item.is_object() {
            return Err(format!(
                "argument '{key}[{index}]' must be a loft section object with offset and profile"
            ));
        }
        let offset = read_number(item, "offset")?
            .ok_or_else(|| format!("argument '{key}[{index}]' is missing required number field 'offset'"))?;
        let profile = read_profile(item, "profile")?
            .ok_or_else(|| format!("argument '{key}[{index}]' is missing required profile field 'profile'"))?;
        let holes = read_profiles(item, "holes")?.unwrap_or_default();
        out.push(LoftSection {
            offset,
            profile,
            holes,
        });
    }
    Ok(Some(out))
}

pub(crate) fn read_vec3(args: &Value, key: &str) -> Result<Option<[f64; 3]>, String> {
    let Some(value) = args.get(key) else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let Some(items) = value.as_array() else {
        return Err(format!("argument '{key}' must be an array of three numbers"));
    };
    if items.len() != 3 {
        return Err(format!(
            "argument '{key}' must contain exactly three numbers, got {}",
            items.len()
        ));
    }
    let mut out = [0.0f64; 3];
    for (index, item) in items.iter().enumerate() {
        let number = match item {
            Value::Number(number) => number.as_f64(),
            Value::String(text) => text.trim().parse::<f64>().ok(),
            _ => None,
        }
        .filter(|number| number.is_finite())
        .ok_or_else(|| format!("argument '{key}[{index}]' must be a finite number"))?;
        out[index] = number;
    }
    Ok(Some(out))
}

pub(crate) fn tool_kind(canonical: &str) -> Option<CadKind> {
    match canonical {
        "geometry_build_box" => Some(CadKind::Box),
        "geometry_build_cylinder" => Some(CadKind::Cylinder),
        "geometry_build_sphere" => Some(CadKind::Sphere),
        "geometry_build_cone" => Some(CadKind::Cone),
        "geometry_build_torus" => Some(CadKind::Torus),
        "geometry_build_plate_hole" => Some(CadKind::PlateHole),
        _ => None,
    }
}

pub(crate) fn spec_from_args(kind: CadKind, args: &Value) -> Result<CadSpec, String> {
    let mut spec = CadSpec::for_kind(kind);
    apply_number(&mut spec.width, args, "width")?;
    apply_number(&mut spec.depth, args, "depth")?;
    apply_number(&mut spec.height, args, "height")?;
    apply_number(&mut spec.radius, args, "radius")?;
    apply_number(&mut spec.top_radius, args, "top_radius")?;
    apply_number(&mut spec.major_radius, args, "major_radius")?;
    apply_number(&mut spec.minor_radius, args, "minor_radius")?;
    apply_number(&mut spec.hole_radius, args, "hole_radius")?;
    apply_number(&mut spec.deflection, args, "deflection")?;
    Ok(spec)
}

fn apply_number(target: &mut f64, args: &Value, key: &str) -> Result<(), String> {
    match read_number(args, key)? {
        Some(value) => {
            *target = value;
            Ok(())
        }
        None => Ok(()),
    }
}

pub(crate) fn read_number(args: &Value, key: &str) -> Result<Option<f64>, String> {
    let Some(value) = args.get(key) else {
        return Ok(None);
    };
    match value {
        Value::Null => Ok(None),
        Value::Number(number) => number
            .as_f64()
            .filter(|value| value.is_finite())
            .map(Some)
            .ok_or_else(|| format!("argument '{key}' must be a finite number")),
        Value::String(text) => text
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
            .map(Some)
            .ok_or_else(|| format!("argument '{key}' must be a number")),
        _ => Err(format!("argument '{key}' must be a number")),
    }
}

pub(crate) fn read_string(args: &Value, key: &str) -> Result<Option<String>, String> {
    let Some(value) = args.get(key) else {
        return Ok(None);
    };
    match value {
        Value::Null => Ok(None),
        Value::String(text) => {
            if text.trim().is_empty() {
                Ok(None)
            } else {
                Ok(Some(text.trim().to_string()))
            }
        }
        _ => Err(format!("argument '{key}' must be a string")),
    }
}

pub(crate) fn build_output(build: &CadBuild) -> String {
    let min = build.bbox_min;
    let max = build.bbox_max;
    format!(
        "shape: {}\nvolume: {:.3}\nmesh_area: {:.3}\nbbox: {:.2} x {:.2} x {:.2}\ntopology: F {} / E {} / V {}\nmesh: V {} / T {}\nverification: {}\nstatus: submitted to rustcoin3d viewport",
        build.label,
        build.volume,
        build.surface_area,
        max[0] - min[0],
        max[1] - min[1],
        max[2] - min[2],
        build.face_count,
        build.edge_count,
        build.vertex_count,
        build.mesh.positions.len(),
        build.mesh.triangles,
        build.verification.summary()
    )
}

pub(crate) fn history_output(history: &DocumentHistory) -> String {
    let mut lines: Vec<String> = vec![
        format!("undo_available: {}", history.can_undo),
        format!("redo_available: {}", history.can_redo),
    ];
    if history.features.is_empty() {
        lines.push("features: none".to_string());
    } else {
        lines.push(format!("features_count: {}", history.features.len()));
        for feature in &history.features {
            let marker = if feature.editable { " (editable)" } else { "" };
            let id_part = if feature.id.is_empty() {
                String::new()
            } else {
                format!(" id={}", feature.id)
            };
            let name_part = feature
                .name
                .as_deref()
                .map(|name| format!(" name='{name}'"))
                .unwrap_or_default();
            lines.push(format!(
                "{}. [{}]{} {}{}{}",
                feature.index, feature.kind, id_part, feature.label, name_part, marker
            ));
        }
    }
    lines.join("\n")
}
