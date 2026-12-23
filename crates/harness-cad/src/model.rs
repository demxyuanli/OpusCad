//! B-Rep solid construction and tessellation through `dogs` (OCCT port).

use occt_core::gp::{GpPnt, GpVec};
use occt_core::poly::triangulation::Triangle;
use occt_topo::abs::ShapeType;
use occt_topo::bop_builder::{boolean, BoolOp};
use occt_topo::brep_gprop;
use occt_topo::mesh::{compute_vertex_normals, shape_mesh_surface_area, ShapeMesh};
use occt_topo::primitives::{
    BRepPrimBox, BRepPrimCone, BRepPrimCylinder, BRepPrimSphere, BRepPrimTorus,
};
use occt_topo::shape::{Face, TopoShape};
use occt_topo::shape_mesh::mesh_wireframe;
use occt_topo::shape_ops::translated_copy;
use occt_topo::topexp::Explorer;
use occt_topo::topo_tools::{edges_of, faces_of, vertices_of};
use occt_topo::wireframe::{edge_to_polyline, face_to_triangles};

use serde::{Deserialize, Serialize};

use crate::spec::{CadKind, CadSpec};
use crate::verify::{verify_shape, VerificationReport};

const BOOL_TOL: f64 = 1e-6;

/// Triangle mesh produced from a B-Rep shape, in render coordinates (Y up).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CadMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    pub triangles: usize,
}

/// One B-Rep face's triangle range in the tessellated index buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CadPartRange {
    pub index_start: u32,
    pub index_count: u32,
    pub face_id: u32,
}

/// Tessellation of a B-Rep shape with per-face partitions and topological
/// edge polylines, all in render coordinates (Y up).
#[derive(Clone, Debug, Default)]
pub struct CadTessellation {
    pub mesh: CadMesh,
    pub parts: Vec<CadPartRange>,
    pub wireframe: Vec<Vec<[f32; 3]>>,
    pub surface_area: f64,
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
    pub shape: TopoShape,
    pub mesh: CadMesh,
    pub parts: Vec<CadPartRange>,
    pub wireframe: Vec<Vec<[f32; 3]>>,
    pub volume: f64,
    pub surface_area: f64,
    pub bbox_min: [f32; 3],
    pub bbox_max: [f32; 3],
    pub face_count: usize,
    pub edge_count: usize,
    pub vertex_count: usize,
    pub verification: VerificationReport,
    /// Identity of the source document; empty for standalone builds.
    pub document_id: String,
    /// Document revision this build was produced from; 0 for standalone builds.
    pub revision_id: u64,
    /// Document length unit used by all dimensions and measurements in this build.
    pub unit: crate::unit::Unit,
}

/// Build the B-Rep shape, tessellate it, and collect geometry metrics.
pub fn build(spec: &CadSpec) -> Result<CadBuild, String> {
    spec.validate()?;
    let shape = shape_from_spec(spec)?;
    build_from_shape(&shape, spec, BuildMeta::from_spec(spec))
}

/// Tessellate `shape` per B-Rep face, preserving face-owned triangle ranges
/// and topological edge polylines alongside the render-space mesh.
pub fn tessellate_shape(shape: &TopoShape, deflection: f64) -> Result<CadTessellation, String> {
    tessellate_shape_with_budget(shape, deflection, crate::budget::ResourceBudget::current())
}

