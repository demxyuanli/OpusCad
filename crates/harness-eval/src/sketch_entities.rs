//! Datum/local-frame and curve-sketch entity acceptance suite (FR-CAD-08).

use std::fs;
use std::path::Path;

use harness_agent::ToolExecutor;
use harness_cad::{BooleanOp, CadBuild, CadDocument, LocalFrame, Plane, ProjectFile, SketchEntity};
use serde::{Deserialize, Serialize};

use crate::executor::{ApprovalPolicy, HeadlessExecutor};

pub const SKETCH_ENTITIES_REPORT_FORMAT: &str = "opuscad-sketch-entities-report";
pub const SKETCH_ENTITIES_REPORT_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SketchEntityScenarioReport {
    pub id: String,
    pub passed: bool,
    pub assertions: Vec<String>,
    #[serde(default)]
    pub failure_category: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub volume: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct SketchEntityMetrics {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub entity_scenarios: usize,
    pub frame_scenarios: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SketchEntityReport {
    pub format: String,
    pub version: u32,
    pub metrics: SketchEntityMetrics,
    pub scenarios: Vec<SketchEntityScenarioReport>,
}

impl SketchEntityReport {
    pub fn write(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|err| {
                    format!("failed to create sketch entities report directory: {err}")
                })?;
            }
        }
        let text = serde_json::to_string_pretty(self)
            .map_err(|err| format!("failed to encode sketch entities report: {err}"))?;
        fs::write(path, text)
            .map_err(|err| format!("failed to write sketch entities report: {err}"))
    }
}

struct ScenarioDef {
    id: &'static str,
    frame_scenario: bool,
    run: fn() -> Result<(Vec<String>, Option<f64>), String>,
}

fn ensure(condition: bool, message: impl Into<String>) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

fn close_enough(actual: f64, expected: f64, tolerance: f64, label: &str) -> Result<(), String> {
    ensure(
        (actual - expected).abs() <= tolerance,
        format!("{label}: expected {expected:.4} +/- {tolerance:.4}, got {actual:.4}"),
    )
}

fn approved_executor() -> Result<HeadlessExecutor, String> {
    let mut executor = HeadlessExecutor::new()?;
    executor.set_approval_policy(ApprovalPolicy::ApproveAll);
    Ok(executor)
}

fn ensure_valid(build: &CadBuild, label: &str) -> Result<(), String> {
    ensure(
        build.verification.passed,
        format!("{label} failed verification: {}", build.verification.summary()),
    )?;
    ensure(
        build.volume.is_finite() && build.volume > 0.0,
        format!("{label} produced invalid volume {}", build.volume),
    )
}

fn circle_extrude_offset_plane() -> Result<(Vec<String>, Option<f64>), String> {
    let mut executor = approved_executor()?;
    let segments = 64u32;
    let entities = vec![SketchEntity::Circle {
        center: [0.0, 0.0],
        radius: 2.0,
        segments,
    }];
    let frame = LocalFrame::new([0.0, 0.0, 5.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0])?;
    let height = 3.0;
    let build = executor.extrude(
        Plane::Xy,
        Vec::new(),
        Vec::new(),
        Vec::new(),
        entities,
        Vec::new(),
        Some(frame),
        BooleanOp::Fuse,
        height,
        0.05,
    )?;
    ensure_valid(&build, "circle extrude")?;
    let polygon_area =
        0.5 * segments as f64 * 4.0 * (2.0 * std::f64::consts::PI / segments as f64).sin();
    close_enough(build.volume, polygon_area * height, 0.1, "circle extrude volume")?;
    // CadBuild bounds live in render coordinates: world (x, y, z) -> (x, z, -y).
    ensure(
        (build.bbox_min[0] as f64 + 2.0).abs() <= 1e-3
            && (build.bbox_max[0] as f64 - 2.0).abs() <= 1e-3
            && (build.bbox_min[1] as f64 - 5.0).abs() <= 1e-3
            && (build.bbox_max[1] as f64 - 8.0).abs() <= 1e-3
            && (build.bbox_min[2] as f64 + 2.0).abs() <= 1e-3
            && (build.bbox_max[2] as f64 - 2.0).abs() <= 1e-3,
        format!(
            "offset plane bounds min={:?} max={:?}, expected render X/Z=[-2, 2] and Y=[5, 8]",
            build.bbox_min, build.bbox_max
        ),
    )?;
    let assertions = vec![
        "circle entity resolved to a closed tessellated loop".to_string(),
        "offset local frame shifted extrusion origin to Z=5".to_string(),
        "extruded volume matches tessellated circle area x height".to_string(),
    ];
    Ok((assertions, Some(build.volume)))
}

