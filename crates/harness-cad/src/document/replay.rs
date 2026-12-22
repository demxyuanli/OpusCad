//! Parametric feature replay: turns a feature program into a B-Rep shape and metadata.

use std::path::Path;

use occt_core::gp::{GpPnt, GpVec};
use occt_core::kernel::geomabs::JoinType;
use occt_topo::abs::Orientation;
use occt_topo::bop_builder::{boolean, BoolOp};
use occt_topo::brep_fillet_api::MakeChamfer;
use occt_topo::brep_offset::Mode;
use occt_topo::brep_offset_api_make_offset_shape::BRepOffsetApiMakeOffsetShape;
use occt_topo::primitives::{
    BRepPrimBox, BRepPrimCone, BRepPrimCylinder, BRepPrimSphere, BRepPrimTorus, MakeWedge,
};
use occt_topo::shape::{Face, TopoShape};
use occt_topo::shape_ops::{translated_copy, transformed_copy};
use occt_topo::topo_tools::{edges_of, faces_of};
use occt_topo::topopebrep::tool::SurfaceAdaptor;

use crate::feature::{
    build_mirror_transform, build_transform, is_identity_transform, validate_chamfer,
    validate_fillet, validate_multi_transform, validate_shell, validate_wedge, Feature,
};
use crate::io::{import_shape, ImportFormat};
use crate::model::{shape_from_spec, BuildMeta};
use crate::spec::{CadKind, CadSpec};

use super::support::{feature_error, fuse_copy, resolve_relative_import, BOOL_TOL};
use super::CadDocument;

pub(super) struct Replayed {
    pub(super) base_shape: TopoShape,
    pub(super) shape: TopoShape,
    pub(super) spec: CadSpec,
    pub(super) meta: BuildMeta,
}

/// Reject closed circular rim edges before calling the kernel fillet/chamfer,
/// whose circular-spine builder does not produce a verified solid yet.
fn reject_closed_circular_edges(
    op: &str,
    all_edges: &[occt_topo::shape::Edge],
    edges: &[usize],
) -> Result<(), String> {
    for index in edges {
        let Some(edge) = all_edges.get(*index) else {
            continue;
        };
        let Some(curve) = occt_topo::brep_tool::BRepTool::edge_curve(edge) else {
            continue;
        };
        if curve.is_closed() && curve.circle_radius().is_some() {
            return Err(format!(
                "{op} edge {index} is a closed circular rim; the kernel's {op} does not support closed circular edges. Select straight edges instead of retrying circular rims."
            ));
        }
    }
    Ok(())
}

fn face_outward_normal(face: &Face) -> Result<[f64; 3], String> {
    let adaptor = SurfaceAdaptor::of_face_restricted(face);
    if adaptor.surface().is_none() {
        return Err("shell opening face has no surface".to_string());
    }
    let u = (adaptor.first_u_parameter() + adaptor.last_u_parameter()) * 0.5;
    let v = (adaptor.first_v_parameter() + adaptor.last_v_parameter()) * 0.5;
    let (_, du, dv) = adaptor
        .d1(u, v)
        .ok_or_else(|| "shell opening face normal is undefined".to_string())?;
    let mut normal = [
        du.y() * dv.z() - du.z() * dv.y(),
        du.z() * dv.x() - du.x() * dv.z(),
        du.x() * dv.y() - du.y() * dv.x(),
    ];
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    if !length.is_finite() || length < 1e-12 {
        return Err("shell opening face normal is degenerate".to_string());
    }
    for value in &mut normal {
        *value /= length;
    }
    if face.0.orientation() == Orientation::Reversed {
        for value in &mut normal {
            *value = -*value;
        }
    }
    Ok(normal)
}

