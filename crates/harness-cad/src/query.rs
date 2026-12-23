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

use crate::evidence::Measurement;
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

/// Measure one B-Rep face by 0-based face index: exact surface area, boundary
/// loop counts, tessellated centroid, and bounding box in kernel coordinates.
pub fn face_report(shape: &TopoShape, face_id: usize, deflection: f64) -> Result<String, String> {
    let faces = faces_of(shape);
    let Some(face) = faces.get(face_id) else {
        return Err(format!(
            "face index {face_id} out of range; active model has {} faces (0..{})",
            faces.len(),
            faces.len().saturating_sub(1)
        ));
    };
    let area = brep_gprop::surface_area(face, deflection);
    if !area.is_finite() || area <= 0.0 {
        return Err(format!("face {face_id} has no measurable surface area"));
    }
    let wires = wires_of_face(face);
    let boundary_edges: usize = wires.iter().map(|wire| edges_of_wire(wire).len()).sum();
    let (min, max) = shape_bounds(face)?;
    let (vertices, triangles) = occt_topo::wireframe::face_to_triangles(face, deflection.max(0.01));
    let mut tri_area = 0.0f64;
    let mut centroid = [0.0f64; 3];
    for triangle in &triangles {
        let (Some(a), Some(b), Some(c)) = (
            vertices.get(triangle.n0),
            vertices.get(triangle.n1),
            vertices.get(triangle.n2),
        ) else {
            continue;
        };
        let ab = [b.x() - a.x(), b.y() - a.y(), b.z() - a.z()];
        let ac = [c.x() - a.x(), c.y() - a.y(), c.z() - a.z()];
        let cross = [
            ab[1] * ac[2] - ab[2] * ac[1],
            ab[2] * ac[0] - ab[0] * ac[2],
            ab[0] * ac[1] - ab[1] * ac[0],
        ];
        let patch = 0.5
            * (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        if !patch.is_finite() || patch <= 0.0 {
            continue;
        }
        tri_area += patch;
        centroid[0] += (a.x() + b.x() + c.x()) / 3.0 * patch;
        centroid[1] += (a.y() + b.y() + c.y()) / 3.0 * patch;
        centroid[2] += (a.z() + b.z() + c.z()) / 3.0 * patch;
    }
    if tri_area > 0.0 {
        centroid = [
            centroid[0] / tri_area,
            centroid[1] / tri_area,
            centroid[2] / tri_area,
        ];
    } else {
        centroid = [
            (min[0] + max[0]) * 0.5,
            (min[1] + max[1]) * 0.5,
            (min[2] + max[2]) * 0.5,
        ];
    }
    Ok(format!(
        "face_id: {face_id}\nface_area: {area:.3}\nface_centroid: [{:.3}, {:.3}, {:.3}]\nface_bbox_min: [{:.3}, {:.3}, {:.3}]\nface_bbox_max: [{:.3}, {:.3}, {:.3}]\nface_wires: {}\nface_boundary_edges: {boundary_edges}\nfaces_total: {}\nface_triangles: {}\nface_mesh_area: {:.3}\nquery: ok",
        centroid[0],
        centroid[1],
        centroid[2],
        min[0],
        min[1],
        min[2],
        max[0],
        max[1],
        max[2],
        wires.len(),
        faces.len(),
        triangles.len(),
        tri_area
    ))
}

/// Parse face metric lines from a [`face_report`] into structured evidence
/// measurements, optionally prefixed (for example `before_` / `after_`).
pub fn face_measurements(report: &str, prefix: &str) -> Vec<Measurement> {
    let mut measurements = Vec::new();
    for line in report.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim();
        if !matches!(
            key,
            "face_id"
                | "face_area"
                | "face_wires"
                | "face_boundary_edges"
                | "face_triangles"
                | "face_mesh_area"
        ) {
            continue;
        }
        let Ok(number) = value.trim().parse::<f64>() else {
            continue;
        };
        if !number.is_finite() {
            continue;
        }
        measurements.push(Measurement {
            name: format!("{prefix}{key}"),
            value: number,
            unit: if key == "face_area" || key == "face_mesh_area" {
                "document_unit^2".to_string()
            } else {
                String::new()
            },
            expected: None,
            tolerance: None,
            method: "brep_face_query".to_string(),
        });
    }
    measurements
}

/// Parse whole-shape volume and surface area from [`measure_shape`] output
/// into evidence measurements with an optional prefix.
pub fn shape_measurements(report: &str, unit: &str, prefix: &str) -> Vec<Measurement> {
    let mut measurements = Vec::new();
    for line in report.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim();
        if !matches!(key, "volume" | "surface_area") {
            continue;
        }
        let Ok(number) = value.trim().parse::<f64>() else {
            continue;
        };
        if !number.is_finite() {
            continue;
        }
        measurements.push(Measurement {
            name: format!("{prefix}{key}"),
            value: number,
            unit: if key == "surface_area" {
                format!("{unit}^2")
            } else {
                unit.to_string()
            },
            expected: None,
            tolerance: None,
            method: "brep_gprop".to_string(),
        });
    }
    measurements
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
