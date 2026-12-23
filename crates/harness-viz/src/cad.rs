//! Bridge from dogs (OCCT) B-Rep builds into rustcoin3d scenes.
//!
//! This is application-layer wiring: the dogs kernel is converted into the
//! canonical `GeometrySpec` data contract, attached to an `IndexedFaceSet`
//! node, and re-evaluated on screen-space refinement requests. The engine and
//! renderer never see dogs types.

use std::collections::hash_map::DefaultHasher;
use std::f32::consts::FRAC_PI_4;
use std::hash::{Hash, Hasher};

use harness_cad::{CadBuild, CadMesh, CadPartRange, CadSpec, TopoShape};
use rc3d_core::fidelity::{EdgeSource, GeometryFidelity};
use rc3d_core::geometry_spec::{
    EdgeSetKind, GeometryBounds, GeometryPart, GeometrySpec, GeometrySpecRequest,
    GeometryVertex, RefinementMode,
};
use rc3d_core::math::Vec3;
use rc3d_core::NodeId;
use rc3d_engine_api::Engine;
use rc3d_scene::node_data::NodeData;
use rc3d_scene::SceneGraph;
use rc3d_scene_api::{
    DirectionalLight, HemisphereLight, Material, Mesh, PerspectiveCamera, PointLight, Scene,
};

/// Camera distance as a multiple of the model bounding-sphere radius. With a
/// 45 degree vertical FOV a sphere fills the view at 2.61x; 2.4 leaves a small
/// margin while keeping the model framed in the viewport.
const CAMERA_FIT_FACTOR: f32 = 2.4;

use crate::scenes::set_camera_up;

/// Kernel-side inputs kept by the application for screen-space refinement.
#[derive(Clone, Debug)]
pub struct CadRefinementBase {
    pub shape: TopoShape,
    pub spec_id: u64,
    pub base_deflection: f64,
    pub bounds_center: [f32; 3],
}

/// Scene node id plus the kernel inputs bound to the application refiner.
#[derive(Clone, Debug)]
pub struct CadSceneTarget {
    pub node: NodeId,
    pub base: CadRefinementBase,
}

#[derive(Clone, Debug, Default)]
pub struct CadStatus {
    pub active: bool,
    pub kind: String,
    pub title: String,
    pub source: String,
    pub shape: String,
    pub volume: f64,
    pub surface_area: f64,
    pub bbox: String,
    pub topology: String,
    pub mesh: String,
    pub deflection: f64,
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub radius: f64,
    pub top_radius: f64,
    pub major_radius: f64,
    pub minor_radius: f64,
    pub hole_radius: f64,
    pub document_id: String,
    pub revision_id: u64,
    pub error: Option<String>,
}

pub fn status_from_build(build: &CadBuild) -> CadStatus {
    let min = build.bbox_min;
    let max = build.bbox_max;
    let size = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
    CadStatus {
        active: true,
        kind: build.kind.clone(),
        title: build.title.clone(),
        source: build.source.clone(),
        shape: build.label.clone(),
        volume: build.volume,
        surface_area: build.surface_area,
        bbox: format!("{:.2} x {:.2} x {:.2}", size[0], size[1], size[2]),
        topology: format!(
            "F {} / E {} / V {}",
            build.face_count, build.edge_count, build.vertex_count
        ),
        mesh: format!(
            "V {} / T {}",
            build.mesh.positions.len(),
            build.mesh.triangles
        ),
        deflection: build.spec.deflection,
        width: build.spec.width,
        depth: build.spec.depth,
        height: build.spec.height,
        radius: build.spec.radius,
        top_radius: build.spec.top_radius,
        major_radius: build.spec.major_radius,
        minor_radius: build.spec.minor_radius,
        hole_radius: build.spec.hole_radius,
        document_id: build.document_id.clone(),
        revision_id: build.revision_id,
        error: None,
    }
}

pub fn error_status(spec: &CadSpec, message: String) -> CadStatus {
    CadStatus {
        active: false,
        kind: spec.kind.as_str().to_string(),
        title: spec.kind.title().to_string(),
        source: spec.kind.source().to_string(),
        shape: spec.label(),
        deflection: spec.deflection,
        width: spec.width,
        depth: spec.depth,
        height: spec.height,
        radius: spec.radius,
        top_radius: spec.top_radius,
        major_radius: spec.major_radius,
        minor_radius: spec.minor_radius,
        hole_radius: spec.hole_radius,
        error: Some(message),
        ..Default::default()
    }
}

pub fn apply_cad_scene(engine: &mut Engine, build: &CadBuild) -> CadSceneTarget {
    engine.world_mut().engines = None;
    engine.continuous_redraw = false;
    let spec = geometry_spec_from_build(build);
    let spec_id = spec.spec_id;
    let (scene, node) = build_scene(build, spec);
    engine.load_scene(scene);
    reset_cad_camera(engine, build);
    CadSceneTarget {
        node,
        base: CadRefinementBase {
            shape: build.shape.clone(),
            spec_id,
            base_deflection: build.spec.deflection,
            bounds_center: bbox_center(build).to_array(),
        },
    }
}