fn primitive_shell_inner(spec: &CadSpec, thickness: f64) -> Result<TopoShape, String> {
    let t = thickness;
    match spec.kind {
        CadKind::Box => {
            if spec.width <= 2.0 * t || spec.depth <= 2.0 * t || spec.height <= 2.0 * t {
                return Err("shell thickness is too large for the box dimensions".to_string());
            }
            let inner = BRepPrimBox::make_box_corner(
                &GpPnt::new(t, t, t),
                &GpPnt::new(spec.width - t, spec.depth - t, spec.height - t),
            );
            Ok(inner.solid.into())
        }
        CadKind::Cylinder => {
            let radius = spec.radius - t;
            let height = spec.height - 2.0 * t;
            if radius <= 0.0 || height <= 0.0 {
                return Err("shell thickness is too large for the cylinder dimensions".to_string());
            }
            let shape: TopoShape = BRepPrimCylinder::make_cylinder(radius, height).solid.into();
            translated_copy(&shape, &GpVec::new(0.0, 0.0, t))
        }
        CadKind::Sphere => {
            let radius = spec.radius - t;
            if radius <= 0.0 {
                return Err("shell thickness is too large for the sphere radius".to_string());
            }
            Ok(BRepPrimSphere::make_sphere(radius).solid.into())
        }
        CadKind::Cone => {
            let radius = spec.radius - t;
            let top_radius = (spec.top_radius - t).max(0.0);
            let height = spec.height - 2.0 * t;
            if radius <= 0.0 || height <= 0.0 {
                return Err("shell thickness is too large for the cone dimensions".to_string());
            }
            let shape: TopoShape =
                BRepPrimCone::make_cone_radii(radius, top_radius, height).solid.into();
            translated_copy(&shape, &GpVec::new(0.0, 0.0, t))
        }
        CadKind::Torus => {
            let minor = spec.minor_radius - t;
            if minor <= 0.0 {
                return Err("shell thickness is too large for the torus tube radius".to_string());
            }
            Ok(BRepPrimTorus::make_torus(spec.major_radius, minor).solid.into())
        }
        CadKind::PlateHole => Err("shell on a plate with hole requires an offset kernel".to_string()),
    }
}

fn shape_bounds3(shape: &TopoShape) -> Result<([f64; 3], [f64; 3]), String> {
    let bbox = occt_topo::bbox_from_geometry::shape_bbox(shape);
    let Some((xmin, xmax, ymin, ymax, zmin, zmax)) = bbox.get() else {
        return Err("shell shape has no bounding box".to_string());
    };
    Ok(([xmin, ymin, zmin], [xmax, ymax, zmax]))
}

fn opening_cutter(
    shape: &TopoShape,
    inner: &TopoShape,
    normal: [f64; 3],
    margin: f64,
) -> Result<TopoShape, String> {
    let mut axis = 0usize;
    for index in 1..3 {
        if normal[index].abs() > normal[axis].abs() {
            axis = index;
        }
    }
    if normal[axis].abs() < 0.999 {
        return Err("shell opening face normal must be axis-aligned".to_string());
    }
    let (outer_min, outer_max) = shape_bounds3(shape)?;
    let (inner_min, inner_max) = shape_bounds3(inner)?;
    let mut low = [inner_min[0] - margin, inner_min[1] - margin, inner_min[2] - margin];
    let mut high = [inner_max[0] + margin, inner_max[1] + margin, inner_max[2] + margin];
    if normal[axis] > 0.0 {
        low[axis] = inner_max[axis] - margin;
        high[axis] = outer_max[axis] + margin;
    } else {
        low[axis] = outer_min[axis] - margin;
        high[axis] = inner_min[axis] + margin;
    }
    if low[0] >= high[0] || low[1] >= high[1] || low[2] >= high[2] {
        return Err("shell opening cutter is degenerate".to_string());
    }
    let cutter = BRepPrimBox::make_box_corner(
        &GpPnt::new(low[0], low[1], low[2]),
        &GpPnt::new(high[0], high[1], high[2]),
    );
    Ok(cutter.solid.into())
}

