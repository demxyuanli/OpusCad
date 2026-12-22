//! Geometry verification reports attached to every B-Rep build.

use occt_topo::brep_check;
use occt_topo::shape::TopoShape;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CheckItem {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct VerificationReport {
    pub passed: bool,
    pub checks: Vec<CheckItem>,
}

impl VerificationReport {
    pub fn from_checks(checks: Vec<CheckItem>) -> Self {
        let passed = !checks.is_empty() && checks.iter().all(|check| check.passed);
        Self { passed, checks }
    }

    pub fn summary(&self) -> String {
        if self.passed {
            let names: Vec<&str> = self
                .checks
                .iter()
                .filter(|check| check.passed)
                .map(|check| check.name.as_str())
                .collect();
            format!("PASS ({})", names.join(", "))
        } else {
            let failed: Vec<String> = self
                .checks
                .iter()
                .filter(|check| !check.passed)
                .map(|check| format!("{}: {}", check.name, check.detail))
                .collect();
            if failed.is_empty() {
                "FAIL (no checks)".to_string()
            } else {
                format!("FAIL ({})", failed.join("; "))
            }
        }
    }

    pub fn failures(&self) -> Vec<String> {
        self.checks
            .iter()
            .filter(|check| !check.passed)
            .map(|check| format!("{}: {}", check.name, check.detail))
            .collect()
    }
}

/// Validate topology, boundary structure, mesh emission, and measurements.
pub fn verify_shape(
    shape: &TopoShape,
    face_count: usize,
    edge_count: usize,
    vertex_count: usize,
    triangles: usize,
    volume: f64,
    surface_area: f64,
) -> VerificationReport {
    let mut checks: Vec<CheckItem> = Vec::new();

    checks.push(CheckItem {
        name: "topology".to_string(),
        passed: face_count > 0 && vertex_count > 0,
        detail: format!("F {face_count} / E {edge_count} / V {vertex_count}"),
    });

    let analyzer = brep_check::Analyzer::new(shape.clone());
    let valid = analyzer.is_valid();
    let detail = if valid {
        "BRepCheck_Analyzer passed".to_string()
    } else {
        let mut statuses: Vec<String> = Vec::new();
        for result in analyzer.results() {
            for status in &result.statuses {
                if *status != brep_check::Status::NoError {
                    let text = format!("{status:?}");
                    if !statuses.contains(&text) {
                        statuses.push(text);
                    }
                }
            }
            for (_, context) in result.context_results() {
                for status in context {
                    if *status != brep_check::Status::NoError {
                        let text = format!("{status:?}");
                        if !statuses.contains(&text) {
                            statuses.push(text);
                        }
                    }
                }
            }
        }
        if statuses.is_empty() {
            "BRepCheck_Analyzer rejected shape".to_string()
        } else {
            format!("BRepCheck_Analyzer rejected shape ({})", statuses.join(", "))
        }
    };
    checks.push(CheckItem {
        name: "boundary".to_string(),
        passed: valid,
        detail,
    });

    checks.push(CheckItem {
        name: "mesh".to_string(),
        passed: triangles > 0,
        detail: format!("{triangles} triangles"),
    });

    checks.push(CheckItem {
        name: "volume".to_string(),
        passed: volume.is_finite() && volume > 0.0,
        detail: format!("{volume:.3}"),
    });

    checks.push(CheckItem {
        name: "surface_area".to_string(),
        passed: surface_area.is_finite() && surface_area > 0.0,
        detail: format!("{surface_area:.3}"),
    });

    VerificationReport::from_checks(checks)
}
