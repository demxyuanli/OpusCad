//! Parametric feature replay: turns a feature program into a B-Rep shape and metadata.

use std::path::Path;

use occt_topo::bop_builder::{boolean, BoolOp};
use occt_topo::brep_fillet_api::MakeChamfer;
use occt_topo::brep_offset::Mode;
use occt_core::kernel::geomabs::JoinType;
use occt_topo::brep_offset_api_make_offset_shape::BRepOffsetApiMakeOffsetShape;
use occt_topo::primitives::MakeWedge;
use occt_topo::shape::{Face, TopoShape};
use occt_topo::shape_ops::transformed_copy;
use occt_topo::topo_tools::{edges_of, faces_of};

use crate::feature::{
    build_mirror_transform, build_transform, is_identity_transform, validate_chamfer,
    validate_fillet, validate_multi_transform, validate_shell, validate_wedge, BooleanOp, Feature,
};
use crate::io::ImportFormat;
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


mod shell;

use shell::{face_outward_normal, opening_cutter, primitive_shell_inner};

mod sketch;

use sketch::{
    apply_sketch_operation, build_extrude_shape, build_revolve_shape,
    require_first_sketch_operation,
};

mod loft;

use loft::{build_loft_shape, build_path_sweep_shape};

impl CadDocument {
    pub(super) fn replay(
        features: &[Feature],
        deflection: f64,
        import_root: Option<&Path>,
        cached_import_shape: Option<&TopoShape>,
        unit: crate::unit::Unit,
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
            Feature::Extrude {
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
                require_first_sketch_operation(1, first, *operation, "extrude")?;
                let shape = build_extrude_shape(
                    1, first, *plane, profile, holes, constraints, entities, hole_entities,
                    frame.as_ref(), *height,
                )?;
                let mut spec = CadSpec::for_kind(CadKind::Box);
                spec.deflection = deflection;
                let meta = BuildMeta {
                    kind: "extrude".to_string(),
                    title: "Extrude".to_string(),
                    source: "dogs: BRepBuilderAPI_MakeFace + BRepPrimAPI_MakePrism".to_string(),
                    label: first.label(),
                };
                (shape, spec, meta)
            }
            Feature::Revolve {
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
                require_first_sketch_operation(1, first, *operation, "revolve")?;
                let shape = build_revolve_shape(
                    1, first, *plane, profile, holes, constraints, entities, hole_entities,
                    frame.as_ref(), *axis, *angle_deg,
                )?;
                let mut spec = CadSpec::for_kind(CadKind::Box);
                spec.deflection = deflection;
                let meta = BuildMeta {
                    kind: "revolve".to_string(),
                    title: "Revolve".to_string(),
                    source: "dogs: BRepBuilderAPI_MakeFace + BRepPrimAPI_MakeRevol".to_string(),
                    label: first.label(),
                };
                (shape, spec, meta)
            }
            Feature::Loft {
                plane,
                sections,
                frame,
                operation,
                ruled,
            } => {
                require_first_sketch_operation(1, first, *operation, "loft")?;
                let shape = build_loft_shape(1, first, *plane, sections, frame.as_ref(), *ruled)?;
                let mut spec = CadSpec::for_kind(CadKind::Box);
                spec.deflection = deflection;
                let meta = BuildMeta {
                    kind: "loft".to_string(),
                    title: "Loft".to_string(),
                    source: "dogs: BRepOffsetAPI_ThruSections".to_string(),
                    label: first.label(),
                };
                (shape, spec, meta)
            }
            Feature::PathSweep {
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
                require_first_sketch_operation(1, first, *operation, "path_sweep")?;
                let shape = build_path_sweep_shape(
                    1, first, *plane, profile, holes, constraints, entities, hole_entities,
                    path_entities, frame.as_ref(), path, *ruled,
                )?;
                let mut spec = CadSpec::for_kind(CadKind::Box);
                spec.deflection = deflection;
                let meta = BuildMeta {
                    kind: "path_sweep".to_string(),
                    title: "Path Sweep".to_string(),
                    source: "dogs: BRepOffsetAPI_ThruSections profile sweep".to_string(),
                    label: first.label(),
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
                    let imported = crate::io::import_shape_in_unit(&resolved, parsed_format, unit)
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
                    "the first feature must be a primitive, wedge, extrude, revolve, loft, path_sweep, or an import",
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
                Feature::Extrude {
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
                    let solid = build_extrude_shape(
                        position, feature, *plane, profile, holes, constraints, entities,
                        hole_entities, frame.as_ref(), *height,
                    )?;
                    shape = apply_sketch_operation(
                        position,
                        feature,
                        &shape,
                        &solid,
                        *operation,
                        "extrude",
                    )?;
                    let suffix = if *operation == BooleanOp::Fuse {
                        format!("(extrude h={:.2})", height)
                    } else {
                        format!("(extrude {} h={:.2})", operation.as_str(), height)
                    };
                    let label = format!("{} {}", meta.label, suffix);
                    meta = BuildMeta {
                        kind: "extrude".to_string(),
                        title: "Extrude".to_string(),
                        source: format!(
                            "dogs: BRepBuilderAPI_MakeFace + BRepPrimAPI_MakePrism + {}",
                            operation.source()
                        ),
                        label,
                    };
                }
                Feature::Revolve {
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
                    let solid = build_revolve_shape(
                        position,
                        feature,
                        *plane,
                        profile,
                        holes,
                        constraints,
                        entities,
                        hole_entities,
                        frame.as_ref(),
                        *axis,
                        *angle_deg,
                    )?;
                    shape = apply_sketch_operation(
                        position,
                        feature,
                        &shape,
                        &solid,
                        *operation,
                        "revolve",
                    )?;
                    let suffix = if *operation == BooleanOp::Fuse {
                        format!("(revolve {:.1} deg)", angle_deg)
                    } else {
                        format!("(revolve {} {:.1} deg)", operation.as_str(), angle_deg)
                    };
                    let label = format!("{} {}", meta.label, suffix);
                    meta = BuildMeta {
                        kind: "revolve".to_string(),
                        title: "Revolve".to_string(),
                        source: format!(
                            "dogs: BRepBuilderAPI_MakeFace + BRepPrimAPI_MakeRevol + {}",
                            operation.source()
                        ),
                        label,
                    };
                }
                Feature::Loft {
                    plane,
                    sections,
                    frame,
                    operation,
                    ruled,
                } => {
                    let solid = build_loft_shape(
                        position, feature, *plane, sections, frame.as_ref(), *ruled,
                    )?;
                    shape = apply_sketch_operation(
                        position,
                        feature,
                        &shape,
                        &solid,
                        *operation,
                        "loft",
                    )?;
                    let suffix = if *operation == BooleanOp::Fuse {
                        "(loft)".to_string()
                    } else {
                        format!("(loft {})", operation.as_str())
                    };
                    let label = format!("{} {}", meta.label, suffix);
                    meta = BuildMeta {
                        kind: "loft".to_string(),
                        title: "Loft".to_string(),
                        source: format!(
                            "dogs: BRepOffsetAPI_ThruSections + {}",
                            operation.source()
                        ),
                        label,
                    };
                }
                Feature::PathSweep {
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
                    let solid = build_path_sweep_shape(
                        position,
                        feature,
                        *plane,
                        profile,
                        holes,
                        constraints,
                        entities,
                        hole_entities,
                        path_entities,
                        frame.as_ref(),
                        path,
                        *ruled,
                    )?;
                    shape = apply_sketch_operation(
                        position,
                        feature,
                        &shape,
                        &solid,
                        *operation,
                        "path_sweep",
                    )?;
                    let suffix = if *operation == BooleanOp::Fuse {
                        "(path_sweep)".to_string()
                    } else {
                        format!("(path_sweep {})", operation.as_str())
                    };
                    let label = format!("{} {}", meta.label, suffix);
                    meta = BuildMeta {
                        kind: "path_sweep".to_string(),
                        title: "Path Sweep".to_string(),
                        source: format!(
                            "dogs: BRepOffsetAPI_ThruSections profile sweep + {}",
                            operation.source()
                        ),
                        label,
                    };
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