impl CadDocument {
    pub(super) fn replay(
        features: &[Feature],
        deflection: f64,
        import_root: Option<&Path>,
        cached_import_shape: Option<&TopoShape>,
    ) -> Result<Replayed, String> {
        if !(deflection.is_finite() && deflection > 0.0 && deflection <= 1.0) {
            return Err(format!(
                "parameter deflection must be in (0, 1], got {deflection}"
            ));
        }
        let Some(first) = features.first() else {
            return Err("feature history is empty".to_string());
        };
        let (base_shape, mut spec, mut meta) = match first {
            Feature::Primitive { spec } => {
                spec.validate()
                    .map_err(|err| feature_error(1, first, &err))?;
                let shape =
                    shape_from_spec(spec).map_err(|err| feature_error(1, first, &err))?;
                if occt_topo::topo_tools::faces_of(&shape).is_empty() {
                    return Err(feature_error(
                        1,
                        first,
                        &format!("building {} returned no faces", spec.label()),
                    ));
                }
                let meta = BuildMeta::from_spec(spec);
                (shape, *spec, meta)
            }
            Feature::Wedge { dx, dy, dz, ltx } => {
                validate_wedge(*dx, *dy, *dz, *ltx)
                    .map_err(|err| feature_error(1, first, &err))?;
                let mut make = MakeWedge::new_right_angular(*dx, *dy, *dz, *ltx);
                let solid = make.solid().ok_or_else(|| {
                    feature_error(1, first, "wedge construction produced no solid")
                })?;
                let shape: TopoShape = solid.into();
                if faces_of(&shape).is_empty() {
                    return Err(feature_error(1, first, "wedge produced no faces"));
                }
                let mut spec = CadSpec::for_kind(CadKind::Box);
                spec.width = *dx;
                spec.depth = *dy;
                spec.height = *dz;
                spec.deflection = deflection;
                let meta = BuildMeta {
                    kind: "wedge".to_string(),
                    title: "Wedge".to_string(),
                    source: "dogs: BRepPrimAPI_MakeWedge".to_string(),
                    label: format!("Wedge {dx:.2} x {dy:.2} x {dz:.2} ltx={ltx:.2}"),
                };
                (shape, spec, meta)
            }
            Feature::Import {
                label,
                source,
                kind,
                title,
                path,
                format,
            } => {
                let meta = BuildMeta {
                    kind: kind.clone(),
                    title: title.clone(),
                    source: source.clone(),
                    label: label.clone(),
                };
                let shape = if let Some(cached) = cached_import_shape {
                    cached.clone()
                } else {
                    let relative = path.as_deref().ok_or_else(|| {
                        feature_error(1, first, "import feature has no stored source path")
                    })?;
                    let root = import_root.ok_or_else(|| {
                        feature_error(1, first, "no import directory is available for replay")
                    })?;
                    let resolved = resolve_relative_import(root, relative)
                        .map_err(|err| feature_error(1, first, &err))?;
                    let parsed_format = match format.as_deref() {
                        Some(text) => Some(ImportFormat::parse(text).ok_or_else(|| {
                            feature_error(1, first, &format!("unknown import format: {text}"))
                        })?),
                        None => None,
                    };
                    let imported = import_shape(&resolved, parsed_format)
                        .map_err(|err| feature_error(1, first, &err))?;
                    imported.shape
                };
                let mut base_spec = CadSpec::for_kind(CadKind::Box);
                base_spec.deflection = deflection;
                (shape, base_spec, meta)
            }
            other => {
                return Err(feature_error(
                    1,
                    other,
                    "the first feature must be a primitive or an import",
                ));
            }
        };

        let mut shape = base_shape.clone();
        for (offset, feature) in features.iter().enumerate().skip(1) {
            let position = offset + 1;
            match feature {
                Feature::Primitive { .. } => {
                    return Err(feature_error(
                        position,
                        feature,
                        "primitive features are only allowed as the first feature; use a boolean operand to add material",
                    ));
                }
                Feature::Wedge { .. } => {
                    return Err(feature_error(
                        position,
                        feature,
                        "wedge features are only allowed as the first feature",
                    ));
                }
                Feature::Import { .. } => {
                    return Err(feature_error(
                        position,
                        feature,
                        "import features are only allowed as the first feature",
                    ));
                }
                Feature::Boolean { operation, operand } => {
                    let tool = operand
                        .shape()
                        .map_err(|err| feature_error(position, feature, &err))?;
                    let result = boolean(&shape, &tool, operation.to_occt(), BOOL_TOL)
                        .map_err(|err| feature_error(position, feature, &err))?;
                    if result.faces.is_empty() {
                        return Err(feature_error(
                            position,
                            feature,
                            &format!(
                                "boolean {} produced no faces; the operands may not intersect",
                                operation.as_str()
                            ),
                        ));
                    }
                    shape = result.shape;
                    let label = format!(
                        "{} {} {}",
                        meta.label,
                        operation.symbol(),
                        operand.describe()
                    );
                    meta = BuildMeta {
                        kind: format!("boolean_{}", operation.as_str()),
                        title: operation.title().to_string(),
                        source: operation.source().to_string(),
                        label,
                    };
                }
                Feature::Transform {
                    translate,
                    rotate_deg,
                } => {
                    if is_identity_transform(translate, rotate_deg) {
                        return Err(feature_error(
                            position,
                            feature,
                            "transform requires a non-zero translate or rotate_deg",
                        ));
                    }
                    let trsf = build_transform(translate, rotate_deg)
                        .map_err(|err| feature_error(position, feature, &err))?;
                    let moved = transformed_copy(&shape, &trsf)
                        .map_err(|err| feature_error(position, feature, &err))?;
                    if occt_topo::topo_tools::faces_of(&moved).is_empty() {
                        return Err(feature_error(
                            position,
                            feature,
                            "transform produced no faces",
                        ));
                    }
                    shape = moved;
                    let base = meta.label.trim_end_matches(" (transformed)").to_string();
                    meta.label = format!("{base} (transformed)");
                }
                Feature::Fillet { radius, edges } => {
                    validate_fillet(*radius, edges)
                        .map_err(|err| feature_error(position, feature, &err))?;
                    let all_edges = edges_of(&shape);
                    for index in edges {
                        if *index >= all_edges.len() {
                            return Err(feature_error(
                                position,
                                feature,
                                &format!(
                                    "fillet edge index {index} is out of range; the shape has {} edge(s)",
                                    all_edges.len()
                                ),
                            ));
                        }
                    }
                    reject_closed_circular_edges("fillet", &all_edges, edges)
                        .map_err(|err| feature_error(position, feature, &err))?;
                    let filleted = occt_topo::fillet_edge::fillet_edge_chain(&shape, edges, *radius)
                        .map_err(|err| feature_error(position, feature, &err))?;
                    if occt_topo::topo_tools::faces_of(&filleted).is_empty() {
                        return Err(feature_error(
                            position,
                            feature,
                            "fillet produced no faces",
                        ));
                    }
                    shape = filleted;
                    meta = BuildMeta {
                        kind: "fillet".to_string(),
                        title: "Fillet".to_string(),
                        source: "dogs: BRepFilletAPI_MakeFillet".to_string(),
                        label: format!("{} (fillet r={:.2})", meta.label, radius),
                    };
                }
                Feature::Chamfer { distance, edges } => {
                    validate_chamfer(*distance, edges)
                        .map_err(|err| feature_error(position, feature, &err))?;
                    let all_edges = edges_of(&shape);
                    for index in edges {
                        if *index >= all_edges.len() {
                            return Err(feature_error(
                                position,
                                feature,
                                &format!(
                                    "chamfer edge index {index} is out of range; the shape has {} edge(s)",
                                    all_edges.len()
                                ),
                            ));
                        }
                    }
                    reject_closed_circular_edges("chamfer", &all_edges, edges)
                        .map_err(|err| feature_error(position, feature, &err))?;
                    let mut chamfer = MakeChamfer::new(&shape);
                    for index in edges {
                        chamfer
                            .add_with_dist(*distance, &all_edges[*index])
                            .map_err(|err| feature_error(position, feature, &err))?;
                    }
                    chamfer
                        .build()
                        .map_err(|err| feature_error(position, feature, &err))?;
                    let chamfered = chamfer
                        .shape()
                        .cloned()
                        .ok_or_else(|| feature_error(position, feature, "chamfer produced no shape"))?;
                    if faces_of(&chamfered).is_empty() {
                        return Err(feature_error(position, feature, "chamfer produced no faces"));
                    }
                    shape = chamfered;
                    meta = BuildMeta {
                        kind: "chamfer".to_string(),
                        title: "Chamfer".to_string(),
                        source: "dogs: BRepFilletAPI_MakeChamfer".to_string(),
                        label: format!("{} (chamfer d={:.2})", meta.label, distance),
                    };
                }
                Feature::Shell {
                    thickness,
                    opening_faces,
                } => {
                    validate_shell(*thickness, opening_faces)
                        .map_err(|err| feature_error(position, feature, &err))?;
                    let all_faces = faces_of(&shape);
                    let mut closing = Vec::with_capacity(opening_faces.len());
                    for index in opening_faces {
                        let face = all_faces.get(*index).ok_or_else(|| {
                            feature_error(
                                position,
                                feature,
                                &format!(
                                    "shell opening face index {index} is out of range; the shape has {} face(s)",
                                    all_faces.len()
                                ),
                            )
                        })?;
                        closing.push(face.0.clone());
                    }
                    let base_primitive = if offset == 1 {
                        match features.first() {
                            Some(Feature::Primitive { spec }) => Some(*spec),
                            _ => None,
                        }
                    } else {
                        None
                    };
                    let inner = if let Some(base_spec) = base_primitive {
                        primitive_shell_inner(&base_spec, *thickness)
                            .map_err(|err| feature_error(position, feature, &err))?
                    } else {
                        let mut offset_api = BRepOffsetApiMakeOffsetShape::new();
                        offset_api.perform_by_join(
                            &shape,
                            -*thickness,
                            1e-3,
                            Mode::Skin,
                            true,
                            false,
                            JoinType::Intersection,
                            false,
                        );
                        if !offset_api.is_done() {
                            return Err(feature_error(
                                position,
                                feature,
                                "shell thickness cannot be offset inward for this shape",
                            ));
                        }
                        let candidate = offset_api.shape().cloned().ok_or_else(|| {
                            feature_error(position, feature, "inner offset produced no shape")
                        })?;
                        if !occt_topo::brep_check::is_valid(&candidate) {
                            return Err(feature_error(
                                position,
                                feature,
                                "shell offset produced an invalid inner shape for this geometry",
                            ));
                        }
                        candidate
                    };
                    if faces_of(&inner).is_empty() {
                        return Err(feature_error(
                            position,
                            feature,
                            "inner offset produced no faces",
                        ));
                    }
                    let hollow = boolean(&shape, &inner, BoolOp::Cut, BOOL_TOL)
                        .map_err(|err| feature_error(position, feature, &err))?;
                    if hollow.faces.is_empty() {
                        return Err(feature_error(
                            position,
                            feature,
                            "shell cut produced no faces",
                        ));
                    }
                    let mut shelled = hollow.shape;
                    let margin = (*thickness * 0.001).max(1e-4);
                    for face_shape in &closing {
                        let face = Face::wrap(face_shape.clone()).ok_or_else(|| {
                            feature_error(position, feature, "shell opening face is not a face")
                        })?;
                        let normal = face_outward_normal(&face).map_err(|err| {
                            feature_error(position, feature, &err)
                        })?;
                        let plug = opening_cutter(&shape, &inner, normal, margin)
                            .map_err(|err| feature_error(position, feature, &err))?;
                        let opened = boolean(&shelled, &plug, BoolOp::Cut, BOOL_TOL)
                            .map_err(|err| feature_error(position, feature, &err))?;
                        if opened.faces.is_empty() {
                            return Err(feature_error(
                                position,
                                feature,
                                "shell opening cut produced no faces",
                            ));
                        }
                        shelled = opened.shape;
                    }
                    if faces_of(&shelled).is_empty() {
                        return Err(feature_error(position, feature, "shell produced no faces"));
                    }
                    shape = shelled;
                    meta = BuildMeta {
                        kind: "shell".to_string(),
                        title: "Shell".to_string(),
                        source: "dogs: BRepOffsetAPI_MakeOffsetShape".to_string(),
                        label: format!("{} (shell t={:.2})", meta.label, thickness),
                    };
                }
                Feature::Pattern {
                    count,
                    translate,
                    rotate_deg,
                } => {
                    validate_multi_transform("pattern", *count, translate, rotate_deg)
                        .map_err(|err| feature_error(position, feature, &err))?;
                    let mut combined = shape.clone();
                    for step in 1..*count {
                        let factor = step as f64;
                        let step_translate = [
                            translate[0] * factor,
                            translate[1] * factor,
                            translate[2] * factor,
                        ];
                        let step_rotate = [
                            rotate_deg[0] * factor,
                            rotate_deg[1] * factor,
                            rotate_deg[2] * factor,
                        ];
                        let trsf = build_transform(&step_translate, &step_rotate)
                            .map_err(|err| feature_error(position, feature, &err))?;
                        let copy = transformed_copy(&shape, &trsf)
                            .map_err(|err| feature_error(position, feature, &err))?;
                        combined = fuse_copy(&combined, &copy, &format!("pattern copy {step}"))
                            .map_err(|err| feature_error(position, feature, &err))?;
                    }
                    shape = combined;
                    meta.label = format!("{} (pattern x{})", meta.label, count);
                }
                Feature::Mirror {
                    plane,
                    keep_original,
                } => {
                    let trsf = build_mirror_transform(*plane)
                        .map_err(|err| feature_error(position, feature, &err))?;
                    let mirrored = transformed_copy(&shape, &trsf)
                        .map_err(|err| feature_error(position, feature, &err))?;
                    if faces_of(&mirrored).is_empty() {
                        return Err(feature_error(position, feature, "mirror produced no faces"));
                    }
                    shape = if *keep_original {
                        fuse_copy(&shape, &mirrored, "mirror fuse")
                            .map_err(|err| feature_error(position, feature, &err))?
                    } else {
                        mirrored
                    };
                    meta.label = format!("{} (mirror {})", meta.label, plane.as_str());
                }
                Feature::Sweep {
                    steps,
                    translate,
                    rotate_deg,
                } => {
                    validate_multi_transform("sweep", *steps, translate, rotate_deg)
                        .map_err(|err| feature_error(position, feature, &err))?;
                    let mut combined = shape.clone();
                    for step in 1..*steps {
                        let factor = step as f64;
                        let step_translate = [
                            translate[0] * factor,
                            translate[1] * factor,
                            translate[2] * factor,
                        ];
                        let step_rotate = [
                            rotate_deg[0] * factor,
                            rotate_deg[1] * factor,
                            rotate_deg[2] * factor,
                        ];
                        let trsf = build_transform(&step_translate, &step_rotate)
                            .map_err(|err| feature_error(position, feature, &err))?;
                        let copy = transformed_copy(&shape, &trsf)
                            .map_err(|err| feature_error(position, feature, &err))?;
                        combined = fuse_copy(&combined, &copy, &format!("sweep step {step}"))
                            .map_err(|err| feature_error(position, feature, &err))?;
                    }
                    shape = combined;
                    meta.label = format!("{} (sweep x{})", meta.label, steps);
                }
            }
        }

        spec.deflection = deflection;
        Ok(Replayed {
            base_shape,
            shape,
            spec,
            meta,
        })
    }
}
