//! B-Rep solid construction and tessellation through `dogs` (OCCT port).

use occt_core::gp::GpVec;
use occt_topo::bop_builder::{boolean, BoolOp};
use occt_topo::brep_gprop;
use occt_topo::mesh::{compute_vertex_normals, shape_mesh_surface_area};
use occt_topo::primitives::{
    BRepPrimBox, BRepPrimCone, BRepPrimCylinder, BRepPrimSphere, BRepPrimTorus,
};
use occt_topo::shape::TopoShape;
use occt_topo::shape_mesh::mesh_shape;
use occt_topo::shape_ops::translated_copy;
use occt_topo::topo_tools::{edges_of, faces_of, vertices_of};

use crate::spec::{CadKind, CadSpec};
use crate::verify::{verify_shape, VerificationReport};

const BOOL_TOL: f64 = 1e-6;

/// Triangle mesh produced from a B-Rep shape, in render coordinates (Y up).
#[derive(Clone, Debug, Default)]
pub struct CadMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    pub triangles: usize,
}

/// Scene metadata attached to tessellated B-Rep builds.
#[derive(Clone, Debug)]
pub struct BuildMeta {
    pub kind: String,
    pub title: String,
    pub source: String,
    pub label: String,
}

impl BuildMeta {
    pub fn from_spec(spec: &CadSpec) -> Self {
        Self {
            kind: spec.kind.as_str().to_string(),
            title: spec.kind.title().to_string(),
            source: spec.kind.source().to_string(),
            label: spec.label(),
        }
    }
}

/// Result of building one parametric CAD model.
#[derive(Clone, Debug)]
pub struct CadBuild {
    pub spec: CadSpec,
    pub kind: String,
    pub title: String,
    pub source: String,
    pub label: String,
    pub mesh: CadMesh,
    pub volume: f64,
    pub surface_area: f64,
    pub bbox_min: [f32; 3],
    pub bbox_max: [f32; 3],
    pub face_count: usize,
    pub edge_count: usize,
    pub vertex_count: usize,
    pub verification: VerificationReport,
}

/// Build the B-Rep shape, tessellate it, and collect geometry metrics.
pub fn build(spec: &CadSpec) -> Result<CadBuild, String> {
    spec.validate()?;
    let shape = shape_from_spec(spec)?;
    build_from_shape(&shape, spec, BuildMeta::from_spec(spec))
}

/// Tessellate an existing shape and collect geometry metrics.
pub fn build_from_shape(
    shape: &TopoShape,
    spec: &CadSpec,
    meta: BuildMeta,
) -> Result<CadBuild, String> {
    if !(spec.deflection.is_finite() && spec.deflection > 0.0 && spec.deflection <= 1.0) {
        return Err(format!(
            "parameter deflection must be in (0, 1], got {}",
            spec.deflection
        ));
    }

    let face_count = faces_of(shape).len();
    let edge_count = edges_of(shape).len();
    let vertex_count = vertices_of(shape).len();

    let raw = mesh_shape(shape, spec.deflection);
    if raw.vertices.is_empty() || raw.triangles.is_empty() {
        return Err(format!(
            "tessellation of {} produced no triangles",
            meta.label
        ));
    }

    let occt_normals = compute_vertex_normals(&raw);
    let positions: Vec<[f32; 3]> = raw
        .vertices
        .iter()
        .map(|p| to_render_point(p.x(), p.y(), p.z()))
        .collect();
    let normals: Vec<[f32; 3]> = occt_normals
        .iter()
        .map(|n| to_render_direction(n.x(), n.y(), n.z()))
        .collect();
    let mut indices = Vec::with_capacity(raw.triangles.len() * 3);
    for tri in &raw.triangles {
        indices.push(tri.n0 as u32);
        indices.push(tri.n1 as u32);
        indices.push(tri.n2 as u32);
    }

    let (bbox_min, bbox_max) = compute_bounds(&positions);
    let triangles = raw.triangles.len();
    let mesh = CadMesh {
        positions,
        normals,
        indices,
        triangles,
    };

    let volume = brep_gprop::volume(shape, spec.deflection);
    let surface_area = shape_mesh_surface_area(&raw);
    let verification = verify_shape(
        shape,
        face_count,
        edge_count,
        vertex_count,
        triangles,
        volume,
        surface_area,
    );

    Ok(CadBuild {
        spec: *spec,
        kind: meta.kind,
        title: meta.title,
        source: meta.source,
        label: meta.label,
        mesh,
        volume,
        surface_area,
        bbox_min,
        bbox_max,
        face_count,
        edge_count,
        vertex_count,
        verification,
    })
}

pub(crate) fn shape_from_spec(spec: &CadSpec) -> Result<TopoShape, String> {
    match spec.kind {
        CadKind::Box => Ok(BRepPrimBox::make_box(spec.width, spec.depth, spec.height)
            .solid
            .into()),
        CadKind::Cylinder => {
            Ok(BRepPrimCylinder::make_cylinder(spec.radius, spec.height).solid.into())
        }
        CadKind::Sphere => Ok(BRepPrimSphere::make_sphere(spec.radius).solid.into()),
        CadKind::Cone => Ok(
            BRepPrimCone::make_cone_radii(spec.radius, spec.top_radius, spec.height)
                .solid
                .into(),
        ),
        CadKind::Torus => {
            Ok(BRepPrimTorus::make_torus(spec.major_radius, spec.minor_radius).solid.into())
        }
        CadKind::PlateHole => {
            let plate: TopoShape = BRepPrimBox::make_box(spec.width, spec.depth, spec.height)
                .solid
                .into();
            let tool: TopoShape = BRepPrimCylinder::make_cylinder(
                spec.hole_radius,
                spec.height * 3.0,
            )
            .solid
            .into();
            let offset = GpVec::new(spec.width * 0.5, spec.depth * 0.5, -spec.height);
            let tool = translated_copy(&tool, &offset)?;
            let result = boolean(&plate, &tool, BoolOp::Cut, BOOL_TOL)?;
            if result.faces.is_empty() {
                return Err("boolean cut returned no faces".to_string());
            }
            Ok(result.shape)
        }
    }
}

/// OCCT uses Z-up; the render viewport uses Y-up. Rotate -90 degrees about X.
fn to_render_point(x: f64, y: f64, z: f64) -> [f32; 3] {
    [x as f32, z as f32, -y as f32]
}

fn to_render_direction(x: f64, y: f64, z: f64) -> [f32; 3] {
    [x as f32, z as f32, -y as f32]
}

fn compute_bounds(positions: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in positions {
        for axis in 0..3 {
            if p[axis] < min[axis] {
                min[axis] = p[axis];
            }
            if p[axis] > max[axis] {
                max[axis] = p[axis];
            }
        }
    }
    if !min[0].is_finite() {
        return ([0.0; 3], [0.0; 3]);
    }
    (min, max)
}
