//! Reproducible import matrix profiling for the reference OCC sample set.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use harness_cad::{BuildMeta, CadKind, CadSpec, ResourceBudget};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const IMPORT_MATRIX_FORMAT: &str = "opuscad-import-matrix";
pub const IMPORT_MATRIX_VERSION: u32 = 1;
pub const REQUIRED_IMPORT_SAMPLES: [&str; 4] = ["T0M.stp", "TDB.stp", "a3n00.stp", "ATU01038.step"];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReferenceMachine {
    pub os: String,
    pub arch: String,
    pub cpu_identifier: String,
    pub logical_cpus: usize,
    pub build_version: String,
    pub build_profile: String,
}

impl ReferenceMachine {
    pub fn current() -> Self {
        let cpu_identifier = std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_| "unknown".to_string());
        let logical_cpus = std::thread::available_parallelism()
            .map(|value| value.get())
            .unwrap_or(1);
        Self {
            os: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            arch: std::env::consts::ARCH.to_string(),
            cpu_identifier,
            logical_cpus,
            build_version: env!("CARGO_PKG_VERSION").to_string(),
            build_profile: if cfg!(debug_assertions) {
                "debug".to_string()
            } else {
                "release".to_string()
            },
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImportStageTimings {
    pub parse_ms: u64,
    pub tessellate_verify_ms: u64,
    pub total_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImportSampleResult {
    pub name: String,
    pub path: String,
    pub expected_in_lfs: bool,
    pub exists: bool,
    pub bytes: u64,
    pub sha256: Option<String>,
    pub lfs_pointer: bool,
    pub status: String,
    pub skipped: bool,
    pub skip_reason: Option<String>,
    pub failure_category: Option<String>,
    pub error: Option<String>,
    pub stages: Option<ImportStageTimings>,
    pub faces: usize,
    pub edges: usize,
    pub vertices: usize,
    pub triangles: usize,
    pub mesh_memory_bytes: usize,
    pub volume: f64,
    pub surface_area: f64,
    pub verification: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImportMatrixReport {
    pub format: String,
    pub version: u32,
    pub reference_machine: ReferenceMachine,
    pub samples_dir: String,
    pub budget: BudgetSnapshot,
    pub skipped_any: bool,
    pub failed_any: bool,
    pub passed: usize,
    pub failed: usize,
    pub skipped: usize,
    pub samples: Vec<ImportSampleResult>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BudgetSnapshot {
    pub max_file_bytes: u64,
    pub max_faces: usize,
    pub max_edges: usize,
    pub max_vertices: usize,
    pub max_triangles: usize,
    pub max_memory_bytes: usize,
    pub max_elapsed_ms: u64,
}

impl ImportMatrixReport {
    pub fn write(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|err| format!("failed to create matrix report directory: {err}"))?;
            }
        }
        let mut text = serde_json::to_string_pretty(self)
            .map_err(|err| format!("failed to encode import matrix report: {err}"))?;
        text.push('\n');
        fs::write(path, text)
            .map_err(|err| format!("failed to write import matrix report: {err}"))
    }
}

pub fn classify_failure(message: &str) -> String {
    let lower = message.to_ascii_lowercase();
    if lower.contains("cancel") {
        "cancel".to_string()
    } else if lower.contains("resource_budget_exceeded")
        || lower.contains("budget")
        || lower.contains("out of memory")
        || lower.contains("memory")
    {
        "resource".to_string()
    } else if lower.contains("format_error")
        || lower.contains("unsupported")
        || lower.contains("unknown import format")
        || lower.contains("failed to read step")
        || lower.contains("syntax")
    {
        "format".to_string()
    } else {
        "geometry".to_string()
    }
}

fn is_lfs_pointer(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if meta.len() > 1024 {
        return false;
    }
    let Ok(bytes) = fs::read(path) else {
        return false;
    };
    let text = String::from_utf8_lossy(&bytes);
    text.starts_with("version https://git-lfs.github.com/spec/v1")
        || text.contains("git-lfs.github.com/spec/v1")
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path)
        .map_err(|err| format!("format_error: failed to read sample '{}': {err}", path.display()))?;
    let digest = Sha256::digest(&bytes);
    let mut text = String::with_capacity(digest.len() * 2);
    for byte in digest {
        text.push_str(&format!("{byte:02x}"));
    }
    Ok(text)
}

fn profile_sample(sample_dir: &Path, name: &str, budget: &ResourceBudget) -> ImportSampleResult {
    let path: PathBuf = sample_dir.join(name);
    let path_text = path.to_string_lossy().into_owned();
    let exists = path.is_file();
    let bytes = fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
    let lfs_pointer = exists && is_lfs_pointer(&path);
    let mut result = ImportSampleResult {
        name: name.to_string(),
        path: path_text,
        expected_in_lfs: true,
        exists,
        bytes,
        sha256: None,
        lfs_pointer,
        status: "failed".to_string(),
        skipped: false,
        skip_reason: None,
        failure_category: None,
        error: None,
        stages: None,
        faces: 0,
        edges: 0,
        vertices: 0,
        triangles: 0,
        mesh_memory_bytes: 0,
        volume: 0.0,
        surface_area: 0.0,
        verification: None,
    };
    if !exists {
        result.skipped = true;
        result.skip_reason = Some(format!("sample missing: {name}"));
        result.error = Some("format_error: sample file is missing".to_string());
        result.failure_category = Some("format".to_string());
        return result;
    }
    if lfs_pointer {
        result.skipped = true;
        result.skip_reason = Some(format!(
            "LFS pointer was not resolved; run git lfs pull before profiling {name}"
        ));
        result.error = Some("format_error: Git LFS pointer is unresolved".to_string());
        result.failure_category = Some("format".to_string());
        return result;
    }
    match sha256_file(&path) {
        Ok(hash) => result.sha256 = Some(hash),
        Err(err) => {
            result.error = Some(err.clone());
            result.failure_category = Some(classify_failure(&err));
            return result;
        }
    }
    let started = Instant::now();
    if let Err(err) = budget.check_file_size(&path) {
        result.error = Some(err.clone());
        result.failure_category = Some(classify_failure(&err));
        return result;
    }
    let parse_started = Instant::now();
    let imported = match harness_cad::import_shape(&path, None) {
        Ok(imported) => imported,
        Err(err) => {
            result.error = Some(err.clone());
            result.failure_category = Some(classify_failure(&err));
            return result;
        }
    };
    let parse_ms = parse_started.elapsed().as_millis() as u64;
    result.faces = imported.face_count;
    result.edges = imported.edge_count;
    result.vertices = imported.vertex_count;
    let build_started = Instant::now();
    let mut spec = CadSpec::for_kind(CadKind::Box);
    spec.deflection = 0.1;
    let meta = BuildMeta {
        kind: imported.kind.clone(),
        title: imported.title.clone(),
        source: imported.source.clone(),
        label: imported.label.clone(),
    };
    match harness_cad::build_from_shape(&imported.shape, &spec, meta) {
        Ok(build) => {
            let tessellate_verify_ms = build_started.elapsed().as_millis() as u64;
            result.status = "passed".to_string();
            result.triangles = build.mesh.triangles;
            result.mesh_memory_bytes = build.mesh.positions.len() * 12
                + build.mesh.normals.len() * 12
                + build.mesh.indices.len() * 4;
            result.volume = build.volume;
            result.surface_area = build.surface_area;
            result.verification = Some(build.verification.summary());
            result.stages = Some(ImportStageTimings {
                parse_ms,
                tessellate_verify_ms,
                total_ms: started.elapsed().as_millis() as u64,
            });
            if !build.verification.passed {
                result.status = "failed".to_string();
                result.failure_category = Some("geometry".to_string());
                result.error = Some(format!(
                    "verification failed: {}",
                    build.verification.failures().join("; ")
                ));
            }
        }
        Err(err) => {
            result.error = Some(err.clone());
            result.failure_category = Some(classify_failure(&err));
            result.stages = Some(ImportStageTimings {
                parse_ms,
                tessellate_verify_ms: build_started.elapsed().as_millis() as u64,
                total_ms: started.elapsed().as_millis() as u64,
            });
        }
    }
    result
}

pub fn run_import_matrix(sample_dir: &Path) -> ImportMatrixReport {
    let budget = ResourceBudget::current();
    let samples: Vec<ImportSampleResult> = REQUIRED_IMPORT_SAMPLES
        .iter()
        .map(|name| profile_sample(sample_dir, name, budget))
        .collect();
    let passed = samples.iter().filter(|item| item.status == "passed").count();
    let skipped = samples.iter().filter(|item| item.skipped).count();
    let failed = samples.len() - passed;
    let failed_any = samples
        .iter()
        .any(|item| item.status == "failed" && !item.skipped);
    ImportMatrixReport {
        format: IMPORT_MATRIX_FORMAT.to_string(),
        version: IMPORT_MATRIX_VERSION,
        reference_machine: ReferenceMachine::current(),
        samples_dir: sample_dir.to_string_lossy().into_owned(),
        budget: BudgetSnapshot {
            max_file_bytes: budget.max_file_bytes,
            max_faces: budget.max_faces,
            max_edges: budget.max_edges,
            max_vertices: budget.max_vertices,
            max_triangles: budget.max_triangles,
            max_memory_bytes: budget.max_memory_bytes,
            max_elapsed_ms: budget.max_elapsed_ms,
        },
        skipped_any: skipped > 0,
        failed_any,
        passed,
        failed,
        skipped,
        samples,
    }
}
