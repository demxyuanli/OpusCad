//! 2D sketch constraints and deterministic minimum-norm constraint solving.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const MAX_SKETCH_CONSTRAINTS: usize = 32;
const MAX_SOLVE_ITERATIONS: usize = 100;
const RESIDUAL_TOLERANCE: f64 = 1e-7;
const DERIVATIVE_STEP: f64 = 1e-6;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SketchConstraint {
    Parallel {
        edge_a: usize,
        edge_b: usize,
    },
    Perpendicular {
        edge_a: usize,
        edge_b: usize,
    },
    Tangent {
        edge_a: usize,
        edge_b: usize,
    },
    Length {
        edge: usize,
        value: f64,
    },
    Distance {
        vertex_a: usize,
        vertex_b: usize,
        value: f64,
    },
    Angle {
        edge_a: usize,
        edge_b: usize,
        angle_deg: f64,
    },
}

impl SketchConstraint {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Parallel { .. } => "parallel",
            Self::Perpendicular { .. } => "perpendicular",
            Self::Tangent { .. } => "tangent",
            Self::Length { .. } => "length",
            Self::Distance { .. } => "distance",
            Self::Angle { .. } => "angle",
        }
    }

    pub fn value(&self) -> Option<f64> {
        match self {
            Self::Length { value, .. } | Self::Distance { value, .. } => Some(*value),
            Self::Angle { angle_deg, .. } => Some(*angle_deg),
            _ => None,
        }
    }

    pub fn with_value(&self, value: f64) -> Option<Self> {
        match self.clone() {
            Self::Length { edge, .. } => Some(Self::Length { edge, value }),
            Self::Distance {
                vertex_a, vertex_b, ..
            } => Some(Self::Distance {
                vertex_a,
                vertex_b,
                value,
            }),
            Self::Angle {
                edge_a, edge_b, ..
            } => Some(Self::Angle {
                edge_a,
                edge_b,
                angle_deg: value,
            }),
            other => Some(other),
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::Parallel { edge_a, edge_b } => {
                format!("parallel({edge_a}, {edge_b})")
            }
            Self::Perpendicular { edge_a, edge_b } => {
                format!("perpendicular({edge_a}, {edge_b})")
            }
            Self::Tangent { edge_a, edge_b } => {
                format!("tangent({edge_a}, {edge_b})")
            }
            Self::Length { edge, value } => format!("length({edge})={value:.2}"),
            Self::Distance {
                vertex_a,
                vertex_b,
                value,
            } => format!("distance({vertex_a}, {vertex_b})={value:.2}"),
            Self::Angle {
                edge_a,
                edge_b,
                angle_deg,
            } => format!("angle({edge_a}, {edge_b})={angle_deg:.2}"),
        }
    }

    fn validate(&self, point_count: usize) -> Result<(), String> {
        let edge = |index: usize, name: &str| {
            if index >= point_count {
                Err(format!(
                    "constraint {name} edge index {index} is out of range; profile has {point_count} edge(s)"
                ))
            } else {
                Ok(())
            }
        };
        let vertex = |index: usize, name: &str| {
            if index >= point_count {
                Err(format!(
                    "constraint {name} vertex index {index} is out of range; profile has {point_count} vertex/vertex index(es)"
                ))
            } else {
                Ok(())
            }
        };
        match self {
            Self::Parallel { edge_a, edge_b }
            | Self::Perpendicular { edge_a, edge_b } => {
                edge(*edge_a, "edge_a")?;
                edge(*edge_b, "edge_b")?;
                if edge_a == edge_b {
                    return Err(format!(
                        "{} constraint requires two distinct edges, got edge {edge_a} twice",
                        self.kind()
                    ));
                }
            }
            Self::Tangent { edge_a, edge_b } => {
                edge(*edge_a, "edge_a")?;
                edge(*edge_b, "edge_b")?;
                let next = (edge_a + 1) % point_count;
                let previous = (edge_a + point_count - 1) % point_count;
                if *edge_b != next && *edge_b != previous {
                    return Err(format!(
                        "tangent constraint edges must share a vertex; edge {edge_a} is adjacent to {previous} and {next}, got edge {edge_b}"
                    ));
                }
            }
            Self::Length { edge: target, value } => {
                edge(*target, "edge")?;
                if !value.is_finite() || *value <= 0.0 {
                    return Err(format!(
                        "length constraint value must be a positive finite number, got {value}"
                    ));
                }
            }
            Self::Distance {
                vertex_a,
                vertex_b,
                value,
            } => {
                vertex(*vertex_a, "vertex_a")?;
                vertex(*vertex_b, "vertex_b")?;
                if vertex_a == vertex_b {
                    return Err(format!(
                        "distance constraint requires two distinct vertices, got vertex {vertex_a} twice"
                    ));
                }
                if !value.is_finite() || *value <= 0.0 {
                    return Err(format!(
                        "distance constraint value must be a positive finite number, got {value}"
                    ));
                }
            }
            Self::Angle {
                edge_a,
                edge_b,
                angle_deg,
            } => {
                edge(*edge_a, "edge_a")?;
                edge(*edge_b, "edge_b")?;
                if edge_a == edge_b {
                    return Err(format!(
                        "angle constraint requires two distinct edges, got edge {edge_a} twice"
                    ));
                }
                if !angle_deg.is_finite() || angle_deg.abs() > 360.0 {
                    return Err(format!(
                        "angle constraint angle_deg must be finite and within [-360, 360], got {angle_deg}"
                    ));
                }
            }
        }
        Ok(())
    }
}

