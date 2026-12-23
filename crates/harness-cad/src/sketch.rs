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