fn arc_line_chain_extrude() -> Result<(Vec<String>, Option<f64>), String> {
    let mut executor = approved_executor()?;
    let segments = 64u32;
    let radius = 2.0;
    let entities = vec![
        SketchEntity::Line {
            start: [-radius, 0.0],
            end: [radius, 0.0],
        },
        SketchEntity::Arc {
            center: [0.0, 0.0],
            radius,
            start_deg: 0.0,
            end_deg: 180.0,
            segments,
        },
    ];
    let height = 5.0;
    let build = executor.extrude(
        Plane::Xy,
        Vec::new(),
        Vec::new(),
        Vec::new(),
        entities,
        Vec::new(),
        None,
        BooleanOp::Fuse,
        height,
        0.05,
    )?;
    ensure_valid(&build, "arc-line extrude")?;
    let half_polygon_area =
        0.5 * segments as f64 * radius * radius * (std::f64::consts::PI / segments as f64).sin();
    close_enough(build.volume, half_polygon_area * height, 0.1, "arc-line extrude volume")?;
    let assertions = vec![
        "line and arc entities joined into a closed loop".to_string(),
        "half-disc extrusion volume matches analytic tessellation".to_string(),
    ];
    Ok((assertions, Some(build.volume)))
}

fn spline_and_hole_entities() -> Result<(Vec<String>, Option<f64>), String> {
    let mut executor = approved_executor()?;
    let segments = 32u32;
    let outer = vec![SketchEntity::Circle {
        center: [0.0, 0.0],
        radius: 3.0,
        segments,
    }];
    let hole = vec![SketchEntity::Circle {
        center: [0.0, 0.0],
        radius: 1.0,
        segments: 24,
    }];
    let height = 2.0;
    let build = executor.extrude(
        Plane::Xy,
        Vec::new(),
        Vec::new(),
        Vec::new(),
        outer,
        vec![hole],
        None,
        BooleanOp::Fuse,
        height,
        0.05,
    )?;
    ensure_valid(&build, "circle hole extrude")?;
    let outer_area =
        0.5 * segments as f64 * 9.0 * (2.0 * std::f64::consts::PI / segments as f64).sin();
    let hole_area = 0.5 * 24.0 * (2.0 * std::f64::consts::PI / 24.0).sin();
    close_enough(
        build.volume,
        (outer_area - hole_area) * height,
        0.2,
        "circle hole extrude volume",
    )?;

    let mut spline_executor = approved_executor()?;
    let spline = vec![SketchEntity::Spline {
        points: vec![[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]],
        segments: 12,
        closed: true,
    }];
    let spline_build = spline_executor.extrude(
        Plane::Xy,
        Vec::new(),
        Vec::new(),
        Vec::new(),
        spline,
        Vec::new(),
        None,
        BooleanOp::Fuse,
        1.5,
        0.05,
    )?;
    ensure_valid(&spline_build, "closed spline extrude")?;
    let assertions = vec![
        "circle hole entities cut a through hole".to_string(),
        "closed spline entity resolved and extruded to a valid solid".to_string(),
    ];
    Ok((assertions, Some(spline_build.volume)))
}

fn spline_path_sweep() -> Result<(Vec<String>, Option<f64>), String> {
    let mut executor = approved_executor()?;
    let profile = vec![SketchEntity::Circle {
        center: [0.0, 0.0],
        radius: 0.5,
        segments: 16,
    }];
    let path = vec![
        SketchEntity::Line {
            start: [0.0, 0.0],
            end: [3.0, 0.0],
        },
        SketchEntity::Arc {
            center: [3.0, 1.0],
            radius: 1.0,
            start_deg: 270.0,
            end_deg: 90.0,
            segments: 16,
        },
        SketchEntity::Spline {
            points: vec![[3.0, 2.0], [4.5, 2.5], [6.0, 2.0]],
            segments: 8,
            closed: false,
        },
    ];
    let build = executor.path_sweep(
        Plane::Xy,
        Vec::new(),
        Vec::new(),
        Vec::new(),
        profile,
        Vec::new(),
        path,
        None,
        Vec::new(),
        BooleanOp::Fuse,
        false,
        0.1,
    )?;
    ensure_valid(&build, "entity path sweep")?;
    let assertions = vec![
        "line/arc/spline path entities resolved into one open polyline".to_string(),
        "circle profile swept along curved path to a valid solid".to_string(),
    ];
    Ok((assertions, Some(build.volume)))
}