pub fn validate_constraints(
    point_count: usize,
    constraints: &[SketchConstraint],
) -> Result<(), String> {
    if constraints.len() > MAX_SKETCH_CONSTRAINTS {
        return Err(format!(
            "sketch constraint limit exceeded: at most {MAX_SKETCH_CONSTRAINTS} constraints are supported, got {}",
            constraints.len()
        ));
    }
    for (index, constraint) in constraints.iter().enumerate() {
        constraint
            .validate(point_count)
            .map_err(|err| format!("constraint {} ({}): {err}", index + 1, constraint.kind()))?;
    }
    Ok(())
}

pub fn is_constraint_binding(parameter: &str) -> bool {
    parse_constraint_binding(parameter).is_some()
}

/// Parse `constraint_<1-based index>_value` into a 0-based constraint index.
pub fn parse_constraint_binding(parameter: &str) -> Option<usize> {
    let trimmed = parameter.trim();
    let body = trimmed.strip_prefix("constraint_")?.strip_suffix("_value")?;
    let index: usize = body.parse().ok()?;
    if index == 0 {
        return None;
    }
    Some(index - 1)
}

pub fn constraint_binding_name(index: usize) -> String {
    format!("constraint_{}_value", index + 1)
}

pub fn binding_constraints(
    feature_constraints: &[SketchConstraint],
    parameter: &str,
    value: f64,
) -> Result<Vec<SketchConstraint>, String> {
    let index = parse_constraint_binding(parameter).ok_or_else(|| {
        format!(
            "unsupported binding parameter '{parameter}'; constraint bindings use constraint_<index>_value"
        )
    })?;
    if index >= feature_constraints.len() {
        return Err(format!(
            "constraint index {} is out of range; feature has {} constraint(s)",
            index + 1,
            feature_constraints.len()
        ));
    }
    let constraint = &feature_constraints[index];
    let Some(next) = constraint.value().map(|_| value) else {
        return Err(format!(
            "constraint {} ({}) is not dimensional and cannot be bound to a parameter; bindable constraints are length, distance, and angle",
            index + 1,
            constraint.kind()
        ));
    };
    let mut updated = feature_constraints.to_vec();
    let mut replacement = None;
    if let Some(original) = updated.get(index) {
        replacement = original.with_value(next);
    }
    let Some(replacement) = replacement else {
        return Err(format!("constraint {} could not be updated", index + 1));
    };
    updated[index] = replacement;
    Ok(updated)
}

pub fn constraint_info(constraints: &[SketchConstraint]) -> BTreeMap<String, f64> {
    let mut map = BTreeMap::new();
    for (index, constraint) in constraints.iter().enumerate() {
        if let Some(value) = constraint.value() {
            map.insert(constraint_binding_name(index), value);
        }
    }
    map
}

fn edge_vector(points: &[[f64; 2]], edge: usize) -> [f64; 2] {
    let a = points[edge];
    let b = points[(edge + 1) % points.len()];
    [b[0] - a[0], b[1] - a[1]]
}

