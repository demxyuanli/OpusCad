//! Shell-specific geometry helpers for parametric document replay.

use occt_core::gp::{GpPnt, GpVec};
use occt_topo::abs::Orientation;
use occt_topo::primitives::{
    BRepPrimBox, BRepPrimCone, BRepPrimCylinder, BRepPrimSphere, BRepPrimTorus,
};
use occt_topo::shape::{Face, TopoShape};
use occt_topo::shape_ops::translated_copy;
use occt_topo::topopebrep::tool::SurfaceAdaptor;

use crate::spec::{CadKind, CadSpec};

pub(super) fn face_outward_normal(face: &Face) -> Result<[f64; 3], String> {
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

pub(super) fn primitive_shell_inner(spec: &CadSpec, thickness: f64) -> Result<TopoShape, String> {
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

pub(super) fn opening_cutter(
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