fn local_frame_rotation_and_project_roundtrip() -> Result<(Vec<String>, Option<f64>), String> {
    let frame = LocalFrame::new([5.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0])?;
    let profile = vec![[-1.0, 0.0], [1.0, 0.0], [1.0, 2.0], [-1.0, 2.0]];
    let entities = vec![
        SketchEntity::Line {
            start: [-1.0, 0.0],
            end: [1.0, 0.0],
        },
        SketchEntity::Line {
            start: [1.0, 0.0],
            end: [1.0, 2.0],
        },
        SketchEntity::Line {
            start: [1.0, 2.0],
            end: [-1.0, 2.0],
        },
        SketchEntity::Line {
            start: [-1.0, 2.0],
            end: [-1.0, 0.0],
        },
    ];
    let document = CadDocument::from_extrude_sketch(
        Plane::Xy,
        profile,
        Vec::new(),
        Vec::new(),
        entities,
        Vec::new(),
        Some(frame.clone()),
        BooleanOp::Fuse,
        3.0,
        0.05,
    )?;
    let build = document.to_build()?;
    ensure_valid(&build, "rotated local frame extrude")?;
    // World frame maps u->Y, v->Z, normal->X, so world bounds are
    // X=[5,8], Y=[-1,1], Z=[0,2]; render bounds are (x, z, -y).
    ensure(
        (build.bbox_min[0] as f64 - 5.0).abs() <= 1e-3
            && (build.bbox_max[0] as f64 - 8.0).abs() <= 1e-3
            && (build.bbox_min[1] as f64 - 0.0).abs() <= 1e-3
            && (build.bbox_max[1] as f64 - 2.0).abs() <= 1e-3
            && (build.bbox_min[2] as f64 + 1.0).abs() <= 1e-3
            && (build.bbox_max[2] as f64 - 1.0).abs() <= 1e-3,
        format!(
            "rotated frame render bounds min={:?} max={:?}, expected [5,0,-1]..[8,2,1]",
            build.bbox_min, build.bbox_max
        ),
    )?;

    let project: ProjectFile = document.to_project();
    let encoded = serde_json::to_string(&project)
        .map_err(|err| format!("failed to serialize project: {err}"))?;
    let decoded: ProjectFile = serde_json::from_str(&encoded)
        .map_err(|err| format!("failed to deserialize project: {err}"))?;
    let restored = CadDocument::from_project(decoded, None)?;
    let restored_build = restored.to_build()?;
    ensure_valid(&restored_build, "restored frame project")?;
    close_enough(
        restored_build.volume,
        build.volume,
        1e-4,
        "restored project volume",
    )?;
    ensure(
        encoded.contains("\"entities\"") && encoded.contains("\"frame\""),
        "project JSON did not persist sketch entities and local frame",
    )?;

    let mut edited = restored.clone();
    let edit = harness_cad::FeatureEdit {
        height: Some(4.0),
        ..Default::default()
    };
    edited.edit_feature(1, &edit)?;
    let edited_build = edited.to_build()?;
    close_enough(
        edited_build.volume,
        build.volume * (4.0 / 3.0),
        1e-3,
        "edited frame extrude volume",
    )?;

    let assertions = vec![
        "rotated local frame mapped sketch u/v axes onto global Y/Z".to_string(),
        "project JSON persisted entities and local frame".to_string(),
        "project reload reproduced the volume without drift".to_string(),
        "feature_edit height replay preserved entity loop and frame".to_string(),
    ];
    Ok((assertions, Some(edited_build.volume)))
}

pub fn run_sketch_entities_suite() -> SketchEntityReport {
    let scenarios = [
        ScenarioDef {
            id: "circle_offset_frame",
            frame_scenario: true,
            run: circle_extrude_offset_plane,
        },
        ScenarioDef {
            id: "arc_line_chain",
            frame_scenario: false,
            run: arc_line_chain_extrude,
        },
        ScenarioDef {
            id: "spline_and_hole_entities",
            frame_scenario: false,
            run: spline_and_hole_entities,
        },
        ScenarioDef {
            id: "spline_path_sweep",
            frame_scenario: false,
            run: spline_path_sweep,
        },
        ScenarioDef {
            id: "local_frame_roundtrip",
            frame_scenario: true,
            run: local_frame_rotation_and_project_roundtrip,
        },
    ];
    let mut reports = Vec::with_capacity(scenarios.len());
    let mut metrics = SketchEntityMetrics::default();
    for scenario in scenarios {
        let result = (scenario.run)();
        let report = match result {
            Ok((assertions, volume)) => {
                metrics.passed += 1;
                if scenario.frame_scenario {
                    metrics.frame_scenarios += 1;
                } else {
                    metrics.entity_scenarios += 1;
                }
                SketchEntityScenarioReport {
                    id: scenario.id.to_string(),
                    passed: true,
                    assertions,
                    failure_category: None,
                    error: None,
                    volume,
                }
            }
            Err(error) => {
                metrics.failed += 1;
                SketchEntityScenarioReport {
                    id: scenario.id.to_string(),
                    passed: false,
                    assertions: Vec::new(),
                    failure_category: Some("sketch_entities".to_string()),
                    error: Some(error),
                    volume: None,
                }
            }
        };
        metrics.total += 1;
        reports.push(report);
    }
    SketchEntityReport {
        format: SKETCH_ENTITIES_REPORT_FORMAT.to_string(),
        version: SKETCH_ENTITIES_REPORT_VERSION,
        metrics,
        scenarios: reports,
    }
}