fn wrap_angle(angle: f64) -> f64 {
    let mut wrapped = angle;
    while wrapped > std::f64::consts::PI {
        wrapped -= 2.0 * std::f64::consts::PI;
    }
    while wrapped < -std::f64::consts::PI {
        wrapped += 2.0 * std::f64::consts::PI;
    }
    wrapped
}

fn residual(points: &[[f64; 2]], constraints: &[SketchConstraint]) -> Vec<f64> {
    constraints
        .iter()
        .map(|constraint| match constraint {
            SketchConstraint::Parallel { edge_a, edge_b } => {
                let a = edge_vector(points, *edge_a);
                let b = edge_vector(points, *edge_b);
                let scale = (a[0] * a[0] + a[1] * a[1]).sqrt()
                    * (b[0] * b[0] + b[1] * b[1]).sqrt();
                (a[0] * b[1] - a[1] * b[0]) / scale.max(1e-12)
            }
            SketchConstraint::Perpendicular { edge_a, edge_b } => {
                let a = edge_vector(points, *edge_a);
                let b = edge_vector(points, *edge_b);
                let scale = (a[0] * a[0] + a[1] * a[1]).sqrt()
                    * (b[0] * b[0] + b[1] * b[1]).sqrt();
                (a[0] * b[0] + a[1] * b[1]) / scale.max(1e-12)
            }
            SketchConstraint::Tangent { edge_a, edge_b } => {
                let a = edge_vector(points, *edge_a);
                let b = edge_vector(points, *edge_b);
                wrap_angle((a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1]))
            }
            SketchConstraint::Length { edge, value } => {
                let a = edge_vector(points, *edge);
                (a[0] * a[0] + a[1] * a[1]).sqrt() - value
            }
            SketchConstraint::Distance {
                vertex_a,
                vertex_b,
                value,
            } => {
                let a = points[*vertex_a];
                let b = points[*vertex_b];
                let dx = b[0] - a[0];
                let dy = b[1] - a[1];
                (dx * dx + dy * dy).sqrt() - value
            }
            SketchConstraint::Angle {
                edge_a,
                edge_b,
                angle_deg,
            } => {
                let a = edge_vector(points, *edge_a);
                let b = edge_vector(points, *edge_b);
                let actual = (a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1]);
                wrap_angle(actual - angle_deg.to_radians())
            }
        })
        .collect()
}

fn max_violation(residuals: &[f64]) -> f64 {
    residuals
        .iter()
        .map(|value| value.abs())
        .fold(0.0, f64::max)
}

fn solve_linear(mut matrix: Vec<Vec<f64>>, mut rhs: Vec<f64>) -> Option<Vec<f64>> {
    let size = rhs.len();
    for column in 0..size {
        let mut pivot = column;
        let mut magnitude = matrix[column][column].abs();
        for row in (column + 1)..size {
            let candidate = matrix[row][column].abs();
            if candidate > magnitude {
                magnitude = candidate;
                pivot = row;
            }
        }
        if magnitude < 1e-18 || !magnitude.is_finite() {
            return None;
        }
        if pivot != column {
            matrix.swap(pivot, column);
            rhs.swap(pivot, column);
        }
        let diagonal = matrix[column][column];
        for row in (column + 1)..size {
            let factor = matrix[row][column] / diagonal;
            if factor == 0.0 {
                continue;
            }
            matrix[row][column] = 0.0;
            for col in (column + 1)..size {
                matrix[row][col] -= factor * matrix[column][col];
            }
            rhs[row] -= factor * rhs[column];
        }
    }
    let mut solution = vec![0.0; size];
    for row in (0..size).rev() {
        let mut sum = rhs[row];
        for col in (row + 1)..size {
            sum -= matrix[row][col] * solution[col];
        }
        solution[row] = sum / matrix[row][row];
        if !solution[row].is_finite() {
            return None;
        }
    }
    Some(solution)
}

fn jacobian(points: &[[f64; 2]], constraints: &[SketchConstraint]) -> Vec<Vec<f64>> {
    let base = residual(points, constraints);
    let variable_count = points.len() * 2;
    let mut jacobian = vec![vec![0.0; variable_count]; base.len()];
    let mut perturbed = points.to_vec();
    for variable in 0..variable_count {
        let point_index = variable / 2;
        let axis = variable % 2;
        let original = perturbed[point_index][axis];
        let step = DERIVATIVE_STEP * original.abs().max(1.0);
        perturbed[point_index][axis] = original + step;
        let values = residual(&perturbed, constraints);
        for (row, value) in values.iter().enumerate() {
            jacobian[row][variable] = (value - base[row]) / step;
        }
        perturbed[point_index][axis] = original;
    }
    jacobian
}

