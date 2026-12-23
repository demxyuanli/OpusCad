//! Tool schemas and human-readable step labels.

use harness_ai::ToolDefinition;
use harness_plugin::PluginRegistry;
use serde_json::{json, Value};

use crate::tool_args::{
    constraint_schema, loft_section_schema, parse_boolean_args, parse_fillet_args,
    parse_feature_target, read_number, read_string, spec_from_args, tool_kind,
};
use crate::tool_defs_extra::extra_tool_definitions;
use crate::tools::display_tool_name;

pub fn tool_definitions() -> Vec<ToolDefinition> {
    let mut defs = base_tool_definitions();
    defs.extend(extra_tool_definitions());
    defs
}

pub fn tool_definitions_with_plugins(registry: &PluginRegistry) -> Vec<ToolDefinition> {
    let mut defs = tool_definitions();
    for tool in registry.tools() {
        defs.push(ToolDefinition {
            name: tool.canonical,
            description: crate::untrusted::label_untrusted_metadata(&tool.description),
            parameters: tool.parameters,
        });
    }
    defs
}

fn base_tool_definitions() -> Vec<ToolDefinition> {
    let number = |description: &str| json!({ "type": "number", "description": description });
    let deflection = json!({
        "type": "number",
        "description": "Tessellation deflection in (0, 1]; smaller values give finer meshes. Defaults to 0.05.",
    });
    let object = |mut properties: Value, required: &[&str]| -> Value {
        if let Some(map) = properties.as_object_mut() {
            map.insert("deflection".to_string(), deflection.clone());
        }
        let mut schema = json!({
            "type": "object",
            "properties": properties,
            "additionalProperties": false,
        });
        if !required.is_empty() {
            schema["required"] = json!(required);
        }
        schema
    };

    vec![
        ToolDefinition {
            name: "geometry_build_box".to_string(),
            description: "Build an axis-aligned B-Rep box with the dogs OCCT kernel and show it in the viewport.".to_string(),
            parameters: object(
                json!({
                    "width": number("Box size along X; must be positive."),
                    "depth": number("Box size along Y (becomes depth/height in the Y-up viewport); must be positive."),
                    "height": number("Box height along OCCT Z (viewport Y); must be positive."),
                }),
                &["width", "depth", "height"],
            ),
        },
        ToolDefinition {
            name: "geometry_build_cylinder".to_string(),
            description: "Build a B-Rep cylinder with the dogs OCCT kernel and show it in the viewport.".to_string(),
            parameters: object(
                json!({
                    "radius": number("Cylinder radius; must be positive."),
                    "height": number("Cylinder height; must be positive."),
                }),
                &["radius", "height"],
            ),
        },
        ToolDefinition {
            name: "geometry_build_sphere".to_string(),
            description: "Build a B-Rep sphere with the dogs OCCT kernel and show it in the viewport.".to_string(),
            parameters: object(
                json!({
                    "radius": number("Sphere radius; must be positive."),
                }),
                &["radius"],
            ),
        },
        ToolDefinition {
            name: "geometry_build_cone".to_string(),
            description: "Build a B-Rep cone or frustum with the dogs OCCT kernel and show it in the viewport.".to_string(),
            parameters: object(
                json!({
                    "radius": number("Base radius; must be positive."),
                    "top_radius": number("Top radius; 0 makes a point, must be smaller than radius."),
                    "height": number("Cone height; must be positive."),
                }),
                &["radius", "top_radius", "height"],
            ),
        },
        ToolDefinition {
            name: "geometry_build_torus".to_string(),
            description: "Build a B-Rep torus with the dogs OCCT kernel and show it in the viewport.".to_string(),
            parameters: object(
                json!({
                    "major_radius": number("Distance from the torus center to the tube center; must be positive."),
                    "minor_radius": number("Tube radius; must be positive and smaller than major_radius."),
                }),
                &["major_radius", "minor_radius"],
            ),
        },
        ToolDefinition {
            name: "geometry_build_plate_hole".to_string(),
            description: "Build a rectangular plate with a cylindrical through hole cut by a boolean operation and show it in the viewport.".to_string(),
            parameters: object(
                json!({
                    "width": number("Plate size along X; must be positive."),
                    "depth": number("Plate size along Y; must be positive."),
                    "height": number("Plate thickness along Z; must be positive."),
                    "hole_radius": number("Through-hole radius; must be smaller than half of min(width, depth)."),
                }),
                &["width", "depth", "height", "hole_radius"],
            ),
        },
        ToolDefinition {
            name: "viewport_set_display_mode".to_string(),
            description: "Switch the rustcoin3d viewport display mode.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "mode": {
                        "type": "string",
                        "enum": [
                            "shaded_with_edges",
                            "shaded",
                            "wireframe",
                            "hidden_line",
                            "flat",
                            "flat_with_edge"
                        ],
                        "description": "Renderer display mode.",
                    }
                },
                "required": ["mode"],
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "viewport_reset_camera".to_string(),
            description: "Reset and re-frame the rustcoin3d viewport camera around the active model.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "viewport_load_example".to_string(),
            description: "Load a bundled rustcoin3d example scene instead of the CAD model.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "scene": {
                        "type": "string",
                        "enum": ["pbr_showcase", "rotating_cube", "hello_scene"],
                        "description": "Example scene identifier.",
                    }
                },
                "required": ["scene"],
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "geometry_boolean".to_string(),
            description: "Apply a B-Rep boolean cut, fuse, or common between the active CAD model and a positioned primitive operand built with the dogs kernel.".to_string(),
            parameters: object(
                json!({
                    "operation": {
                        "type": "string",
                        "enum": ["cut", "fuse", "common"],
                        "description": "cut subtracts the operand, fuse unites it, common keeps the intersection.",
                    },
                    "operand_kind": {
                        "type": "string",
                        "enum": ["box", "cylinder", "sphere", "cone", "torus"],
                        "description": "Primitive kind of the operand tool body. Unspecified dimensions use defaults.",
                    },
                    "width": number("Operand width along X for box operands."),
                    "depth": number("Operand depth along Y for box operands."),
                    "height": number("Operand height along Z for box or cylinder operands."),
                    "radius": number("Operand radius for cylinder, sphere, and cone operands."),
                    "top_radius": number("Operand top radius for cone operands."),
                    "major_radius": number("Operand major radius for torus operands."),
                    "minor_radius": number("Operand minor radius for torus operands."),
                    "translate": {
                        "type": "array",
                        "items": { "type": "number" },
                        "minItems": 3,
                        "maxItems": 3,
                        "description": "Operand translation [x, y, z] in kernel Z-up coordinates. Defaults to [0, 0, 0].",
                    },
                    "rotate_deg": {
                        "type": "array",
                        "items": { "type": "number" },
                        "minItems": 3,
                        "maxItems": 3,
                        "description": "Operand rotation [rx, ry, rz] in degrees about the X, Y, and Z axes. Defaults to [0, 0, 0].",
                    },
                }),
                &["operation", "operand_kind"],
            ),
        },
        ToolDefinition {
            name: "geometry_transform".to_string(),
            description: "Translate and rotate the active B-Rep CAD model in kernel Z-up coordinates.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "translate": {
                        "type": "array",
                        "items": { "type": "number" },
                        "minItems": 3,
                        "maxItems": 3,
                        "description": "Translation [x, y, z] in kernel coordinates.",
                    },
                    "rotate_deg": {
                        "type": "array",
                        "items": { "type": "number" },
                        "minItems": 3,
                        "maxItems": 3,
                        "description": "Rotation [rx, ry, rz] in degrees about the X, Y, and Z axes.",
                    },
                },
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "geometry_fillet".to_string(),
            description: "Round one or more edges of the active B-Rep model with a constant-radius fillet using the dogs kernel and append a fillet feature to the history. Edge indices are 0-based positions in the active model's edge list; defaults to edge 0. Straight edges are supported; closed circular rim edges are rejected by the kernel.".to_string(),
            parameters: object(
                json!({
                    "radius": number("Fillet radius; must be positive and finite."),
                    "edges": {
                        "type": "array",
                        "items": { "type": "integer", "minimum": 0 },
                        "minItems": 1,
                        "description": "0-based edge indices of the active model to fillet. Defaults to [0].",
                    },
                }),
                &["radius"],
            ),
        },
        ToolDefinition {
            name: "file_export".to_string(),
            description: "Export the active B-Rep model to a file inside the sandbox exports directory. Requires user approval.".to_string(),
            parameters: object(
                json!({
                    "format": {
                        "type": "string",
                        "enum": ["step", "stl", "obj", "brep"],
                        "description": "Export file format.",
                    },
                    "filename": {
                        "type": "string",
                        "description": "Plain file name without path separators. The matching extension is appended when missing.",
                    },
                }),
                &["format", "filename"],
            ),
        },
        ToolDefinition {
            name: "file_import".to_string(),
            description: "Import a STEP or BREP file from the sandbox directory (relative to the sandbox root or an absolute path inside it) and show the shape in the viewport. Requires user approval.".to_string(),
            parameters: object(
                json!({
                    "path": {
                        "type": "string",
                        "description": "Path relative to the sandbox root (for example imports/part.step) or an absolute path inside it.",
                    },
                    "format": {
                        "type": "string",
                        "enum": ["step", "brep"],
                        "description": "Optional explicit import format; inferred from the extension when omitted.",
                    },
                }),
                &["path"],
            ),
        },
        ToolDefinition {
            name: "document_history".to_string(),
            description: "List the active CAD document feature history and report whether undo and redo are available.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "document_undo".to_string(),
            description: "Undo the last CAD document change and restore the previous model in the viewport.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "document_redo".to_string(),
            description: "Redo the most recently undone CAD document change and show it in the viewport.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "feature_edit".to_string(),
            description: "Edit parameters of one feature selected by 1-based index, stable id, or target_name and replay the feature chain. Provide name to rename the feature. Primitive/wedge features accept dimensions; extrude accepts plane, profile, holes, constraints, entities, hole_entities, frame, operation, height; revolve accepts plane, profile, holes, constraints, entities, hole_entities, frame, operation, axis, angle_deg; loft accepts plane, sections, frame, operation, ruled; path_sweep accepts plane, profile, holes, constraints, entities, hole_entities, path_entities, frame, path, operation, ruled; boolean features accept operation, operand_kind, operand dimensions, translate, and rotate_deg; transform features accept translate and rotate_deg; fillet accepts radius and edges; chamfer accepts distance and edges; shell accepts thickness and opening_faces; pattern accepts count, translate, rotate_deg; mirror accepts plane and keep_original; sweep accepts steps, translate, rotate_deg. If replay or verification fails, the document is left unchanged and the error names the failing feature.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "index": {
                        "type": "integer",
                        "minimum": 1,
                        "description": "1-based feature index from document_history.",
                    },
                    "id": {
                        "type": "string",
                        "description": "Stable feature id such as F-001 from document_history.",
                    },
                    "target_name": {
                        "type": "string",
                        "description": "Existing feature name used to select a feature.",
                    },
                    "name": {
                        "type": "string",
                        "description": "New unique name for the selected feature (max 64 characters).",
                    },
                    "operation": {
                        "type": "string",
                        "enum": ["cut", "fuse", "common"],
                        "description": "New boolean operation for a boolean feature, or the active-model combine mode for an extrude or revolve feature.",
                    },
                    "operand_kind": {
                        "type": "string",
                        "enum": ["box", "cylinder", "sphere", "cone", "torus"],
                        "description": "New operand primitive kind for a boolean feature.",
                    },
                    "width": number("Width along X for a primitive or boolean operand; must be positive."),
                    "depth": number("Depth along Y for a primitive or boolean operand; must be positive."),
                    "height": number("Height along Z for a primitive or boolean operand; must be positive."),
                    "radius": number("Radius for a cylinder, sphere, or cone primitive or operand; must be positive."),
                    "top_radius": number("Top radius for a cone primitive or operand."),
                    "major_radius": number("Major radius for a torus primitive or operand."),
                    "minor_radius": number("Minor radius for a torus primitive or operand."),
                    "hole_radius": number("Through-hole radius for a plate_hole primitive."),
                    "translate": {
                        "type": "array",
                        "items": { "type": "number" },
                        "minItems": 3,
                        "maxItems": 3,
                        "description": "Translation [x, y, z] in kernel coordinates for a boolean operand or transform feature.",
                    },
                    "rotate_deg": {
                        "type": "array",
                        "items": { "type": "number" },
                        "minItems": 3,
                        "maxItems": 3,
                        "description": "Rotation [rx, ry, rz] in degrees for a boolean operand or transform feature.",
                    },
                    "edges": {
                        "type": "array",
                        "items": { "type": "integer", "minimum": 0 },
                        "minItems": 1,
                        "description": "New 0-based edge indices for a fillet or chamfer feature.",
                    },
                    "distance": number("Chamfer distance; must be positive."),
                    "thickness": number("Shell wall thickness; must be positive."),
                    "opening_faces": {
                        "type": "array",
                        "items": { "type": "integer", "minimum": 0 },
                        "minItems": 1,
                        "description": "New 0-based opening face indices for a shell feature.",
                    },
                    "count": { "type": "integer", "minimum": 2, "maximum": 64, "description": "Pattern instance count." },
                    "steps": { "type": "integer", "minimum": 2, "maximum": 64, "description": "Sweep section count." },
                    "ltx": number("Wedge top X length between 0 and dx."),
                    "keep_original": { "type": "boolean", "description": "Whether a mirror feature keeps the original shape." },
                    "plane": { "type": "string", "enum": ["xy", "yz", "zx"], "description": "Mirror or sketch plane." },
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
                        "description": "New closed polygon [u, v] profile for an extrude or revolve feature.",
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
                        "description": "New closed inner hole loops [u, v] for an extrude or revolve feature; pass an empty array to remove holes.",
                    },
                    "axis": { "type": "string", "enum": ["x", "y", "z"], "description": "Revolution axis for a revolve feature." },
                    "angle_deg": number("Revolution sweep angle in degrees in (0, 360] for a revolve feature."),
                    "constraints": {
                        "type": "array",
                        "items": constraint_schema(),
                        "description": "Sketch constraints for an extrude, revolve, or path_sweep profile. Edge and vertex indices are 0-based on the normalized profile before solving.",
                    },
                    "sections": {
                        "type": "array",
                        "items": loft_section_schema(),
                        "description": "Offset sketch sections for a loft feature; provide at least two sections with strictly increasing offsets.",
                    },
                    "path": {
                        "type": "array",
                        "minItems": 2,
                        "maxItems": 64,
                        "items": {
                            "type": "array",
                            "items": { "type": "number" },
                            "minItems": 2,
                            "maxItems": 2,
                        },
                        "description": "Open planar polyline path [u, v] for a path_sweep feature.",
                    },
                    "ruled": { "type": "boolean", "description": "Whether loft or path_sweep connects sections with ruled or smoothed surfaces." },
                    "entities": {
                        "type": "array",
                        "items": { "type": "object" },
                        "description": "Sketch entities (line/arc/circle/spline objects) forming the outer loop; overrides profile when non-empty.",
                    },
                    "hole_entities": {
                        "type": "array",
                        "items": { "type": "array", "items": { "type": "object" } },
                        "description": "Hole loops defined as entity arrays; overrides holes when non-empty.",
                    },
                    "path_entities": {
                        "type": "array",
                        "items": { "type": "object" },
                        "description": "Open path entities (line/arc/open spline objects); overrides path when non-empty.",
                    },
                    "frame": {
                        "type": "object",
                        "description": "Local sketch coordinate system with origin, u_axis, and v_axis (3D vectors).",
                        "properties": {
                            "origin": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                            "u_axis": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                            "v_axis": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                        },
                        "required": ["origin", "u_axis", "v_axis"],
                        "additionalProperties": false,
                    },
                },
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "project_save".to_string(),
            description: "Save the active CAD document feature history as a project file inside the sandbox projects directory. Requires user approval.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "filename": {
                        "type": "string",
                        "description": "Plain project name without path separators; the .opuscad extension is appended when missing.",
                    },
                },
                "required": ["filename"],
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "project_load".to_string(),
            description: "Load a saved CAD project from the sandbox projects directory, replay its feature history, and show the model in the viewport. Requires user approval.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "filename": {
                        "type": "string",
                        "description": "Project file name such as part or part.opuscad, or a sandbox-relative path such as projects/part.opuscad.",
                    },
                },
                "required": ["filename"],
                "additionalProperties": false,
            }),
        },
    ]
}

