//! Extended tool schemas added for parametric features, queries, and viewport tools.

use harness_ai::ToolDefinition;
use serde_json::{json, Value};

pub fn extra_tool_definitions() -> Vec<ToolDefinition> {
    let number = |description: &str| json!({ "type": "number", "description": description });
    let vec3 = |description: &str| {
        json!({
            "type": "array",
            "items": { "type": "number" },
            "minItems": 3,
            "maxItems": 3,
            "description": description,
        })
    };
    let deflection = json!({
        "type": "number",
        "description": "Tessellation deflection in (0, 1]; defaults to 0.05.",
    });
    let with_deflection = |mut properties: Value| -> Value {
        if let Some(map) = properties.as_object_mut() {
            map.insert("deflection".to_string(), deflection.clone());
        }
        properties
    };
    vec![
        ToolDefinition {
            name: "geometry_build_wedge".to_string(),
            description: "Build a right-angular wedge primitive with the dogs MakeWedge kernel as the first feature.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": with_deflection(json!({
                    "dx": number("Wedge extent along X; must be positive."),
                    "dy": number("Wedge extent along Y; must be positive."),
                    "dz": number("Wedge height along Z; must be positive."),
                    "ltx": number("Top X length between 0 and dx; defaults to 2.0."),
                })),
                "required": ["dx", "dy", "dz"],
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "geometry_chamfer".to_string(),
            description: "Bevel one or more edges of the active B-Rep model with a constant distance using MakeChamfer and append a chamfer feature. Edge indices are 0-based from query_topology. Straight edges are supported; closed circular rim edges are rejected by the kernel.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "distance": number("Chamfer distance; must be positive and finite."),
                    "edges": {
                        "type": "array",
                        "items": { "type": "integer", "minimum": 0 },
                        "minItems": 1,
                        "description": "0-based edge indices of the active model to chamfer.",
                    },
                },
                "required": ["distance", "edges"],
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "geometry_shell".to_string(),
            description: "Hollow the active solid with a wall thickness and opening faces using BRepOffsetAPI_MakeThickSolid. Face indices are 0-based from query_topology.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "thickness": number("Wall thickness; must be positive and finite."),
                    "opening_faces": {
                        "type": "array",
                        "items": { "type": "integer", "minimum": 0 },
                        "minItems": 1,
                        "description": "0-based face indices removed to open the shell.",
                    },
                },
                "required": ["thickness", "opening_faces"],
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "geometry_pattern".to_string(),
            description: "Create a fused pattern of the active shape by repeating transformed copies.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "count": { "type": "integer", "minimum": 2, "maximum": 64, "description": "Total instances including the original." },
                    "translate": vec3("Per-step translation [x, y, z] in kernel coordinates."),
                    "rotate_deg": vec3("Per-step rotation [rx, ry, rz] in degrees."),
                },
                "required": ["count"],
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "geometry_mirror".to_string(),
            description: "Mirror the active shape across an origin plane. Optionally fuse the original with the mirrored copy.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "plane": { "type": "string", "enum": ["xy", "yz", "zx"], "description": "Mirror plane through the origin." },
                    "keep_original": { "type": "boolean", "description": "When true, fuse the original and mirrored shapes; defaults to false." },
                },
                "required": ["plane"],
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "geometry_sweep".to_string(),
            description: "Sweep the active shape by fusing a sequence of transformed copies along a translation or rotation path.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "steps": { "type": "integer", "minimum": 2, "maximum": 64, "description": "Total copied sections including the original." },
                    "translate": vec3("Per-step translation [x, y, z] in kernel coordinates."),
                    "rotate_deg": vec3("Per-step rotation [rx, ry, rz] in degrees."),
                },
                "required": ["steps"],
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "query_measure".to_string(),
            description: "Measure volume, surface area, centroid, bounding box, and topology counts of the active model.".to_string(),
            parameters: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        },
        ToolDefinition {
            name: "query_topology".to_string(),
            description: "List face and edge indices with edge lengths and boundary counts for the active model.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200, "description": "Maximum faces and edges to list; defaults to 64." },
                },
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "query_section".to_string(),
            description: "Slice the active model with an axis-aligned plane and report section edges and total length.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "axis": { "type": "string", "enum": ["x", "y", "z"], "description": "Plane normal axis." },
                    "position": number("Plane coordinate along the axis in kernel units."),
                },
                "required": ["axis", "position"],
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "viewport_set_standard_view".to_string(),
            description: "Switch the rustcoin3d viewport camera to a standard view preset.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "view": {
                        "type": "string",
                        "enum": ["top", "bottom", "front", "back", "left", "right", "iso"],
                        "description": "Standard camera view.",
                    },
                },
                "required": ["view"],
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "viewport_capture".to_string(),
            description: "Render the active viewport to a PNG capture inside the sandbox exports directory for visual inspection.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "width": { "type": "integer", "minimum": 64, "maximum": 2048, "description": "Capture width in pixels; defaults to 480." },
                    "height": { "type": "integer", "minimum": 64, "maximum": 2048, "description": "Capture height in pixels; defaults to 360." },
                },
                "additionalProperties": false,
            }),
        },
    ]
}