/// Solve constraints by iterating minimum-norm Gauss-Newton steps.
pub fn solve_sketch_profile(
    profile: &[[f64; 2]],
    constraints: &[SketchConstraint],
) -> Result<Vec<[f64; 2]>, String> {
    validate_constraints(profile.len(), constraints)?;
    if constraints.is_empty() {
        return Ok(profile.to_vec());
    }
    let mut points = profile.to_vec();
    let mut current = residual(&points, constraints);
    for _ in 0..MAX_SOLVE_ITERATIONS {
        if max_violation(&current) <= 1e-10 {
            break;
        }
        let rows = current.len();
        let columns = points.len() * 2;
        let jac = jacobian(&points, constraints);
        let mut normal = vec![vec![0.0; rows]; rows];
        for row_a in 0..rows {
            for row_b in 0..rows {
                let mut sum = 0.0;
                for column in 0..columns {
                    sum += jac[row_a][column] * jac[row_b][column];
                }
                normal[row_a][row_b] = sum;
            }
            normal[row_a][row_a] += 1e-9;
        }
        let negated: Vec<f64> = current.iter().map(|value| -*value).collect();
        let multipliers = solve_linear(normal, negated).ok_or_else(|| {
            "sketch constraints could not be solved: singular constraint system".to_string()
        })?;
        let mut delta = vec![0.0; columns];
        for column in 0..columns {
            let mut sum = 0.0;
            for row in 0..rows {
                sum += jac[row][column] * multipliers[row];
            }
            delta[column] = sum;
        }
        let max_step = delta
            .iter()
            .map(|value| value.abs())
            .fold(0.0, f64::max);
        let scale = if max_step > 4.0 { 4.0 / max_step } else { 1.0 };
        for (index, point) in points.iter_mut().enumerate() {
            point[0] += delta[index * 2] * scale;
            point[1] += delta[index * 2 + 1] * scale;
            if !point[0].is_finite() || !point[1].is_finite() {
                return Err("sketch constraints produced a non-finite profile point".to_string());
            }
        }
        current = residual(&points, constraints);
    }
    let max_error = max_violation(&current);
    if max_error > RESIDUAL_TOLERANCE {
        return Err(format!(
            "sketch constraints could not be satisfied (max residual {max_error:.6}); check for conflicting or over-constrained dimensions"
        ));
    }
    Ok(points)
}

const DEFAULT_CURVE_SEGMENTS: u32 = 24;
const MAX_CURVE_SEGMENTS: u32 = 256;
const CURVE_JOIN_TOLERANCE: f64 = 1e-4;

/// Local orthonormal sketch coordinate system. `origin` is the plane origin in
/// kernel coordinates; `u_axis` and `v_axis` map 2D sketch `[u, v]` to 3D.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocalFrame {
    pub origin: [f64; 3],
    pub u_axis: [f64; 3],
    pub v_axis: [f64; 3],
}

impl LocalFrame {
    pub fn new(origin: [f64; 3], u_axis: [f64; 3], v_axis: [f64; 3]) -> Result<Self, String> {
        for value in origin.iter().chain(u_axis.iter()).chain(v_axis.iter()) {
            if !value.is_finite() {
                return Err("local frame values must be finite numbers".to_string());
            }
        }
        let u = normalize3(u_axis).ok_or_else(|| "local frame u_axis must be non-zero".to_string())?;
        let v_raw = normalize3(v_axis).ok_or_else(|| "local frame v_axis must be non-zero".to_string())?;
        let dot = u[0] * v_raw[0] + u[1] * v_raw[1] + u[2] * v_raw[2];
        if dot.abs() > 1e-3 {
            return Err(format!(
                "local frame u_axis and v_axis must be perpendicular, got dot {dot:.6}"
            ));
        }
        let v = normalize3([
            v_raw[0] - u[0] * dot,
            v_raw[1] - u[1] * dot,
            v_raw[2] - u[2] * dot,
        ])
        .ok_or_else(|| "local frame v_axis is degenerate".to_string())?;
        Ok(Self {
            origin,
            u_axis: u,
            v_axis: v,
        })
    }

