//! Bridge from dogs (OCCT) B-Rep builds into rustcoin3d scenes.

use std::f32::consts::FRAC_PI_4;

use rc3d_core::math::Vec3;
use rc3d_engine_api::Engine;
use rc3d_scene::SceneGraph;
use rc3d_scene_api::{DirectionalLight, Material, Mesh, PerspectiveCamera, PointLight, Scene};

use harness_cad::{CadBuild, CadSpec};

use crate::scenes::set_camera_up;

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

pub fn apply_cad_scene(engine: &mut Engine, build: &CadBuild) {
    engine.world_mut().engines = None;
    engine.continuous_redraw = false;
    engine.load_scene(build_scene(build));
    reset_cad_camera(engine, build);
}

pub fn reset_cad_camera(engine: &mut Engine, build: &CadBuild) {
    let center = bbox_center(build);
    let radius = bbox_radius(build).max(0.25);
    let direction = Vec3::new(0.72, 0.58, 1.0).normalize();
    let eye = center + direction * (radius * 3.4);
    set_camera_up(engine, center, eye, Vec3::Y);
}

pub const STANDARD_VIEWS: [&str; 7] = [
    "top", "bottom", "front", "back", "left", "right", "iso",
];

/// Apply a CAD Z-up standard view preset to the active model camera.
pub fn set_standard_view(engine: &mut Engine, build: &CadBuild, view: &str) -> Result<(), String> {
    let center = bbox_center(build);
    let radius = bbox_radius(build).max(0.25);
    let distance = (radius * 3.4).max(0.5);
    let (direction, up) = match view.trim().to_ascii_lowercase().as_str() {
        "top" => (Vec3::new(0.0, 0.0, 1.0), Vec3::Y),
        "bottom" => (Vec3::new(0.0, 0.0, -1.0), Vec3::Y),
        "front" => (Vec3::new(0.0, -1.0, 0.0), Vec3::Z),
        "back" => (Vec3::new(0.0, 1.0, 0.0), Vec3::Z),
        "left" => (Vec3::new(-1.0, 0.0, 0.0), Vec3::Z),
        "right" => (Vec3::new(1.0, 0.0, 0.0), Vec3::Z),
        "iso" => (Vec3::new(1.0, -1.0, 0.85).normalize(), Vec3::Z),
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

fn build_scene(build: &CadBuild) -> SceneGraph {
    let mut scene = Scene::new();
    let center = bbox_center(build);
    let radius = bbox_radius(build).max(0.25);

    let direction = Vec3::new(0.72, 0.58, 1.0).normalize();
    let eye = center + direction * (radius * 3.4);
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

    let positions: Vec<Vec3> = build
        .mesh
        .positions
        .iter()
        .map(|p| Vec3::new(p[0], p[1], p[2]))
        .collect();
    let normals: Vec<Vec3> = build
        .mesh
        .normals
        .iter()
        .map(|n| Vec3::new(n[0], n[1], n[2]))
        .collect();
    let mesh = Mesh::from_raw(&positions, &build.mesh.indices)
        .with_normals(normals)
        .material(
            Material::pbr()
                .base_color(0.74, 0.78, 0.84)
                .metallic(0.35)
                .roughness(0.32),
        );
    scene.add(mesh);

    scene.build()
}
