//! Deterministic engineering-intent assertions evaluated against B-Rep geometry.

use occt_topo::bbox_from_geometry::shape_bbox;

use occt_topo::brep_tool::BRepTool;
use occt_topo::topo_tools::edges_of;
use serde::{Deserialize, Serialize};

use crate::evidence::{AssertionResult, IntentReport, Measurement};
use crate::model::CadBuild;
use crate::unit::Unit;

pub const INTENT_SPEC_FORMAT: &str = "opuscad-intent-spec";
pub const INTENT_SPEC_VERSION: u32 = 1;

fn default_true() -> bool {
    true
}

fn default_one() -> usize {
    1
}

fn default_unit() -> Unit {
    Unit::Millimeter
}

/// One engineering assertion authored in `IntentSpec::unit`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum IntentAssertion {
    BoundingBox {
        #[serde(default)]
        name: Option<String>,
        expected: [f64; 3],
        tolerance: f64,
    },
    VolumeRange {
        #[serde(default)]
        name: Option<String>,
        min: f64,
        max: f64,
    },
    HoleCount {
        #[serde(default)]
        name: Option<String>,
        expected: usize,
    },
    HoleDiameter {
        #[serde(default)]
        name: Option<String>,
        expected: f64,
        tolerance: f64,
    },
    HolePositions {
        #[serde(default)]
        name: Option<String>,
        positions: Vec<[f64; 3]>,
        tolerance: f64,
    },
    ThroughHole {
        #[serde(default)]
        name: Option<String>,
        #[serde(default = "default_true")]
        expected: bool,
    },
    FilletRadius {
        #[serde(default)]
        name: Option<String>,
        expected: f64,
        tolerance: f64,
        #[serde(default = "default_one")]
        min_edges: usize,
    },
    MinWallThickness {
        #[serde(default)]
        name: Option<String>,
        min: f64,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct IntentSpec {
    pub format: String,
    pub version: u32,
    pub task: String,
    #[serde(default = "default_unit")]
    pub unit: Unit,
    #[serde(default)]
    pub assertions: Vec<IntentAssertion>,
}

#[derive(Clone, Debug, Default)]
pub struct HoleMeasurement {
    pub center: [f64; 3],
    pub diameter: f64,
    pub z_min: f64,
    pub z_max: f64,
    pub through: bool,
}

#[derive(Clone, Debug, Default)]
pub struct GeometryMeasurements {
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
    pub bbox_size: [f64; 3],
    pub volume: f64,
    pub surface_area: f64,
    pub holes: Vec<HoleMeasurement>,
    pub fillet_arcs: Vec<f64>,
}

#[derive(Clone, Debug)]
pub struct IntentEvaluation {
    pub report: IntentReport,
    pub measurements: Vec<Measurement>,
    pub geometry: GeometryMeasurements,
}

impl IntentSpec {
    pub fn north_star() -> Result<Self, String> {
        let text = include_str!("../../../benchmarks/north-star-task.json");
        let spec: Self = serde_json::from_str(text)
            .map_err(|err| format!("invalid north-star task spec: {err}"))?;
        spec.validate()?;
        Ok(spec)
    }

    pub fn parse_json(text: &str) -> Result<Self, String> {
        let spec: Self = serde_json::from_str(text)
            .map_err(|err| format!("invalid intent spec JSON: {err}"))?;
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.format != INTENT_SPEC_FORMAT {
            return Err(format!("unsupported intent spec format: {}", self.format));
        }
        if self.version != INTENT_SPEC_VERSION {
            return Err(format!(
                "unsupported intent spec version {}; expected {INTENT_SPEC_VERSION}",
                self.version
            ));
        }
        if self.task.trim().is_empty() {
            return Err("intent task name is empty".to_string());
        }
        for assertion in &self.assertions {
            validate_assertion(assertion)?;
        }
        Ok(())
    }

    pub fn summary(&self) -> String {
        let kinds: Vec<&str> = self
            .assertions
            .iter()
            .map(|assertion| match assertion {
                IntentAssertion::BoundingBox { .. } => "bounding_box",
                IntentAssertion::VolumeRange { .. } => "volume_range",
                IntentAssertion::HoleCount { .. } => "hole_count",
                IntentAssertion::HoleDiameter { .. } => "hole_diameter",
                IntentAssertion::HolePositions { .. } => "hole_positions",
                IntentAssertion::ThroughHole { .. } => "through_hole",
                IntentAssertion::FilletRadius { .. } => "fillet_radius",
                IntentAssertion::MinWallThickness { .. } => "min_wall_thickness",
            })
            .collect();
        format!(
            "{} (unit: {}, assertions: {})",
            self.task,
            self.unit.as_str(),
            kinds.join(", ")
        )
    }

    pub fn evaluate_build(&self, build: &CadBuild) -> IntentEvaluation {
        let geometry = analyze_build(build);
        let scale = build.unit.scale_from(self.unit);
        let volume_scale = scale * scale * scale;
        let mut assertions = Vec::with_capacity(self.assertions.len());
        for assertion in &self.assertions {
            assertions.push(evaluate_assertion(
                assertion,
                &geometry,
                build.unit.as_str(),
                scale,
                volume_scale,
            ));
        }
        let passed = !assertions.is_empty() && assertions.iter().all(|item| item.passed);
        let report = IntentReport {
            configured: true,
            passed,
            task: Some(self.task.clone()),
            assertions,
        };
        let measurements = build_measurements(
            &self.assertions,
            &geometry,
            build.unit.as_str(),
            scale,
            volume_scale,
        );
        IntentEvaluation {
            report,
            measurements,
            geometry,
        }
    }
}

fn validate_finite(name: &str, value: f64) -> Result<(), String> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(format!("intent value {name} must be finite"))
    }
}