    pub fn from_origin_axes(origin: [f64; 3], u_axis: [f64; 3], v_axis: [f64; 3]) -> Result<Self, String> {
        Self::new(origin, u_axis, v_axis)
    }

    pub fn validated(&self) -> Result<Self, String> {
        Self::new(self.origin, self.u_axis, self.v_axis)
    }

    pub fn normal(&self) -> [f64; 3] {
        [
            self.u_axis[1] * self.v_axis[2] - self.u_axis[2] * self.v_axis[1],
            self.u_axis[2] * self.v_axis[0] - self.u_axis[0] * self.v_axis[2],
            self.u_axis[0] * self.v_axis[1] - self.u_axis[1] * self.v_axis[0],
        ]
    }

    pub fn point3(&self, u: f64, v: f64) -> [f64; 3] {
        [
            self.origin[0] + u * self.u_axis[0] + v * self.v_axis[0],
            self.origin[1] + u * self.u_axis[1] + v * self.v_axis[1],
            self.origin[2] + u * self.u_axis[2] + v * self.v_axis[2],
        ]
    }
}

fn normalize3(vector: [f64; 3]) -> Option<[f64; 3]> {
    let length = (vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]).sqrt();
    if !length.is_finite() || length <= 1e-12 {
        return None;
    }
    Some([vector[0] / length, vector[1] / length, vector[2] / length])
}

/// One parametric 2D sketch entity; resolved deterministically into polyline
/// points before building B-Rep geometry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SketchEntity {
    Line {
        start: [f64; 2],
        end: [f64; 2],
    },
    Arc {
        center: [f64; 2],
        radius: f64,
        start_deg: f64,
        end_deg: f64,
        #[serde(default = "default_curve_segments")]
        segments: u32,
    },
    Circle {
        center: [f64; 2],
        radius: f64,
        #[serde(default = "default_curve_segments")]
        segments: u32,
    },
    Spline {
        points: Vec<[f64; 2]>,
        #[serde(default = "default_curve_segments")]
        segments: u32,
        #[serde(default)]
        closed: bool,
    },
}

fn default_curve_segments() -> u32 {
    DEFAULT_CURVE_SEGMENTS
}

fn finite_point2(point: [f64; 2], context: &str) -> Result<(), String> {
    if point[0].is_finite() && point[1].is_finite() {
        Ok(())
    } else {
        Err(format!("{context} contains a non-finite coordinate"))
    }
}

fn validate_curve_segments(segments: u32, context: &str) -> Result<usize, String> {
    if !(4..=MAX_CURVE_SEGMENTS).contains(&segments) {
        return Err(format!(
            "{context} segments must be in [4, {MAX_CURVE_SEGMENTS}], got {segments}"
        ));
    }
    Ok(segments as usize)
}

fn validate_radius_center(center: [f64; 2], radius: f64, context: &str) -> Result<(), String> {
    finite_point2(center, context)?;
    if !radius.is_finite() || radius <= 0.0 {
        return Err(format!("{context} radius must be a positive finite number, got {radius}"));
    }
    Ok(())
}

fn catmull_rom_point(p0: [f64; 2], p1: [f64; 2], p2: [f64; 2], p3: [f64; 2], t: f64) -> [f64; 2] {
    let t2 = t * t;
    let t3 = t2 * t;
    let values = [
        2.0 * p1[0],
        -p0[0] + p2[0],
        2.0 * p0[0] - 5.0 * p1[0] + 4.0 * p2[0] - p3[0],
        -p0[0] + 3.0 * p1[0] - 3.0 * p2[0] + p3[0],
    ];
    let values_y = [
        2.0 * p1[1],
        -p0[1] + p2[1],
        2.0 * p0[1] - 5.0 * p1[1] + 4.0 * p2[1] - p3[1],
        -p0[1] + 3.0 * p1[1] - 3.0 * p2[1] + p3[1],
    ];
    [
        0.5 * (values[0] + values[1] * t + values[2] * t2 + values[3] * t3),
        0.5 * (values_y[0] + values_y[1] * t + values_y[2] * t2 + values_y[3] * t3),
    ]
}

