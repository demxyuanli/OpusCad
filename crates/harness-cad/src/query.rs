//! Read-only measurement, topology, and section queries over active B-Rep shapes.

use occt_core::gp::GpPnt;
use occt_topo::bbox_from_geometry::shape_bbox;
use occt_topo::brep_algo_api_section::section;
use occt_topo::brep_gprop;
use occt_topo::brep_measure;
use occt_topo::brep_tool::BRepTool;
use occt_topo::primitives::BRepPrimBox;
use occt_topo::shape::{Edge, TopoShape};
use occt_topo::topo_tools::{edges_of, edges_of_wire, faces_of, vertices_of, wires_of_face};

use crate::model::BuildMeta;

fn shape_bounds(shape: &TopoShape) -> Result<([f64; 3], [f64; 3]), String> {
    let bbox = shape_bbox(shape);
    match bbox.get() {
        Some((xmin, xmax, ymin, ymax, zmin, zmax)) => Ok(([xmin, ymin, zmin], [xmax, ymax, zmax])),
        None => Err("shape has no measurable bounding box".to_string()),
    }
}

/// Measure volume, area, centroid, and bounding box of the active shape.
pub fn measure_shape(shape: &TopoShape, deflection: f64, meta: &BuildMeta) -> Result<String, String> {
    let props = brep_gprop::shape_mass_properties(shape, deflection);
    let (min, max) = shape_bounds(shape)?;
    let faces = faces_of(shape).len();
    let edges = edges_of(shape).len();
    let vertices = vertices_of(shape).len();
    Ok(format!(
        "shape: {}\nvolume: {:.3}\nsurface_area: {:.3}\ncentroid: [{:.3}, {:.3}, {:.3}]\nbbox: {:.2} x {:.2} x {:.2}\nbbox_min: [{:.2}, {:.2}, {:.2}]\nbbox_max: [{:.2}, {:.2}, {:.2}]\ntopology: F {} / E {} / V {}\nmeasure: ok",
        meta.label,
        props.volume,
        props.area,
        props.center.x(),
        props.center.y(),
        props.center.z(),
        max[0] - min[0],
        max[1] - min[1],
        max[2] - min[2],
        min[0],
        min[1],
        min[2],
        max[0],
        max[1],
        max[2],
        faces,
        edges,
        vertices,
    ))
}

/// Describe an edge's curve family and whether it is closed.
fn edge_kind(edge: &Edge) -> String {
    let Some(curve) = BRepTool::edge_curve(edge) else {
        return "kind=unknown".to_string();
    };
    let kind = if curve.gp_line().is_some() {
        "line".to_string()
    } else if let Some(radius) = curve.circle_radius() {
        format!("circle r={radius:.3}")
    } else if curve.gp_ellipse().is_some() {
        "ellipse".to_string()
    } else {
        "curve".to_string()
    };
    if curve.is_closed() {
        format!("{kind} closed")
    } else {
        kind
    }
}

/// List face and edge indices with basic geometry so the agent can target features.
pub fn topology_report(shape: &TopoShape, limit: usize) -> String {
    let faces = faces_of(shape);
    let edges = edges_of(shape);
    let vertices = vertices_of(shape);
    let limit = limit.clamp(1, 200);
    let mut lines = vec![
        format!(
            "topology: F {} / E {} / V {}",
            faces.len(),
            edges.len(),
            vertices.len()
        ),
        format!("faces_total: {}", faces.len()),
        format!("edges_total: {}", edges.len()),
        format!("vertices_total: {}", vertices.len()),
    ];
    let face_limit = faces.len().min(limit);
    for (index, face) in faces.iter().take(face_limit).enumerate() {
        let wire_edges: usize = wires_of_face(face)
            .iter()
            .map(|wire| edges_of_wire(wire).len())
            .sum();
        lines.push(format!("face {index}: boundary_edges={wire_edges}"));
    }
    let edge_limit = edges.len().min(limit);
    for (index, edge) in edges.iter().take(edge_limit).enumerate() {
        let length = brep_measure::edge_length(edge);
        lines.push(format!(
            "edge {index}: length={length:.3} {}",
            edge_kind(edge)
        ));
    }
    if faces.len() > face_limit {
        lines.push(format!(
            "faces_truncated: {} omitted",
            faces.len() - face_limit
        ));
    }
    if edges.len() > edge_limit {
        lines.push(format!(
            "edges_truncated: {} omitted",
            edges.len() - edge_limit
        ));
    }
    lines.push("query: ok".to_string());
    lines.join("\n")
}

/// Intersect the active shape with an axis-aligned plane and report the section result.
pub fn section_report(shape: &TopoShape, axis: &str, position: f64) -> Result<String, String> {
    if !position.is_finite() {
        return Err("section position must be a finite number".to_string());
    }
    let axis_key = axis.trim().to_ascii_lowercase();
    let (min, max) = shape_bounds(shape)?;
    let span = (0..3)
        .map(|index| (max[index] - min[index]).abs())
        .fold(0.0, f64::max)
        .max(1.0);
    let pad = span * 2.0;
    let half = (span * 0.001).max(1e-4);
    let center = match axis_key.as_str() {
        "x" => [position, (min[1] + max[1]) * 0.5, (min[2] + max[2]) * 0.5],
        "y" => [(min[0] + max[0]) * 0.5, position, (min[2] + max[2]) * 0.5],
        "z" => [(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5, position],
        other => {
            return Err(format!(
                "section axis must be x, y, or z, got '{other}'"
            ))
        }
    };
    let (hx, hy, hz) = match axis_key.as_str() {
        "x" => (half, pad * 2.0, pad * 2.0),
        "y" => (pad * 2.0, half, pad * 2.0),
        _ => (pad * 2.0, pad * 2.0, half),
    };
    let cutter = BRepPrimBox::make_box_corner(
        &GpPnt::new(center[0] - hx, center[1] - hy, center[2] - hz),
        &GpPnt::new(center[0] + hx, center[1] + hy, center[2] + hz),
    );
    let cutter_shape: TopoShape = cutter.solid.into();
    let result = section(shape, &cutter_shape)?;
    let section_edges = edges_of(&result);
    if section_edges.is_empty() {
        return Err(format!(
            "section plane {axis_key}={position:.3} does not intersect the active model"
        ));
    }
    let total_length: f64 = section_edges
        .iter()
        .map(brep_measure::edge_length)
        .sum();
    Ok(format!(
        "section: axis={} position={:.3}\nsection_edges: {}\nsection_length: {:.3}\nquery: ok",
        axis_key,
        position,
        section_edges.len(),
        total_length
    ))
}