fn validate_tolerance(value: f64) -> Result<(), String> {
    if value.is_finite() && value >= 0.0 {
        Ok(())
    } else {
        Err(format!(
            "intent tolerance must be non-negative and finite, got {value}"
        ))
    }
}

fn validate_assertion(assertion: &IntentAssertion) -> Result<(), String> {
    match assertion {
        IntentAssertion::BoundingBox {
            expected, tolerance, ..
        } => {
            for value in expected {
                validate_finite("bbox expected", *value)?;
            }
            if expected.iter().any(|value| *value <= 0.0) {
                return Err("bbox expected dimensions must be positive".to_string());
            }
            validate_tolerance(*tolerance)
        }
        IntentAssertion::VolumeRange { min, max, .. } => {
            validate_finite("volume min", *min)?;
            validate_finite("volume max", *max)?;
            if *min < 0.0 || *max < *min {
                return Err("volume range must satisfy 0 <= min <= max".to_string());
            }
            Ok(())
        }
        IntentAssertion::HoleCount { .. } => Ok(()),
        IntentAssertion::HoleDiameter {
            expected, tolerance, ..
        } => {
            validate_finite("hole diameter", *expected)?;
            if *expected <= 0.0 {
                return Err("hole diameter must be positive".to_string());
            }
            validate_tolerance(*tolerance)
        }
        IntentAssertion::HolePositions {
            positions, tolerance, ..
        } => {
            if positions.is_empty() {
                return Err("hole positions must not be empty".to_string());
            }
            for point in positions {
                for value in point {
                    validate_finite("hole position", *value)?;
                }
            }
            validate_tolerance(*tolerance)
        }
        IntentAssertion::ThroughHole { .. } => Ok(()),
        IntentAssertion::FilletRadius {
            expected,
            tolerance,
            min_edges,
            ..
        } => {
            validate_finite("fillet radius", *expected)?;
            if *expected <= 0.0 {
                return Err("fillet radius must be positive".to_string());
            }
            if *min_edges == 0 {
                return Err("fillet minimum edge count must be positive".to_string());
            }
            validate_tolerance(*tolerance)
        }
        IntentAssertion::MinWallThickness { min, .. } => {
            validate_finite("wall thickness", *min)?;
            if *min < 0.0 {
                return Err("wall thickness must be non-negative".to_string());
            }
            Ok(())
        }
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale3(a: [f64; 3], factor: f64) -> [f64; 3] {
    [a[0] * factor, a[1] * factor, a[2] * factor]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

fn circumcenter(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Option<[f64; 3]> {
    let ab = sub(b, a);
    let ac = sub(c, a);
    let normal = cross(ab, ac);
    let denom = 2.0 * dot(normal, normal);
    if denom <= 1e-18 {
        return None;
    }
    let ac_cross_n = cross(ac, normal);
    let n_cross_ab = cross(normal, ab);
    let offset = add(
        scale3(ac_cross_n, dot(ab, ab) / denom),
        scale3(n_cross_ab, dot(ac, ac) / denom),
    );
    Some(add(a, offset))
}

fn point_array(point: &occt_core::gp::GpPnt) -> [f64; 3] {
    [point.x(), point.y(), point.z()]
}

fn analyze_build(build: &CadBuild) -> GeometryMeasurements {
    let mut geometry = GeometryMeasurements {
        volume: build.volume,
        surface_area: build.surface_area,
        ..Default::default()
    };
    if let Some(bbox) = shape_bbox(&build.shape).get() {
        let (xmin, xmax, ymin, ymax, zmin, zmax) = bbox;
        geometry.bbox_min = [xmin, ymin, zmin];
        geometry.bbox_max = [xmax, ymax, zmax];
        geometry.bbox_size = [xmax - xmin, ymax - ymin, zmax - zmin];
    }
    let mut closed_edges: Vec<([f64; 3], f64)> = Vec::new();
    let mut arc_radii: Vec<f64> = Vec::new();
    for edge in edges_of(&build.shape) {
        let curve = BRepTool::edge_curve_adaptor_world(&edge)
            .or_else(|| BRepTool::edge_curve_world(&edge))
            .or_else(|| BRepTool::edge_curve(&edge));
        let Some(curve) = curve else {
            continue;
        };
        let radius = curve
            .gp_circ()
            .map(|circ| circ.radius())
            .or_else(|| curve.circle_radius());
        let Some(radius) = radius.filter(|value| value.is_finite() && *value > 0.0) else {
            continue;
        };
        let (first, last) = BRepTool::edge_parameters(&edge);
        if !(first.is_finite() && last.is_finite()) {
            continue;
        }
        let span = last - first;
        if span.abs() <= 1e-12 {
            continue;
        }
        let start = point_array(&curve.d0(first));
        let end = point_array(&curve.d0(last));
        let closed = norm(sub(end, start)) <= 1e-4_f64.max(radius * 1e-3);
        let center = if let Some(circ) = curve.gp_circ() {
            Some(point_array(&circ.location()))
        } else {
            let p0 = start;
            let p1 = point_array(&curve.d0(first + span * 0.25));
            let p2 = point_array(&curve.d0(first + span * 0.5));
            circumcenter(p0, p1, p2)
        };
        let Some(center) = center else {
            continue;
        };
        if closed {
            closed_edges.push((center, radius));
        } else if (span.abs() - std::f64::consts::TAU).abs() > 1e-3 {
            arc_radii.push(radius);
        }
    }
    let tol = 1e-3;
    let mut groups: Vec<(f64, f64, f64, Vec<f64>)> = Vec::new();
    for (center, radius) in closed_edges {
        if let Some(group) = groups.iter_mut().find(|(cx, cy, cr, _)| {
            (center[0] - *cx).abs() <= tol
                && (center[1] - *cy).abs() <= tol
                && (radius - *cr).abs() <= tol
        }) {
            group.3.push(center[2]);
        } else {
            groups.push((center[0], center[1], radius, vec![center[2]]));
        }
    }
    let outer_height = geometry.bbox_size[2];
    for (cx, cy, radius, zs) in groups {
        let z_min = zs.iter().copied().fold(f64::INFINITY, f64::min);
        let z_max = zs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let through = outer_height > 0.0
            && (z_max - z_min) >= outer_height - (outer_height * 1e-3).max(1e-2);
        geometry.holes.push(HoleMeasurement {
            center: [cx, cy, (z_min + z_max) * 0.5],
            diameter: radius * 2.0,
            z_min,
            z_max,
            through,
        });
    }
    geometry.holes.sort_by(|a, b| {
        a.center[0]
            .total_cmp(&b.center[0])
            .then(a.center[1].total_cmp(&b.center[1]))
            .then(a.diameter.total_cmp(&b.diameter))
    });
    geometry.fillet_arcs = arc_radii;
    geometry
}

fn format_vec3(values: [f64; 3], unit: &str) -> String {
    format!(
        "{:.3} x {:.3} x {:.3} {}",
        values[0], values[1], values[2], unit
    )
}

fn format_positions(holes: &[HoleMeasurement], unit: &str) -> String {
    if holes.is_empty() {
        return "none".to_string();
    }
    let points = holes
        .iter()
        .map(|hole| {
            format!(
                "[{:.3}, {:.3}, {:.3}]",
                hole.center[0], hole.center[1], hole.center[2]
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!("{points} {unit}")
}

fn format_diameters(holes: &[HoleMeasurement], unit: &str) -> String {
    if holes.is_empty() {
        return "none".to_string();
    }
    let values = holes
        .iter()
        .map(|hole| format!("{:.3}", hole.diameter))
        .collect::<Vec<_>>()
        .join(", ");
    format!("{values} {unit}")
}

fn evaluate_assertion(
    assertion: &IntentAssertion,
    geometry: &GeometryMeasurements,
    unit: &str,
    length_scale: f64,
    volume_scale: f64,
) -> AssertionResult {
    match assertion {
        IntentAssertion::BoundingBox {
            name,
            expected,
            tolerance,
        } => {
            let expected = expected.map(|value| value * length_scale);
            let tol = tolerance * length_scale;
            let diff = [
                (geometry.bbox_size[0] - expected[0]).abs(),
                (geometry.bbox_size[1] - expected[1]).abs(),
                (geometry.bbox_size[2] - expected[2]).abs(),
            ];
            let passed = diff.iter().all(|value| *value <= tol);
            AssertionResult {
                kind: "bounding_box".to_string(),
                name: name.clone(),
                expected: format!("{} +/- {:.3} {}", format_vec3(expected, unit), tol, unit),
                actual: format_vec3(geometry.bbox_size, unit),
                passed,
                detail: format!(
                    "max deviation {:.4} {unit} (tolerance {:.4} {unit})",
                    diff.iter().copied().fold(0.0, f64::max),
                    tol
                ),
                expected_value: None,
                actual_value: None,
                unit: unit.to_string(),
                tolerance: Some(tol),
            }
        }
        IntentAssertion::VolumeRange { name, min, max } => {
            let min = min * volume_scale;
            let max = max * volume_scale;
            let value = geometry.volume;
            let passed = value >= min - 1e-9 && value <= max + 1e-9;
            AssertionResult {
                kind: "volume_range".to_string(),
                name: name.clone(),
                expected: format!("[{min:.3}, {max:.3}] {unit}^3"),
                actual: format!("{value:.3} {unit}^3"),
                passed,
                detail: if passed {
                    format!("volume within range [{min:.3}, {max:.3}]")
                } else {
                    format!("volume {value:.3} outside [{min:.3}, {max:.3}]")
                },
                expected_value: None,
                actual_value: Some(value),
                unit: unit.to_string(),
                tolerance: None,
            }
        }
        IntentAssertion::HoleCount { name, expected } => {
            let actual = geometry.holes.len();
            AssertionResult {
                kind: "hole_count".to_string(),
                name: name.clone(),
                expected: format!("{expected} holes"),
                actual: format!("{actual} holes"),
                passed: actual == *expected,
                detail: format!("measured {actual} closed cylindrical holes"),
                expected_value: Some(*expected as f64),
                actual_value: Some(actual as f64),
                unit: "count".to_string(),
                tolerance: Some(0.0),
            }
        }
        IntentAssertion::HoleDiameter {
            name,
            expected,
            tolerance,
        } => {
            let expected = expected * length_scale;
            let tol = tolerance * length_scale;
            let passed = !geometry.holes.is_empty()
                && geometry
                    .holes
                    .iter()
                    .all(|hole| (hole.diameter - expected).abs() <= tol);
            AssertionResult {
                kind: "hole_diameter".to_string(),
                name: name.clone(),
                expected: format!("{expected:.3} +/- {tol:.3} {unit}"),
                actual: format_diameters(&geometry.holes, unit),
                passed,
                detail: if geometry.holes.is_empty() {
                    "no holes were detected".to_string()
                } else {
                    format!(
                        "{} hole(s) checked against {expected:.3} {unit}",
                        geometry.holes.len()
                    )
                },
                expected_value: Some(expected),
                actual_value: geometry.holes.first().map(|hole| hole.diameter),
                unit: unit.to_string(),
                tolerance: Some(tol),
            }
        }
        IntentAssertion::HolePositions {
            name,
            positions,
            tolerance,
        } => {
            let tol = tolerance * length_scale;
            let expected_points: Vec<[f64; 3]> = positions
                .iter()
                .map(|point| point.map(|value| value * length_scale))
                .collect();
            let mut remaining: Vec<&HoleMeasurement> = geometry.holes.iter().collect();
            let mut max_distance = 0.0_f64;
            let mut matched = 0usize;
            for expected in &expected_points {
                let mut best: Option<(usize, f64)> = None;
                for (index, hole) in remaining.iter().enumerate() {
                    let distance = norm(sub(hole.center, *expected));
                    if best.map(|(_, value)| distance < value).unwrap_or(true) {
                        best = Some((index, distance));
                    }
                }
                if let Some((index, distance)) = best {
                    if distance <= tol {
                        remaining.remove(index);
                        matched += 1;
                        max_distance = max_distance.max(distance);
                    }
                }
            }
            let passed =
                matched == expected_points.len() && geometry.holes.len() == expected_points.len();
            let expected_text = expected_points
                .iter()
                .map(|point| format!("[{:.3}, {:.3}, {:.3}]", point[0], point[1], point[2]))
                .collect::<Vec<_>>()
                .join(", ");
            AssertionResult {
                kind: "hole_positions".to_string(),
                name: name.clone(),
                expected: format!("[{expected_text}] +/- {tol:.3} {unit}"),
                actual: format_positions(&geometry.holes, unit),
                passed,
                detail: if passed {
                    format!(
                        "{matched} hole position(s) matched; max deviation {max_distance:.4} {unit}"
                    )
                } else {
                    format!(
                        "{matched}/{} expected hole position(s) matched within {tol:.3} {unit}",
                        expected_points.len()
                    )
                },
                expected_value: None,
                actual_value: None,
                unit: unit.to_string(),
                tolerance: Some(tol),
            }
        }
        IntentAssertion::ThroughHole { name, expected } => {
            let actual =
                !geometry.holes.is_empty() && geometry.holes.iter().all(|hole| hole.through);
            let passed = actual == *expected;
            AssertionResult {
                kind: "through_hole".to_string(),
                name: name.clone(),
                expected: format!("{expected}"),
                actual: format!("{actual}"),
                passed,
                detail: format!(
                    "{} hole(s) detected; {} through",
                    geometry.holes.len(),
                    geometry.holes.iter().filter(|hole| hole.through).count()
                ),
                expected_value: Some(if *expected { 1.0 } else { 0.0 }),
                actual_value: Some(if actual { 1.0 } else { 0.0 }),
                unit: "boolean".to_string(),
                tolerance: Some(0.0),
            }
        }
        IntentAssertion::FilletRadius {
            name,
            expected,
            tolerance,
            min_edges,
        } => {
            let expected = expected * length_scale;
            let tol = tolerance * length_scale;
            let matching = geometry
                .fillet_arcs
                .iter()
                .filter(|radius| (**radius - expected).abs() <= tol)
                .count();
            let passed = matching >= *min_edges;
            let actual_text = if geometry.fillet_arcs.is_empty() {
                "none".to_string()
            } else {
                geometry
                    .fillet_arcs
                    .iter()
                    .map(|radius| format!("{radius:.3} {unit}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            AssertionResult {
                kind: "fillet_radius".to_string(),
                name: name.clone(),
                expected: format!("r={expected:.3} +/- {tol:.3} {unit}, >= {min_edges} arc(s)"),
                actual: format!("{actual_text}; {matching} matching arc radius(es)"),
                passed,
                detail: format!("{matching} circular arc radius(es) within tolerance"),
                expected_value: Some(expected),
                actual_value: geometry.fillet_arcs.first().copied(),
                unit: unit.to_string(),
                tolerance: Some(tol),
            }
        }
        IntentAssertion::MinWallThickness { name, min } => {
            let min = min * length_scale;
            let wall = geometry
                .holes
                .iter()
                .map(|hole| {
                    let distances = [
                        hole.center[0] - geometry.bbox_min[0] - hole.diameter * 0.5,
                        geometry.bbox_max[0] - hole.center[0] - hole.diameter * 0.5,
                        hole.center[1] - geometry.bbox_min[1] - hole.diameter * 0.5,
                        geometry.bbox_max[1] - hole.center[1] - hole.diameter * 0.5,
                    ];
                    distances.iter().copied().fold(f64::INFINITY, f64::min)
                })
                .fold(f64::INFINITY, f64::min);
            let actual = if wall.is_finite() { wall } else { 0.0 };
            AssertionResult {
                kind: "min_wall_thickness".to_string(),
                name: name.clone(),
                expected: format!(">= {min:.3} {unit}"),
                actual: format!("{actual:.3} {unit}"),
                passed: !geometry.holes.is_empty() && actual >= min,
                detail: if geometry.holes.is_empty() {
                    "no holes were detected".to_string()
                } else {
                    format!("minimum remaining wall thickness {actual:.3} {unit}")
                },
                expected_value: Some(min),
                actual_value: Some(actual),
                unit: unit.to_string(),
                tolerance: None,
            }
        }
    }
}

fn measurement(
    name: &str,
    value: f64,
    unit: &str,
    method: &str,
    expected: Option<f64>,
    tolerance: Option<f64>,
) -> Measurement {
    Measurement {
        name: name.to_string(),
        value,
        unit: unit.to_string(),
        expected,
        tolerance,
        method: method.to_string(),
    }
}

fn find_bbox_expected(assertions: &[IntentAssertion], index: usize, scale: f64) -> Option<f64> {
    assertions.iter().find_map(|assertion| match assertion {
        IntentAssertion::BoundingBox { expected, .. } => Some(expected[index] * scale),
        _ => None,
    })
}

fn find_bbox_tolerance(assertions: &[IntentAssertion], scale: f64) -> Option<f64> {
    assertions.iter().find_map(|assertion| match assertion {
        IntentAssertion::BoundingBox { tolerance, .. } => Some(tolerance * scale),
        _ => None,
    })
}

fn find_hole_diameter(assertions: &[IntentAssertion], scale: f64) -> Option<(f64, f64)> {
    assertions.iter().find_map(|assertion| match assertion {
        IntentAssertion::HoleDiameter {
            expected, tolerance, ..
        } => Some((expected * scale, tolerance * scale)),
        _ => None,
    })
}

fn build_measurements(
    assertions: &[IntentAssertion],
    geometry: &GeometryMeasurements,
    unit: &str,
    length_scale: f64,
    volume_scale: f64,
) -> Vec<Measurement> {
    use std::collections::BTreeMap;
    let mut out = Vec::new();
    let volume_range = assertions.iter().find_map(|assertion| match assertion {
        IntentAssertion::VolumeRange { min, max, .. } => {
            Some((min * volume_scale, max * volume_scale))
        }
        _ => None,
    });
    out.push(measurement(
        "volume",
        geometry.volume,
        unit,
        "brep_gprop.volume",
        volume_range.map(|(min, max)| (min + max) * 0.5),
        volume_range.map(|(min, max)| (max - min) * 0.5),
    ));
    out.push(measurement(
        "surface_area",
        geometry.surface_area,
        unit,
        "tessellation.surface_area",
        None,
        None,
    ));
    let bbox_tol = find_bbox_tolerance(assertions, length_scale);
    for (axis, index) in [("x", 0usize), ("y", 1), ("z", 2)] {
        out.push(measurement(
            &format!("bbox_{axis}"),
            geometry.bbox_size[index],
            unit,
            "shape_bbox",
            find_bbox_expected(assertions, index, length_scale),
            bbox_tol,
        ));
    }
    out.push(measurement(
        "hole_count",
        geometry.holes.len() as f64,
        "count",
        "closed_circular_edge_groups",
        assertions.iter().find_map(|assertion| match assertion {
            IntentAssertion::HoleCount { expected, .. } => Some(*expected as f64),
            _ => None,
        }),
        Some(0.0),
    ));
    if let Some((expected, tol)) = find_hole_diameter(assertions, length_scale) {
        if let Some(value) = geometry.holes.first().map(|hole| hole.diameter) {
            out.push(measurement(
                "hole_diameter",
                value,
                unit,
                "closed_circular_edge_radius",
                Some(expected),
                Some(tol),
            ));
        }
    }
    let mut seen_radii: BTreeMap<i64, f64> = BTreeMap::new();
    for radius in &geometry.fillet_arcs {
        let key = (*radius * 1000.0).round() as i64;
        seen_radii.entry(key).or_insert(*radius);
    }
    for radius in seen_radii.into_values() {
        out.push(measurement(
            "fillet_radius",
            radius,
            unit,
            "circular_arc_radius",
            assertions.iter().find_map(|assertion| match assertion {
                IntentAssertion::FilletRadius { expected, .. } => Some(expected * length_scale),
                _ => None,
            }),
            assertions.iter().find_map(|assertion| match assertion {
                IntentAssertion::FilletRadius { tolerance, .. } => {
                    Some(tolerance * length_scale)
                }
                _ => None,
            }),
        ));
    }
    out
}

impl GeometryMeasurements {
    pub fn basic_measurements(&self, unit: &str) -> Vec<Measurement> {
        vec![
            measurement(
                "volume",
                self.volume,
                unit,
                "brep_gprop.volume",
                None,
                None,
            ),
            measurement(
                "surface_area",
                self.surface_area,
                unit,
                "tessellation.surface_area",
                None,
                None,
            ),
            measurement("bbox_x", self.bbox_size[0], unit, "shape_bbox", None, None),
            measurement("bbox_y", self.bbox_size[1], unit, "shape_bbox", None, None),
            measurement("bbox_z", self.bbox_size[2], unit, "shape_bbox", None, None),
            measurement(
                "hole_count",
                self.holes.len() as f64,
                "count",
                "closed_circular_edge_groups",
                None,
                None,
            ),
        ]
    }
}

pub fn analyze_build_geometry(build: &CadBuild) -> GeometryMeasurements {
    analyze_build(build)
}

pub fn default_measurements(build: &CadBuild) -> Vec<Measurement> {
    analyze_build(build).basic_measurements(build.unit.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::CadDocument;
    use crate::feature::{BooleanOperand, BooleanOp};
    use crate::spec::{CadKind, CadSpec};

    fn hole_operand(x: f64, y: f64) -> BooleanOperand {
        let mut spec = CadSpec::for_kind(CadKind::Cylinder);
        spec.radius = 4.0;
        spec.height = 30.0;
        BooleanOperand {
            spec,
            translate: [x, y, -10.0],
            rotate_deg: [0.0, 0.0, 0.0],
        }
    }

    fn vertical_edge_indices(document: &CadDocument) -> Vec<usize> {
        let mut indices = Vec::new();
        for (index, edge) in edges_of(document.shape()).iter().enumerate() {
            let Some(curve) = BRepTool::edge_curve_world(edge) else {
                continue;
            };
            if !curve.is_line() {
                continue;
            }
            let first = curve.first_parameter();
            let last = curve.last_parameter();
            let p0 = curve.d0(first);
            let p1 = curve.d0(last);
            let dx = (p0.x() - p1.x()).abs();
            let dy = (p0.y() - p1.y()).abs();
            let dz = (p0.z() - p1.z()).abs();
            if dx < 1e-6 && dy < 1e-6 && dz > 1.0 {
                indices.push(index);
            }
        }
        indices
    }

    fn plate_with_holes(positions: &[[f64; 2]]) -> CadDocument {
        let mut spec = CadSpec::for_kind(CadKind::Box);
        spec.width = 120.0;
        spec.depth = 80.0;
        spec.height = 10.0;
        spec.deflection = 0.2;
        let mut document = CadDocument::from_spec(spec).expect("plate");
        let vertical = vertical_edge_indices(&document);
        assert_eq!(vertical.len(), 4, "vertical edges: {vertical:?}");
        document
            .apply_fillet(3.0, &vertical)
            .expect("fillet corners");
        for point in positions {
            document
                .apply_boolean(BooleanOp::Cut, &hole_operand(point[0], point[1]))
                .expect("cut hole");
        }
        document
    }

    #[test]
    fn north_star_task_structure_is_valid() {
        let spec = IntentSpec::north_star().expect("north star");
        assert_eq!(spec.task, "north-star-mounting-plate");
        assert!(spec.assertions.len() >= 5);
    }

    #[test]
    fn correct_plate_passes_and_shifted_hole_fails() {
        let spec = IntentSpec::north_star().expect("north star");
        let positions = [[20.0, 20.0], [100.0, 20.0], [20.0, 60.0], [100.0, 60.0]];
        let document = plate_with_holes(&positions);
        let build = document.to_build().expect("build");
        let evaluation = spec.evaluate_build(&build);
        assert!(build.verification.passed);
        assert!(
            evaluation.report.passed,
            "assertions: {:?}",
            evaluation.report.assertions
        );
        assert_eq!(evaluation.geometry.holes.len(), 4);
        assert!(evaluation.geometry.holes.iter().all(|hole| hole.through));

        let shifted = [[30.0, 20.0], [100.0, 20.0], [20.0, 60.0], [100.0, 60.0]];
        let wrong = plate_with_holes(&shifted);
        let wrong_build = wrong.to_build().expect("wrong build");
        let wrong_eval = spec.evaluate_build(&wrong_build);
        assert!(wrong_build.verification.passed);
        let failed: Vec<&str> = wrong_eval
            .report
            .assertions
            .iter()
            .filter(|item| !item.passed)
            .map(|item| item.kind.as_str())
            .collect();
        assert!(failed.contains(&"hole_positions"), "failed: {failed:?}");
        assert!(!wrong_eval.report.passed);
    }
}