impl SketchEntity {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Line { .. } => "line",
            Self::Arc { .. } => "arc",
            Self::Circle { .. } => "circle",
            Self::Spline { .. } => "spline",
        }
    }

    /// Sample the entity into ordered polyline points. Closed entities return
    /// one loop without a duplicated closing point; open entities include both
    /// endpoints.
    pub fn sample(&self) -> Result<Vec<[f64; 2]>, String> {
        match self {
            Self::Line { start, end } => {
                finite_point2(*start, "line start")?;
                finite_point2(*end, "line end")?;
                if distance2(*start, *end) <= 1e-12 {
                    return Err("line entity has coincident start and end".to_string());
                }
                Ok(vec![*start, *end])
            }
            Self::Arc {
                center,
                radius,
                start_deg,
                end_deg,
                segments,
            } => {
                validate_radius_center(*center, *radius, "arc")?;
                if !start_deg.is_finite() || !end_deg.is_finite() {
                    return Err("arc angles must be finite numbers".to_string());
                }
                let segments = validate_curve_segments(*segments, "arc")?;
                let mut sweep = end_deg - start_deg;
                if sweep.abs() <= 1e-9 {
                    return Err("arc start_deg and end_deg must differ".to_string());
                }
                if sweep.abs() > 360.0 + 1e-6 {
                    return Err(format!(
                        "arc sweep must be within 360 degrees, got {:.3}",
                        sweep
                    ));
                }
                if sweep < 0.0 {
                    sweep += 360.0;
                }
                let mut points = Vec::with_capacity(segments + 1);
                for index in 0..=segments {
                    let angle = (start_deg + sweep * index as f64 / segments as f64).to_radians();
                    points.push([
                        center[0] + radius * angle.cos(),
                        center[1] + radius * angle.sin(),
                    ]);
                }
                Ok(points)
            }
            Self::Circle {
                center,
                radius,
                segments,
            } => {
                validate_radius_center(*center, *radius, "circle")?;
                let segments = validate_curve_segments(*segments, "circle")?;
                let mut points = Vec::with_capacity(segments);
                for index in 0..segments {
                    let angle = 2.0 * std::f64::consts::PI * index as f64 / segments as f64;
                    points.push([
                        center[0] + radius * angle.cos(),
                        center[1] + radius * angle.sin(),
                    ]);
                }
                Ok(points)
            }
            Self::Spline {
                points,
                segments,
                closed,
            } => {
                if points.len() < 2 {
                    return Err("spline entity needs at least 2 control points".to_string());
                }
                if points.len() > 64 {
                    return Err(format!(
                        "spline entity supports at most 64 control points, got {}",
                        points.len()
                    ));
                }
                for (index, point) in points.iter().enumerate() {
                    finite_point2(*point, &format!("spline point {index}"))?;
                }
                let segments = validate_curve_segments(*segments, "spline")?;
                let spans = if *closed {
                    points.len()
                } else {
                    points.len() - 1
                };
                let mut sampled = Vec::with_capacity(spans * segments + 1);
                for span in 0..spans {
                    let p1 = points[span % points.len()];
                    let p2 = points[(span + 1) % points.len()];
                    let p0 = if span == 0 {
                        if *closed {
                            points[points.len() - 1]
                        } else {
                            p1
                        }
                    } else {
                        points[(span + points.len() - 1) % points.len()]
                    };
                    let p3 = if span + 2 >= points.len() {
                        if *closed {
                            points[(span + 2) % points.len()]
                        } else {
                            p2
                        }
                    } else {
                        points[span + 2]
                    };
                    let start = if span == 0 { 0 } else { 1 };
                    for step in start..=segments {
                        let t = step as f64 / segments as f64;
                        sampled.push(catmull_rom_point(p0, p1, p2, p3, t));
                    }
                }
                if *closed && sampled.len() > 1 {
                    let first = sampled[0];
                    let last = sampled[sampled.len() - 1];
                    if distance2(first, last) <= CURVE_JOIN_TOLERANCE {
                        sampled.pop();
                    }
                }
                Ok(sampled)
            }
        }
    }

    pub fn is_closed_loop(&self) -> bool {
        matches!(self, Self::Circle { .. })
            || matches!(self, Self::Spline { closed: true, .. })
    }
}

fn distance2(a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    (dx * dx + dy * dy).sqrt()
}