/// Build the canonical geometry document for a tessellated B-Rep build.
pub fn geometry_spec_from_build(build: &CadBuild) -> GeometrySpec {
    let spec_id = cad_spec_id(build);
    let bounds = tessellation_bounds(&build.mesh, &build.wireframe);
    assemble_geometry_spec(
        spec_id,
        spec_id.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 1,
        &build.mesh,
        &build.parts,
        &build.wireframe,
        bounds,
        RefinementMode::ScreenSpace,
    )
}

/// Re-tessellate the bound B-Rep shape for one screen-space request.
pub fn refine_cad_spec(
    base: &CadRefinementBase,
    request: &GeometrySpecRequest,
) -> Result<GeometrySpec, String> {
    let deflection = screen_space_deflection(base, request);
    let tessellation = harness_cad::tessellate_shape(&base.shape, deflection)?;
    let bounds = tessellation_bounds(&tessellation.mesh, &tessellation.wireframe);
    let revision = refinement_revision(base.spec_id, request, deflection);
    let spec = assemble_geometry_spec(
        base.spec_id,
        revision,
        &tessellation.mesh,
        &tessellation.parts,
        &tessellation.wireframe,
        bounds,
        RefinementMode::ScreenSpace,
    );
    spec.validate()
        .map_err(|err| format!("refined CAD geometry spec is invalid: {err}"))?;
    Ok(spec)
}

fn cad_spec_id(build: &CadBuild) -> u64 {
    let id = build.shape.shape_id();
    if id == 0 {
        0x4341_445F_5350_4543
    } else {
        id
    }
}

fn screen_space_deflection(base: &CadRefinementBase, request: &GeometrySpecRequest) -> f64 {
    let base_deflection = base.base_deflection.clamp(1e-4, 1.0);
    let center = Vec3::from_array(base.bounds_center);
    let world_units = request.world_units_per_pixel(center);
    let target_px =
        (request.policy.pixel_error_target.max(0.1) * request.sanitized_quality_scale()).max(0.1);
    let desired = if world_units.is_finite() && world_units > 0.0 {
        world_units as f64 * target_px as f64
    } else {
        base_deflection
    };
    // Screen-space refinement may refine below the authored deflection, but
    // must never coarsen the geometry beyond it.
    let min_deflection = (base_deflection * 0.1).max(1e-4);
    desired.clamp(min_deflection, base_deflection)
}

fn refinement_revision(
    spec_id: u64,
    request: &GeometrySpecRequest,
    deflection: f64,
) -> u64 {
    let mut hasher = DefaultHasher::new();
    spec_id.hash(&mut hasher);
    request.view_key().hash(&mut hasher);
    request.policy_key().hash(&mut hasher);
    deflection.to_bits().hash(&mut hasher);
    let value = hasher.finish();
    if value == 0 {
        1
    } else {
        value
    }
}

