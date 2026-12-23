//! Extended tool schemas added for parametric features, queries, and viewport tools.

use harness_ai::ToolDefinition;
use serde_json::{json, Value};

use crate::tool_args::{constraint_schema, loft_section_schema};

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
    let point2 = || {
        json!({
            "type": "array",
            "items": { "type": "number" },
            "minItems": 2,
            "maxItems": 2,
        })
    };
    let sketch_entity_schema = json!({
        "type": "object",
        "properties": {
            "kind": { "type": "string", "enum": ["line", "arc", "circle", "spline"] },
            "start": point2(),
            "end": point2(),
            "center": point2(),
            "radius": { "type": "number", "exclusiveMinimum": 0 },
            "start_deg": { "type": "number" },
            "end_deg": { "type": "number" },
            "segments": { "type": "integer", "minimum": 4, "maximum": 256 },
            "points": { "type": "array", "minItems": 2, "maxItems": 64, "items": point2() },
            "closed": { "type": "boolean" },
        },
        "required": ["kind"],
        "additionalProperties": false,
    });
    let frame_schema = json!({
        "type": "object",
        "properties": {
            "origin": vec3("Local frame origin in kernel coordinates."),
            "u_axis": vec3("Local sketch X axis direction."),
            "v_axis": vec3("Local sketch Y axis direction; must be perpendicular to u_axis."),
        },
        "required": ["origin", "u_axis", "v_axis"],
        "additionalProperties": false,
    });
    let entities_schema = json!({
        "type": "array",
        "minItems": 1,
        "maxItems": 64,
        "items": sketch_entity_schema,
        "description": "Sketch entities forming the closed outer loop (line/arc chains, a circle, or a closed spline). When present, resolves to profile points and overrides profile.",
    });
    let hole_entities_schema = json!({
        "type": "array",
        "maxItems": 16,
        "items": { "type": "array", "minItems": 1, "maxItems": 64, "items": sketch_entity_schema },
        "description": "Optional hole loops defined as entity arrays; overrides holes.",
    });
    let plane_offset = number("Optional offset along the resolved sketch plane normal; shifts the local frame origin before building.");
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
            name: "geometry_extrude".to_string(),
            description: "Extrude a closed 2D sketch profile on an origin plane into a B-Rep solid as the first feature, or combine it with the active model using operation fuse (default), cut, or common. Points are [u, v] in the plane's local axes: xy uses (X, Y), yz uses (Y, Z), zx uses (Z, X). Provide 3 to 256 non-self-intersecting outer vertices; a repeated closing point is allowed. Optional holes is an array of closed inner loops lying strictly inside the outer profile (up to 16 holes); loops are cut through the full extrusion height. Optional constraints solve the outer profile before building: parallel/perpendicular/tangent reference 0-based edges, length references one edge, distance references two vertices, and angle references two edges; dimensional target values can be bound with constraint_<1-based index>_value.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": with_deflection(json!({
                    "plane": { "type": "string", "enum": ["xy", "yz", "zx"], "description": "Sketch plane through the origin." },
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
                        "description": "Closed outer polygon profile as [u, v] coordinate pairs in counter-clockwise order.",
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
                        "description": "Optional closed inner hole loops as arrays of [u, v] points strictly inside the outer profile.",
                    },
                    "constraints": {
                        "type": "array",
                        "items": constraint_schema(),
                        "description": "Optional sketch constraints solved on the outer profile before extrusion; indices are 0-based on the normalized profile.",
                    },
                    "entities": entities_schema,
                    "hole_entities": hole_entities_schema,
                    "frame": frame_schema,
                    "plane_offset": plane_offset.clone(),
                    "operation": { "type": "string", "enum": ["fuse", "cut", "common"], "description": "How to combine the extruded solid with an active model; defaults to fuse. The first feature must use fuse." },
                    "height": number("Extrusion distance along the resolved sketch plane normal; must be positive."),
                })),
                "required": ["plane", "height"],
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "geometry_revolve".to_string(),
            description: "Revolve a closed 2D sketch profile around an origin axis lying on the sketch plane into a B-Rep solid as the first feature, or combine it with the active model using operation fuse (default), cut, or common. Points are [u, v] in the plane's local axes: xy uses (X, Y), yz uses (Y, Z), zx uses (Z, X). The profile and every optional hole loop must stay on one side of the revolution axis; holes are cut through the full revolution angle. Optional constraints solve the outer profile before building; dimensional target values can be bound with constraint_<1-based index>_value.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": with_deflection(json!({
                    "plane": { "type": "string", "enum": ["xy", "yz", "zx"], "description": "Sketch plane through the origin." },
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
                        "description": "Closed outer polygon profile as [u, v] coordinate pairs.",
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
                        "description": "Optional closed inner hole loops as arrays of [u, v] points strictly inside the outer profile.",
                    },
                    "constraints": {
                        "type": "array",
                        "items": constraint_schema(),
                        "description": "Optional sketch constraints solved on the outer profile before revolution; indices are 0-based on the normalized profile.",
                    },
                    "entities": entities_schema.clone(),
                    "hole_entities": hole_entities_schema.clone(),
                    "frame": frame_schema.clone(),
                    "plane_offset": plane_offset.clone(),
                    "operation": { "type": "string", "enum": ["fuse", "cut", "common"], "description": "How to combine the revolved solid with an active model; defaults to fuse. The first feature must use fuse." },
                    "axis": { "type": "string", "enum": ["x", "y", "z"], "description": "Revolution axis lying on the sketch plane; passes through the local frame origin when frame is provided." },
                    "angle_deg": number("Sweep angle in degrees in (0, 360]; defaults to 360."),
                })),
                "required": ["plane", "axis"],
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "geometry_loft".to_string(),
            description: "Loft a solid through at least two closed 2D sketch sections placed on parallel offset planes of an origin plane, optionally combining with the active model via fuse (default), cut, or common. Each section has an offset along the plane normal, a closed [u, v] profile with the same point count and winding direction, and optional strictly-inside hole loops with matching counts. Use ruled=true for ruled surfaces between sections or false for smoothed lofting; sections must be strictly ordered by increasing offset.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": with_deflection(json!({
                    "plane": { "type": "string", "enum": ["xy", "yz", "zx"], "description": "Sketch plane whose normal offsets each section." },
                    "sections": {
                        "type": "array",
                        "minItems": 2,
                        "maxItems": 32,
                        "items": loft_section_schema(),
                        "description": "Ordered loft sections with increasing offset along the plane normal.",
                    },
                    "frame": frame_schema.clone(),
                    "plane_offset": plane_offset.clone(),
                    "operation": { "type": "string", "enum": ["fuse", "cut", "common"], "description": "How to combine the lofted solid with an active model; defaults to fuse. The first feature must use fuse." },
                    "ruled": { "type": "boolean", "description": "Use ruled surfaces between sections when true; defaults to false (smoothed loft)." },
                })),
                "required": ["plane", "sections"],
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "geometry_path_sweep".to_string(),
            description: "Sweep a closed 2D sketch profile along an open planar polyline path on an origin plane, optionally combining with the active model via fuse (default), cut, or common. Profile points [a, b] are in the cross-section frame at the path start: a runs along the in-plane left normal of the initial path tangent and b runs along the sketch plane normal; each station uses the local tangent frame. Profile constraints solve before building, holes are cut through the swept body, and ruled=true creates faceted station transitions (default smoothed).".to_string(),
            parameters: json!({
                "type": "object",
                "properties": with_deflection(json!({
                    "plane": { "type": "string", "enum": ["xy", "yz", "zx"], "description": "Sketch plane containing the path; the plane normal is the second cross-section axis." },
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
                        "description": "Closed cross-section profile [a, b] relative to each path station.",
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
                        "description": "Open polyline path [u, v] in the sketch plane's local axes.",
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
                        "description": "Optional closed inner hole loops in the cross-section frame.",
                    },
                    "constraints": {
                        "type": "array",
                        "items": constraint_schema(),
                        "description": "Optional sketch constraints solved on the cross-section profile before sweeping.",
                    },
                    "entities": entities_schema,
                    "hole_entities": hole_entities_schema,
                    "path_entities": {
                        "type": "array",
                        "minItems": 1,
                        "maxItems": 64,
                        "items": sketch_entity_schema,
                        "description": "Open path entities (line/arc/open spline); overrides path.",
                    },
                    "frame": frame_schema,
                    "plane_offset": plane_offset,
                    "operation": { "type": "string", "enum": ["fuse", "cut", "common"], "description": "How to combine the swept solid with an active model; defaults to fuse. The first feature must use fuse." },
                    "ruled": { "type": "boolean", "description": "Use ruled station transitions when true; defaults to false (smoothed sweep)." },
                })),
                "required": ["plane"],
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
            name: "geometry_face_measure".to_string(),
            description: "Measure one selected B-Rep face of the active model (area, centroid, bounding box, boundary edges). Targets either the interactive selection_id, an explicit 0-based face_id, or the current active viewport selection. Fails closed when the selection is missing or belongs to an older document revision.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "selection_id": { "type": "string", "description": "Selection id from the viewport selection context (sel:<document>:<revision>:<node>:<face>)." },
                    "face_id": { "type": "integer", "minimum": 0, "description": "Explicit 0-based B-Rep face index; when omitted the active selection is used." },
                },
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "geometry_face_shell".to_string(),
            description: "Hollow the active solid by shelling it and opening exactly the selected face. Accepts the interactive selection_id, an explicit 0-based face_id, or the current active viewport selection; fails closed when the selection is missing or stale for the current document revision.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "selection_id": { "type": "string", "description": "Selection id from the viewport selection context." },
                    "face_id": { "type": "integer", "minimum": 0, "description": "Explicit 0-based B-Rep face index; when omitted the active selection is used." },
                    "thickness": number("Wall thickness; must be positive and finite."),
                },
                "required": ["thickness"],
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
        ToolDefinition {
            name: "parameter_set".to_string(),
            description: "Add or update a named document parameter expression and replay bound feature dimensions. Expressions support numbers, + - * / ^, parentheses, constant pi, functions sqrt, abs, sin, cos, tan, floor, ceil, round, min, max, pow, and references to other document parameters. Changing a parameter re-evaluates all feature bindings and rebuilds the model atomically.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Parameter name: a letter or underscore followed by letters, digits, or underscores." },
                    "expression": { "type": "string", "description": "Expression such as 4 / 2, width * 0.5, or sqrt(area)." },
                },
                "required": ["name", "expression"],
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "parameter_list".to_string(),
            description: "List document parameters with their expressions and evaluated values, plus feature parameter bindings.".to_string(),
            parameters: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        },
        ToolDefinition {
            name: "parameter_delete".to_string(),
            description: "Delete a named document parameter when no other parameter or feature binding references it.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Existing parameter name to delete." },
                },
                "required": ["name"],
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "feature_bind".to_string(),
            description: "Bind one feature parameter to an expression over document parameters so every parameter change re-evaluates the value and replays the feature chain. Scalar parameters: width, depth, height, radius, top_radius, major_radius, minor_radius, hole_radius, distance, thickness, ltx, angle_deg. Vector components (boolean/transform/pattern/sweep): translate_x, translate_y, translate_z, rotate_x, rotate_y, rotate_z. Integer parameters (pattern count, sweep steps): count, steps; expressions must evaluate to whole numbers. Revolve axis selector: axis, where 1 = x, 2 = y, 3 = z. Sketch constraint dimensions (extrude/revolve/path_sweep): constraint_<1-based index>_value, valid only for length, distance, or angle constraints. A bound feature parameter cannot be changed with feature_edit until unbound.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "index": { "type": "integer", "minimum": 1, "description": "1-based feature history index." },
                    "id": { "type": "string", "description": "Stable feature id such as F-001." },
                    "target_name": { "type": "string", "description": "Assigned feature name." },
                    "parameter": { "type": "string", "description": "Feature parameter name to bind, such as width, translate_x, count, or axis." },
                    "expression": { "type": "string", "description": "Expression over document parameters or numeric literals." },
                },
                "required": ["parameter", "expression"],
                "additionalProperties": false,
            }),
        },
        ToolDefinition {
            name: "feature_unbind".to_string(),
            description: "Remove a feature parameter binding, freezing its current evaluated value into the feature literal before replaying.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "index": { "type": "integer", "minimum": 1, "description": "1-based feature history index." },
                    "id": { "type": "string", "description": "Stable feature id such as F-001." },
                    "target_name": { "type": "string", "description": "Assigned feature name." },
                    "parameter": { "type": "string", "description": "Feature parameter name to unbind." },
                },
                "required": ["parameter"],
                "additionalProperties": false,
            }),
        },
    ]
}