fn close_loop(points: Vec<[f64; 2]>, context: &str) -> Result<Vec<[f64; 2]>, String> {
    if points.len() < 3 {
        return Err(format!("{context} entity loop needs at least 3 sampled points"));
    }
    let mut loop_points = points;
    if distance2(loop_points[0], loop_points[loop_points.len() - 1]) <= CURVE_JOIN_TOLERANCE {
        loop_points.pop();
    }
    if loop_points.len() < 3 {
        return Err(format!("{context} entity loop has fewer than 3 distinct points"));
    }
    Ok(loop_points)
}

/// Resolve ordered sketch entities into one closed counter-clockwise loop.
pub fn sketch_entities_to_profile(entities: &[SketchEntity]) -> Result<Vec<[f64; 2]>, String> {
    if entities.is_empty() {
        return Err("sketch entities list is empty".to_string());
    }
    if entities.len() == 1 && entities[0].is_closed_loop() {
        return close_loop(entities[0].sample()?, "sketch");
    }
    let mut loop_points: Vec<[f64; 2]> = Vec::new();
    for (index, entity) in entities.iter().enumerate() {
        let sampled = entity
            .sample()
            .map_err(|err| format!("sketch entity {} ({}): {err}", index + 1, entity.kind()))?;
        if entity.is_closed_loop() {
            return Err(format!(
                "sketch entity {} ({}) is a closed loop and must be the only entity in its loop",
                index + 1,
                entity.kind()
            ));
        }
        if loop_points.is_empty() {
            loop_points = sampled;
            continue;
        }
        let previous = loop_points[loop_points.len() - 1];
        let current = sampled[0];
        if distance2(previous, current) > CURVE_JOIN_TOLERANCE {
            return Err(format!(
                "sketch entity {} ({}) does not connect to the previous entity: expected [{:.3}, {:.3}], got [{:.3}, {:.3}]",
                index + 1,
                entity.kind(),
                previous[0],
                previous[1],
                current[0],
                current[1]
            ));
        }
        loop_points.extend(sampled.into_iter().skip(1));
    }
    if distance2(loop_points[0], loop_points[loop_points.len() - 1]) > CURVE_JOIN_TOLERANCE {
        return Err(format!(
            "sketch entity chain is open: end [{:.3}, {:.3}] does not meet start [{:.3}, {:.3}]",
            loop_points[loop_points.len() - 1][0],
            loop_points[loop_points.len() - 1][1],
            loop_points[0][0],
            loop_points[0][1]
        ));
    }
    let mut points = loop_points;
    points.pop();
    if signed_area(&points) < 0.0 {
        points.reverse();
    }
    close_loop(points, "sketch")
}

/// Resolve open path entities (line/arc/open spline) into an ordered polyline.
pub fn sketch_entities_to_path(entities: &[SketchEntity]) -> Result<Vec<[f64; 2]>, String> {
    if entities.is_empty() {
        return Err("path entities list is empty".to_string());
    }
    let mut path: Vec<[f64; 2]> = Vec::new();
    for (index, entity) in entities.iter().enumerate() {
        if entity.is_closed_loop() {
            return Err(format!(
                "path entity {} ({}) must be open; use line, arc, or open spline",
                index + 1,
                entity.kind()
            ));
        }
        let sampled = entity
            .sample()
            .map_err(|err| format!("path entity {} ({}): {err}", index + 1, entity.kind()))?;
        if path.is_empty() {
            path = sampled;
            continue;
        }
        let previous = path[path.len() - 1];
        let current = sampled[0];
        if distance2(previous, current) > CURVE_JOIN_TOLERANCE {
            return Err(format!(
                "path entity {} ({}) does not connect to the previous entity: expected [{:.3}, {:.3}], got [{:.3}, {:.3}]",
                index + 1,
                entity.kind(),
                previous[0],
                previous[1],
                current[0],
                current[1]
            ));
        }
        path.extend(sampled.into_iter().skip(1));
    }
    if path.len() < 2 {
        return Err("path entities produced fewer than 2 points".to_string());
    }
    Ok(path)
}

fn signed_area(points: &[[f64; 2]]) -> f64 {
    let mut sum = 0.0;
    for index in 0..points.len() {
        let current = points[index];
        let next = points[(index + 1) % points.len()];
        sum += current[0] * next[1] - next[0] * current[1];
    }
    0.5 * sum
}