pub fn tool_step_label(canonical: &str, args: &Value) -> String {
    if let Some(kind) = tool_kind(canonical) {
        return match spec_from_args(kind, args) {
            Ok(spec) => format!("Build {} with dogs kernel", spec.label()),
            Err(_) => "Build CAD solid with dogs kernel".to_string(),
        };
    }
    match canonical {
        "viewport_set_display_mode" => match read_string(args, "mode") {
            Ok(Some(mode)) => format!("Switch rustcoin3d display mode to {mode}"),
            _ => "Switch rustcoin3d display mode".to_string(),
        },
        "viewport_reset_camera" => "Reset rustcoin3d camera framing".to_string(),
        "viewport_load_example" => match read_string(args, "scene") {
            Ok(Some(scene)) => format!("Load rustcoin3d example scene '{scene}'"),
            _ => "Load rustcoin3d example scene".to_string(),
        },
        "geometry_boolean" => match parse_boolean_args(args) {
            Ok((op, operand)) => format!(
                "Boolean {} with {}",
                op.as_str(),
                operand.describe()
            ),
            Err(_) => "Apply boolean operation".to_string(),
        },
        "geometry_transform" => "Transform the active CAD model".to_string(),
        "geometry_fillet" => match parse_fillet_args(args) {
            Ok((radius, edges)) => format!("Fillet edges {:?} with radius {:.2}", edges, radius),
            Err(_) => "Fillet active CAD model edges".to_string(),
        },
        "file_export" => match read_string(args, "format") {
            Ok(Some(format)) => format!("Export CAD model as {}", format.to_ascii_uppercase()),
            _ => "Export CAD model".to_string(),
        },
        "file_import" => "Import CAD model from file".to_string(),
        "document_history" => "Inspect CAD document feature history".to_string(),
        "document_undo" => "Undo last CAD document change".to_string(),
        "document_redo" => "Redo CAD document change".to_string(),
        "feature_edit" => match parse_feature_target(args) {
            Ok(harness_cad::FeatureTarget::Index(index)) => {
                format!("Edit feature {index} and replay history")
            }
            Ok(harness_cad::FeatureTarget::Id(id)) => {
                format!("Edit feature {id} and replay history")
            }
            Ok(harness_cad::FeatureTarget::Name(name)) => {
                format!("Edit feature '{name}' and replay history")
            }
            Err(_) => "Edit CAD feature and replay history".to_string(),
        },
        "project_save" => match read_string(args, "filename") {
            Ok(Some(filename)) => format!("Save CAD project as {filename}"),
            _ => "Save CAD project".to_string(),
        },
        "project_load" => match read_string(args, "filename") {
            Ok(Some(filename)) => format!("Load CAD project {filename}"),
            _ => "Load CAD project".to_string(),
        },
        "geometry_build_wedge" => "Build wedge with dogs kernel".to_string(),
        "geometry_extrude" => "Extrude sketch profile".to_string(),
        "geometry_revolve" => "Revolve sketch profile".to_string(),
        "geometry_loft" => "Loft sketch sections".to_string(),
        "geometry_path_sweep" => "Sweep sketch profile along path".to_string(),
        "geometry_chamfer" => match read_number(args, "distance") {
            Ok(Some(distance)) => format!("Chamfer edges with distance {distance:.2}"),
            _ => "Chamfer active CAD model edges".to_string(),
        },
        "geometry_shell" => match read_number(args, "thickness") {
            Ok(Some(thickness)) => format!("Shell active solid with thickness {thickness:.2}"),
            _ => "Shell active CAD solid".to_string(),
        },
        "geometry_face_measure" => "Measure selected B-Rep face".to_string(),
        "geometry_face_shell" => match read_number(args, "thickness") {
            Ok(Some(thickness)) => {
                format!("Shell along selected face with thickness {thickness:.2}")
            }
            _ => "Shell along selected B-Rep face".to_string(),
        },
        "geometry_pattern" => "Pattern active CAD model".to_string(),
        "geometry_mirror" => match read_string(args, "plane") {
            Ok(Some(plane)) => format!("Mirror active CAD model across {plane}"),
            _ => "Mirror active CAD model".to_string(),
        },
        "geometry_sweep" => "Sweep active CAD model".to_string(),
        "query_measure" => "Measure active CAD model".to_string(),
        "query_topology" => "Inspect active model faces and edges".to_string(),
        "query_section" => match read_string(args, "axis") {
            Ok(Some(axis)) => format!("Section active model along {axis}"),
            _ => "Section active CAD model".to_string(),
        },
        "viewport_set_standard_view" => match read_string(args, "view") {
            Ok(Some(view)) => format!("Switch viewport to {view} view"),
            _ => "Switch viewport standard view".to_string(),
        },
        "viewport_capture" => "Capture viewport snapshot".to_string(),
        "parameter_set" => match (read_string(args, "name"), read_string(args, "expression")) {
            (Ok(Some(name)), Ok(Some(expression))) => {
                format!("Set parameter {name} = {expression}")
            }
            _ => "Set document parameter".to_string(),
        },
        "parameter_list" => "List document parameters".to_string(),
        "parameter_delete" => match read_string(args, "name") {
            Ok(Some(name)) => format!("Delete parameter {name}"),
            _ => "Delete document parameter".to_string(),
        },
        "feature_bind" => match read_string(args, "parameter") {
            Ok(Some(parameter)) => match read_string(args, "expression") {
                Ok(Some(expression)) => {
                    format!("Bind feature parameter {parameter} = {expression}")
                }
                _ => format!("Bind feature parameter {parameter}"),
            },
            _ => "Bind feature parameter".to_string(),
        },
        "feature_unbind" => match read_string(args, "parameter") {
            Ok(Some(parameter)) => format!("Unbind feature parameter {parameter}"),
            _ => "Unbind feature parameter".to_string(),
        },
        _ => format!("Run {}", display_tool_name(canonical)),
    }
}