pub fn tessellate_shape_with_budget(
    shape: &TopoShape,
    deflection: f64,
    budget: &crate::budget::ResourceBudget,
) -> Result<CadTessellation, String> {
    if !(deflection.is_finite() && deflection > 0.0 && deflection <= 1.0) {
        return Err(format!(
            "geometry_error: tessellation deflection must be in (0, 1], got {deflection}"
        ));
    }
    let started = std::time::Instant::now();

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut parts: Vec<CadPartRange> = Vec::new();
    let mut surface_area = 0.0f64;
    let mut face_index = 0u32;
    let mut explorer = Explorer::new(shape, ShapeType::Face);
    while explorer.more() {
        let face = Face(explorer.current().clone());
        explorer.next();
        if face_index as usize >= budget.max_faces {
            return Err(format!(
                "resource_budget_exceeded: face count exceeds budget {}",
                budget.max_faces
            ));
        }
        if face_index % 16 == 0 {
            budget.check_elapsed(started, "tessellation")?;
        }
        // Always tessellate at the requested deflection: `mesh_shape` reuses
        // any previously cached triangulation as-is, which both freezes the
        // refinement LOD and loses the face occurrence winding for REVERSED
        // faces. `face_to_triangles` re-runs the pipeline and emits triangles
        // already oriented to the face.
        let (vertices, triangles) = face_to_triangles(&face, deflection);
        let (vertices, mut triangles) = if vertices.is_empty() || triangles.is_empty() {
            fallback_face_triangles(&face, deflection)
        } else {
            (vertices, triangles)
        };
        if vertices.is_empty() || triangles.is_empty() {
            return Err(format!(
                "geometry_error: face {face_index} triangulation produced no triangles"
            ));
        }
        if vertices.iter().any(|p| {
            !(p.x().is_finite() && p.y().is_finite() && p.z().is_finite())
        }) {
            return Err(format!(
                "geometry_error: face {face_index} produced non-finite vertex coordinates"
            ));
        }
        orient_face_triangles(&vertices, &mut triangles);
        let raw = ShapeMesh {
            vertices,
            triangles,
            source_shape: ShapeType::Face,
        };
        surface_area += shape_mesh_surface_area(&raw);
        let face_normals = compute_vertex_normals(&raw);
        let vertex_offset = positions.len() as u32;
        let index_start = indices.len() as u32;
        positions.extend(
            raw.vertices
                .iter()
                .map(|p| to_render_point(p.x(), p.y(), p.z())),
        );
        normals.extend(face_normals.iter().map(|n| {
            let (x, y, z) = (n.x(), n.y(), n.z());
            if x.is_finite()
                && y.is_finite()
                && z.is_finite()
                && (x * x + y * y + z * z) > 1e-24
            {
                to_render_direction(x, y, z)
            } else {
                [0.0, 1.0, 0.0]
            }
        }));
        for tri in &raw.triangles {
            indices.push(vertex_offset + tri.n0 as u32);
            indices.push(vertex_offset + tri.n1 as u32);
            indices.push(vertex_offset + tri.n2 as u32);
        }
        let index_count = indices.len() as u32 - index_start;
        if index_count > 0 {
            parts.push(CadPartRange {
                index_start,
                index_count,
                face_id: face_index,
            });
        }
        let triangles = indices.len() / 3;
        let mesh_bytes = positions.len() * 12
            + normals.len() * 12
            + indices.len() * 4
            + parts.len() * std::mem::size_of::<CadPartRange>();
        budget.check_mesh(triangles, mesh_bytes)?;
        face_index += 1;
    }

    if positions.is_empty() || indices.is_empty() {
        return Err("geometry_error: tessellation produced no triangles".to_string());
    }
    if parts.len() != face_index as usize {
        return Err(format!(
            "geometry_error: mesh covers {} of {} faces",
            parts.len(),
            face_index
        ));
    }
    budget.check_elapsed(started, "tessellation")?;

    let (mesh_min, mesh_max) = compute_bounds(&positions);
    let mesh_center = [
        (mesh_min[0] + mesh_max[0]) * 0.5,
        (mesh_min[1] + mesh_max[1]) * 0.5,
        (mesh_min[2] + mesh_max[2]) * 0.5,
    ];
    let diag = ((mesh_max[0] - mesh_min[0]).powi(2)
        + (mesh_max[1] - mesh_min[1]).powi(2)
        + (mesh_max[2] - mesh_min[2]).powi(2))
    .sqrt();
    let limit_sq = (diag.max(1.0) * 100.0).powi(2);
    // Edge curves with an invalid parameter range can evaluate far outside
    // the solid; never let such points poison the geometry spec or bounds.
    let mut wireframe: Vec<Vec<[f32; 3]>> = Vec::new();
    for polyline in mesh_wireframe(shape, deflection) {
        let mut run: Vec<[f32; 3]> = Vec::new();
        for p in polyline {
            let rp = to_render_point(p.x(), p.y(), p.z());
            let dx = rp[0] - mesh_center[0];
            let dy = rp[1] - mesh_center[1];
            let dz = rp[2] - mesh_center[2];
            let valid = rp.iter().all(|c| c.is_finite())
                && (dx * dx + dy * dy + dz * dz) <= limit_sq;
            if valid {
                run.push(rp);
            } else {
                if run.len() >= 2 {
                    wireframe.push(std::mem::take(&mut run));
                } else {
                    run.clear();
                }
            }
        }
        if run.len() >= 2 {
            wireframe.push(run);
        }
    }

    let triangles = indices.len() / 3;
    let mesh = CadMesh {
        positions,
        normals,
        indices,
        triangles,
    };
    Ok(CadTessellation {
        mesh,
        parts,
        wireframe,
        surface_area,
    })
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

    let budget = crate::budget::ResourceBudget::current();
    let started = std::time::Instant::now();
    let face_count = faces_of(shape).len();
    let edge_count = edges_of(shape).len();
    let vertex_count = vertices_of(shape).len();
    budget.check_topology(face_count, edge_count, vertex_count)?;

    let tessellation = tessellate_shape_with_budget(shape, spec.deflection, budget).map_err(|err| {
        format!(
            "tessellation of {} failed: {err}",
            meta.label
        )
    })?;
    budget.check_elapsed(started, "build_from_shape")?;

    let (bbox_min, bbox_max) = compute_bounds(&tessellation.mesh.positions);
    let triangles = tessellation.mesh.triangles;
    let volume = brep_gprop::volume(shape, spec.deflection);
    let surface_area = tessellation.surface_area;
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
        shape: shape.clone(),
        mesh: tessellation.mesh,
        parts: tessellation.parts,
        wireframe: tessellation.wireframe,
        volume,
        surface_area,
        bbox_min,
        bbox_max,
        face_count,
        edge_count,
        vertex_count,
        verification,
        document_id: String::new(),
        revision_id: 0,
        unit: crate::unit::Unit::Millimeter,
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

/// Fallback face triangulation when the kernel mesher returns no triangles.
///
/// Orders the face's boundary edge polylines into a closed loop and ear-clips
/// it in the loop plane. Non-(zero)-area loops still fail closed.
fn fallback_face_triangles(face: &Face, deflection: f64) -> (Vec<GpPnt>, Vec<Triangle>) {
    let empty = (Vec::new(), Vec::new());
    let edges = edges_of(&face.0);
    let polylines: Vec<Vec<GpPnt>> = edges
        .iter()
        .map(|edge| edge_to_polyline(edge, deflection))
        .filter(|poly| poly.len() >= 2)
        .collect();
    if polylines.len() < 3 {
        return empty;
    }
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for poly in &polylines {
        for p in poly {
            let v = [p.x(), p.y(), p.z()];
            for k in 0..3 {
                if v[k] < lo[k] { lo[k] = v[k]; }
                if v[k] > hi[k] { hi[k] = v[k]; }
            }
        }
    }
    let diag = ((hi[0] - lo[0]).powi(2) + (hi[1] - lo[1]).powi(2) + (hi[2] - lo[2]).powi(2)).sqrt();
    if !diag.is_finite() || diag <= 0.0 {
        return empty;
    }
    let join_tol = diag * 1e-5;

    let mut used = vec![false; polylines.len()];
    let mut loops: Vec<Vec<GpPnt>> = Vec::new();
    for seed in 0..polylines.len() {
        if used[seed] {
            continue;
        }
        used[seed] = true;
        let mut chain = polylines[seed].clone();
        if chain[0].distance(&chain[chain.len() - 1]) <= join_tol {
            chain.pop();
            loops.push(chain);
            continue;
        }
        loop {
            let last = *chain.last().unwrap();
            let next = (0..polylines.len()).find(|&i| {
                if used[i] {
                    return false;
                }
                let p = &polylines[i];
                p[0].distance(&last) <= join_tol
                    || p[p.len() - 1].distance(&last) <= join_tol
            });
            let Some(i) = next else { break; };
            used[i] = true;
            let p = &polylines[i];
            if p[0].distance(&last) <= join_tol {
                chain.extend(p[1..].iter().copied());
            } else {
                chain.extend(p[..p.len() - 1].iter().rev().copied());
            }
            if chain.len() > 1 && chain[0].distance(&chain[chain.len() - 1]) <= join_tol {
                chain.pop();
                loops.push(chain);
                break;
            }
        }
    }
    if loops.is_empty() {
        return empty;
    }
    let mut best: Option<(f64, Vec<GpPnt>)> = None;
    for chain in loops {
        if chain.len() < 3 {
            continue;
        }
        let area = chain_area_3d(&chain);
        if area > 1e-12 * diag * diag && best.as_ref().map_or(true, |(a, _)| area > *a) {
            best = Some((area, chain));
        }
    }
    let Some((_, raw_loop)) = best else {
        return empty;
    };

    let mut pts = Vec::with_capacity(raw_loop.len());
    let dup_tol = diag * 1e-9;
    for p in raw_loop {
        if pts.last().map_or(true, |q: &GpPnt| q.distance(&p) > dup_tol) {
            pts.push(p);
        }
    }
    if pts.len() > 1 && pts[0].distance(&pts[pts.len() - 1]) <= dup_tol {
        pts.pop();
    }
    if pts.len() < 3 {
        return empty;
    }

    let mut center = [0.0f64; 3];
    for p in &pts {
        center[0] += p.x();
        center[1] += p.y();
        center[2] += p.z();
    }
    for v in center.iter_mut() { *v /= pts.len() as f64; }
    let center_xyz = GpPnt::new(center[0], center[1], center[2]).coord;
    let mut normal = [0.0f64; 3];
    for i in 0..pts.len() {
        let a = pts[i].coord.subtracted(&center_xyz);
        let b = pts[(i + 1) % pts.len()].coord.subtracted(&center_xyz);
        let c = a.crossed(&b);
        normal[0] += c.x();
        normal[1] += c.y();
        normal[2] += c.z();
    }
    let n_len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    if !n_len.is_finite() || n_len <= 1e-18 {
        return empty;
    }
    let n = [normal[0] / n_len, normal[1] / n_len, normal[2] / n_len];
    let cand = if n[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let dot = cand[0] * n[0] + cand[1] * n[1] + cand[2] * n[2];
    let mut u = [cand[0] - n[0] * dot, cand[1] - n[1] * dot, cand[2] - n[2] * dot];
    let ul = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
    if ul <= 1e-18 {
        return empty;
    }
    u = [u[0] / ul, u[1] / ul, u[2] / ul];
    let v = [
        n[1] * u[2] - n[2] * u[1],
        n[2] * u[0] - n[0] * u[2],
        n[0] * u[1] - n[1] * u[0],
    ];
    let to2d = |p: &GpPnt| -> [f64; 2] {
        let d = [p.x() - center[0], p.y() - center[1], p.z() - center[2]];
        [
            d[0] * u[0] + d[1] * u[1] + d[2] * u[2],
            d[0] * v[0] + d[1] * v[1] + d[2] * v[2],
        ]
    };
    let mut uv: Vec<[f64; 2]> = pts.iter().map(&to2d).collect();
    let signed_area = {
        let mut s = 0.0;
        for i in 0..uv.len() {
            let a = uv[i];
            let b = uv[(i + 1) % uv.len()];
            s += a[0] * b[1] - b[0] * a[1];
        }
        s * 0.5
    };
    if signed_area < 0.0 {
        pts.reverse();
        uv.reverse();
        uv = pts.iter().map(&to2d).collect();
    }

    let area_eps = diag * diag * 1e-14;
    let mut tris: Vec<Triangle> = Vec::new();
    let mut idx: Vec<usize> = (0..pts.len()).collect();
    while idx.len() > 3 {
        let n = idx.len();
        let mut ear = None;
        for k in 0..n {
            let ia = idx[(k + n - 1) % n];
            let ib = idx[k];
            let ic = idx[(k + 1) % n];
            let a = uv[ia];
            let b = uv[ib];
            let c = uv[ic];
            let cross = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if cross <= area_eps {
                continue;
            }
            let mut contains = false;
            for &j in &idx {
                if j == ia || j == ib || j == ic {
                    continue;
                }
                let p = uv[j];
                let d1 = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
                let d2 = (c[0] - b[0]) * (p[1] - b[1]) - (c[1] - b[1]) * (p[0] - b[0]);
                let d3 = (a[0] - c[0]) * (p[1] - c[1]) - (a[1] - c[1]) * (p[0] - c[0]);
                if d1 >= -area_eps && d2 >= -area_eps && d3 >= -area_eps {
                    contains = true;
                    break;
                }
            }
            if !contains {
                ear = Some((ia, ib, ic));
                idx.remove(k);
                break;
            }
        }
        if let Some((a, b, c)) = ear {
            tris.push(Triangle { n0: a, n1: b, n2: c });
        } else {
            break;
        }
    }
    if idx.len() == 3 {
        let (a, b, c) = (uv[idx[0]], uv[idx[1]], uv[idx[2]]);
        let cross = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if cross.abs() > area_eps {
            tris.push(Triangle { n0: idx[0], n1: idx[1], n2: idx[2] });
        }
    }
    if tris.is_empty() {
        let c = pts.len();
        pts.push(GpPnt::new(center[0], center[1], center[2]));
        for i in 0..c {
            let j = (i + 1) % c;
            tris.push(Triangle { n0: c, n1: i, n2: j });
        }
    }
    (pts, tris)
}

fn chain_area_3d(chain: &[GpPnt]) -> f64 {
    let mut sum = [0.0f64; 3];
    let origin = chain[0].coord;
    for i in 1..chain.len().saturating_sub(1) {
        let a = chain[i].coord.subtracted(&origin);
        let b = chain[i + 1].coord.subtracted(&origin);
        let c = a.crossed(&b);
        sum[0] += c.x();
        sum[1] += c.y();
        sum[2] += c.z();
    }
    0.5 * (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt()
}

/// Make triangle winding consistent across shared edges of one face.
///
/// The face tessellator can emit isolated triangles with the opposite winding
/// (e.g. around holes or seam edges). Propagating orientation across shared
/// edges fixes those without relying on a global normal, which is wrong for
/// curved faces that wrap around more than a hemisphere.
fn orient_face_triangles(
    vertices: &[occt_core::gp::GpPnt],
    triangles: &mut [occt_core::poly::triangulation::Triangle],
) {
    use std::collections::{HashMap, VecDeque};
    let tri_cross = |t: &occt_core::poly::triangulation::Triangle| -> [f64; 3] {
        let a = &vertices[t.n0];
        let b = &vertices[t.n1];
        let c = &vertices[t.n2];
        let ab = [b.x() - a.x(), b.y() - a.y(), b.z() - a.z()];
        let ac = [c.x() - a.x(), c.y() - a.y(), c.z() - a.z()];
        [
            ab[1] * ac[2] - ab[2] * ac[1],
            ab[2] * ac[0] - ab[0] * ac[2],
            ab[0] * ac[1] - ab[1] * ac[0],
        ]
    };
    let mut edges: HashMap<(usize, usize), Vec<(usize, bool)>> = HashMap::new();
    for (ti, t) in triangles.iter().enumerate() {
        for (a, b) in [(t.n0, t.n1), (t.n1, t.n2), (t.n2, t.n0)] {
            let key = if a < b { (a, b) } else { (b, a) };
            edges.entry(key).or_default().push((ti, a < b));
        }
    }
    let mut adjacency: Vec<Vec<(usize, bool)>> = vec![Vec::new(); triangles.len()];
    for entries in edges.values() {
        if entries.len() != 2 {
            continue;
        }
        let (a, fa) = entries[0];
        let (b, fb) = entries[1];
        // `true` means the neighbor must be flipped relative to the current
        // triangle (same edge direction = inconsistent winding).
        let flip_rel = fa == fb;
        adjacency[a].push((b, flip_rel));
        adjacency[b].push((a, flip_rel));
    }
    let mut flipped = vec![false; triangles.len()];
    let mut visited = vec![false; triangles.len()];
    for seed in 0..triangles.len() {
        if visited[seed] {
            continue;
        }
        visited[seed] = true;
        let mut queue = VecDeque::from([seed]);
        while let Some(ti) = queue.pop_front() {
            for &(next, flip_rel) in &adjacency[ti] {
                if visited[next] {
                    continue;
                }
                visited[next] = true;
                flipped[next] = flipped[ti] ^ flip_rel;
                queue.push_back(next);
            }
        }
    }
    for (tri, &flip) in triangles.iter_mut().zip(flipped.iter()) {
        if flip {
            std::mem::swap(&mut tri.n1, &mut tri.n2);
        }
    }
    // Residual slivers that are not edge-adjacent to a consistent neighbor
    // still disagree with the local vertex normals; flip those until stable.
    for _ in 0..8 {
        let mut accum = vec![[0.0f64; 3]; vertices.len()];
        for t in triangles.iter() {
            let n = tri_cross(t);
            for v in [t.n0, t.n1, t.n2] {
                accum[v][0] += n[0];
                accum[v][1] += n[1];
                accum[v][2] += n[2];
            }
        }
        let mut to_flip = Vec::new();
        for (ti, t) in triangles.iter().enumerate() {
            let n = tri_cross(t);
            let mut sum = [0.0f64; 3];
            for v in [t.n0, t.n1, t.n2] {
                sum[0] += accum[v][0];
                sum[1] += accum[v][1];
                sum[2] += accum[v][2];
            }
            if n[0] * sum[0] + n[1] * sum[1] + n[2] * sum[2] < 0.0 {
                to_flip.push(ti);
            }
        }
        if to_flip.is_empty() {
            break;
        }
        for ti in to_flip {
            std::mem::swap(&mut triangles[ti].n1, &mut triangles[ti].n2);
        }
    }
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