fn assemble_geometry_spec(
    spec_id: u64,
    source_revision: u64,
    mesh: &CadMesh,
    parts: &[CadPartRange],
    wireframe: &[Vec<[f32; 3]>],
    bounds: GeometryBounds,
    refinement: RefinementMode,
) -> GeometrySpec {
    let mut spec = GeometrySpec::new(spec_id, source_revision, GeometryFidelity::brep());
    spec.refinement = refinement;
    spec.bounds = bounds;
    spec.vertices = mesh
        .positions
        .iter()
        .enumerate()
        .map(|(index, position)| GeometryVertex {
            position: *position,
            normal: mesh
                .normals
                .get(index)
                .copied()
                .filter(|n| n.iter().all(|c| c.is_finite()))
                .unwrap_or([0.0, 1.0, 0.0]),
            texcoord: [0.0, 0.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
        })
        .collect();
    spec.indices = mesh.indices.clone();
    spec.parts = parts
        .iter()
        .map(|part| GeometryPart {
            index_start: part.index_start,
            index_count: part.index_count,
            material_slot: 0,
            face_id: part.face_id,
        })
        .collect();
    let mut feature_edges: Vec<[f32; 3]> = Vec::new();
    for polyline in wireframe {
        for pair in polyline.windows(2) {
            if pair[0].iter().all(|c| c.is_finite())
                && pair[1].iter().all(|c| c.is_finite())
            {
                feature_edges.push(pair[0]);
                feature_edges.push(pair[1]);
            }
        }
    }
    spec.push_edge_set(
        EdgeSetKind::Feature,
        EdgeSource::TopologicalTrim,
        feature_edges,
    );
    if let Err(err) = spec.validate() {
        eprintln!("CAD geometry spec validation failed: {err}");
    }
    spec
}

fn tessellation_bounds(mesh: &CadMesh, wireframe: &[Vec<[f32; 3]>]) -> GeometryBounds {
    let mut bounds = GeometryBounds::empty();
    let mut include = |point: [f32; 3]| {
        for axis in 0..3 {
            bounds.min[axis] = bounds.min[axis].min(point[axis]);
            bounds.max[axis] = bounds.max[axis].max(point[axis]);
        }
    };
    for position in &mesh.positions {
        include(*position);
    }
    for polyline in wireframe {
        for position in polyline {
            include(*position);
        }
    }
    if bounds.min[0] > bounds.max[0] {
        GeometryBounds::empty()
    } else {
        bounds
    }
}

pub fn reset_cad_camera(engine: &mut Engine, build: &CadBuild) {
    let center = bbox_center(build);
    let radius = bbox_radius(build).max(0.25);
    let direction = Vec3::new(0.72, 0.58, 1.0).normalize();
    let eye = center + direction * (radius * CAMERA_FIT_FACTOR);
    set_camera_up(engine, center, eye, Vec3::Y);
}

pub const STANDARD_VIEWS: [&str; 7] = [
    "top", "bottom", "front", "back", "left", "right", "iso",
];

/// Apply a standard view preset to the active model camera.
///
/// The mesh is stored in render coordinates (Y up, converted from OCCT Z up by
/// `harness-cad`), so presets are expressed in render coordinates and keep
/// `up` on the horizontal plane.
pub fn set_standard_view(engine: &mut Engine, build: &CadBuild, view: &str) -> Result<(), String> {
    let center = bbox_center(build);
    let radius = bbox_radius(build).max(0.25);
    let distance = (radius * CAMERA_FIT_FACTOR).max(0.5);
    let (direction, up) = match view.trim().to_ascii_lowercase().as_str() {
        "top" => (Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, -1.0)),
        "bottom" => (Vec3::new(0.0, -1.0, 0.0), Vec3::new(0.0, 0.0, 1.0)),
        "front" => (Vec3::new(0.0, 0.0, 1.0), Vec3::Y),
        "back" => (Vec3::new(0.0, 0.0, -1.0), Vec3::Y),
        "left" => (Vec3::new(-1.0, 0.0, 0.0), Vec3::Y),
        "right" => (Vec3::new(1.0, 0.0, 0.0), Vec3::Y),
        "iso" => (Vec3::new(1.0, 0.85, 1.0).normalize(), Vec3::Y),
        other => {
            return Err(format!(
                "standard view must be top, bottom, front, back, left, right, or iso, got '{other}'"
            ))
        }
    };
    set_camera_up(engine, center, center + direction * distance, up);
    Ok(())
}

fn bbox_center(build: &CadBuild) -> Vec3 {
    let min = build.bbox_min;
    let max = build.bbox_max;
    Vec3::new(
        (min[0] + max[0]) * 0.5,
        (min[1] + max[1]) * 0.5,
        (min[2] + max[2]) * 0.5,
    )
}

fn bbox_radius(build: &CadBuild) -> f32 {
    let min = build.bbox_min;
    let max = build.bbox_max;
    let extent = Vec3::new(max[0] - min[0], max[1] - min[1], max[2] - min[2]);
    extent.length() * 0.5
}

fn build_scene(build: &CadBuild, spec: GeometrySpec) -> (SceneGraph, NodeId) {
    let mut scene = Scene::new();
    let center = bbox_center(build);
    let radius = bbox_radius(build).max(0.25);

    let direction = Vec3::new(0.72, 0.58, 1.0).normalize();
    let eye = center + direction * (radius * CAMERA_FIT_FACTOR);
    scene.set_camera(PerspectiveCamera::look_at(
        eye,
        center,
        Vec3::Y,
        FRAC_PI_4,
        800.0 / 600.0,
    ));

    scene.add_light(DirectionalLight::sun(Vec3::new(-0.55, -0.85, -0.45), 1.45));
    scene.add_light(
        DirectionalLight::sun(Vec3::new(0.65, -0.35, 0.55), 0.55).color(0.62, 0.72, 1.0),
    );
    scene.add_point_light(PointLight::new(
        center + Vec3::new(radius * 1.4, radius * 2.0, radius * 1.6),
        Vec3::new(1.0, 0.95, 0.88),
        16.0,
    ));
    scene.add_hemisphere_light(HemisphereLight::new(
        Vec3::new(0.55, 0.62, 0.74),
        Vec3::new(0.22, 0.20, 0.18),
        0.55,
    ));

    let mesh = Mesh::from_geometry_spec(spec).material(
        Material::pbr()
            .base_color(0.74, 0.78, 0.84)
            .metallic(0.08)
            .roughness(0.55),
    );
    let handle = scene.add(mesh);
    let node = find_spec_ifs_node(scene.graph(), handle.id()).unwrap_or(handle.id());
    (scene.build(), node)
}

fn find_spec_ifs_node(graph: &SceneGraph, root: NodeId) -> Option<NodeId> {
    let entry = graph.get(root)?;
    if let NodeData::IndexedFaceSet(ifs) = &entry.data {
        if ifs.geometry_spec.is_some() {
            return Some(root);
        }
    }
    for child in &entry.children {
        if let Some(found) = find_spec_ifs_node(graph, *child) {
            return Some(found);
        }
    }
    None
}
