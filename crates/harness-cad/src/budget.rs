//! Configurable resource budgets for import, tessellation, and verification.

use std::path::Path;
use std::sync::OnceLock;
use std::time::Instant;

#[derive(Clone, Debug)]
pub struct ResourceBudget {
    pub max_file_bytes: u64,
    pub max_faces: usize,
    pub max_edges: usize,
    pub max_vertices: usize,
    pub max_triangles: usize,
    pub max_memory_bytes: usize,
    pub max_elapsed_ms: u64,
}

impl Default for ResourceBudget {
    fn default() -> Self {
        Self {
            max_file_bytes: 512 * 1024 * 1024,
            max_faces: 200_000,
            max_edges: 1_000_000,
            max_vertices: 1_000_000,
            max_triangles: 5_000_000,
            max_memory_bytes: 4 * 1024 * 1024 * 1024,
            max_elapsed_ms: 120_000,
        }
    }
}

impl ResourceBudget {
    pub fn from_env() -> Self {
        let defaults = Self::default();
        Self {
            max_file_bytes: env_u64("OPUSCAD_MAX_FILE_BYTES")
                .unwrap_or(defaults.max_file_bytes),
            max_faces: env_u64("OPUSCAD_MAX_FACES").unwrap_or(defaults.max_faces as u64)
                as usize,
            max_edges: env_u64("OPUSCAD_MAX_EDGES").unwrap_or(defaults.max_edges as u64)
                as usize,
            max_vertices: env_u64("OPUSCAD_MAX_VERTICES")
                .unwrap_or(defaults.max_vertices as u64) as usize,
            max_triangles: env_u64("OPUSCAD_MAX_TRIANGLES")
                .unwrap_or(defaults.max_triangles as u64) as usize,
            max_memory_bytes: env_u64("OPUSCAD_MAX_MEMORY_BYTES")
                .unwrap_or(defaults.max_memory_bytes as u64) as usize,
            max_elapsed_ms: env_u64("OPUSCAD_MAX_ELAPSED_MS")
                .unwrap_or(defaults.max_elapsed_ms),
        }
    }

    pub fn current() -> &'static Self {
        static CURRENT: OnceLock<ResourceBudget> = OnceLock::new();
        CURRENT.get_or_init(Self::from_env)
    }

    pub fn check_file_size(&self, path: &Path) -> Result<(), String> {
        let bytes = std::fs::metadata(path)
            .map_err(|err| format!("format_error: failed to read file metadata: {err}"))?
            .len();
        if bytes > self.max_file_bytes {
            return Err(format!(
                "resource_budget_exceeded: file is {bytes} bytes, budget is {} bytes",
                self.max_file_bytes
            ));
        }
        Ok(())
    }

    pub fn check_elapsed(&self, started: Instant, stage: &str) -> Result<(), String> {
        let elapsed = started.elapsed().as_millis() as u64;
        if elapsed > self.max_elapsed_ms {
            return Err(format!(
                "resource_budget_exceeded: {stage} exceeded {} ms (elapsed {elapsed} ms)",
                self.max_elapsed_ms
            ));
        }
        Ok(())
    }

    pub fn check_topology(
        &self,
        face_count: usize,
        edge_count: usize,
        vertex_count: usize,
    ) -> Result<(), String> {
        if face_count > self.max_faces {
            return Err(format!(
                "resource_budget_exceeded: {face_count} faces exceed budget {}",
                self.max_faces
            ));
        }
        if edge_count > self.max_edges {
            return Err(format!(
                "resource_budget_exceeded: {edge_count} edges exceed budget {}",
                self.max_edges
            ));
        }
        if vertex_count > self.max_vertices {
            return Err(format!(
                "resource_budget_exceeded: {vertex_count} vertices exceed budget {}",
                self.max_vertices
            ));
        }
        Ok(())
    }

    pub fn check_mesh(
        &self,
        triangles: usize,
        memory_bytes: usize,
    ) -> Result<(), String> {
        if triangles > self.max_triangles {
            return Err(format!(
                "resource_budget_exceeded: {triangles} triangles exceed budget {}",
                self.max_triangles
            ));
        }
        if memory_bytes > self.max_memory_bytes {
            return Err(format!(
                "resource_budget_exceeded: mesh memory {memory_bytes} bytes exceeds budget {} bytes",
                self.max_memory_bytes
            ));
        }
        Ok(())
    }
}

fn env_u64(name: &str) -> Option<u64> {
    std::env::var(name)
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
}
