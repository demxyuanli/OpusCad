//! CAD file exchange (STEP, BREP, STL, OBJ) backed by the dogs kernel.

use std::fs;
use std::path::Path;

use occt_exchange::brep_exchange::{brep_write_obj, brep_write_stl};
use occt_exchange::step::{read_step_file, write_shape_step, write_step_with_name};
use occt_topo::brep_tools_io::{
    read_brep_file, read_shape_from_string, write_brep_file, write_shape_to_string,
};
use occt_core::gp::{GpPnt, GpTrsf};
use occt_topo::shape::TopoShape;
use occt_topo::shape_ops::transformed_copy;
use occt_topo::topo_tools::{edges_of, faces_of, vertices_of};

use crate::unit::Unit;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Step,
    Stl,
    Obj,
    Brep,
}

impl ExportFormat {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "step" | "stp" => Some(Self::Step),
            "stl" => Some(Self::Stl),
            "obj" => Some(Self::Obj),
            "brep" => Some(Self::Brep),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Step => "step",
            Self::Stl => "stl",
            Self::Obj => "obj",
            Self::Brep => "brep",
        }
    }

    pub fn extension(self) -> &'static str {
        self.as_str()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportFormat {
    Step,
    Brep,
}

impl ImportFormat {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "step" | "stp" => Some(Self::Step),
            "brep" => Some(Self::Brep),
            _ => None,
        }
    }

    pub fn from_path(path: &Path) -> Option<Self> {
        let ext = path
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| value.to_ascii_lowercase())?;
        Self::parse(&ext)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Step => "step",
            Self::Brep => "brep",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ExportInfo {
    pub format: String,
    pub path: String,
    pub bytes: u64,
}

#[derive(Clone, Debug)]
pub struct ImportedShape {
    pub shape: TopoShape,
    pub kind: String,
    pub title: String,
    pub source: String,
    pub label: String,
    pub face_count: usize,
    pub edge_count: usize,
    pub vertex_count: usize,
    pub source_bytes: u64,
    pub source_sha256: String,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(bytes);
    let mut text = String::with_capacity(digest.len() * 2);
    for byte in digest {
        text.push_str(&format!("{byte:02x}"));
    }
    text
}

pub fn sha256_file_hex(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path)
        .map_err(|err| format!("format_error: failed to read '{}': {err}", path.display()))?;
    Ok(sha256_hex(&bytes))
}

/// Serialize a B-Rep shape into portable BREP text for self-contained project caches.
pub fn serialize_shape_brep(shape: &TopoShape) -> String {
    write_shape_to_string(shape)
}

/// Restore a B-Rep shape from embedded BREP cache text.
pub fn deserialize_shape_brep(text: &str) -> Result<TopoShape, String> {
    read_shape_from_string(text).map_err(|err| format!("import_cache_corrupt: {err}"))
}

/// Serialize a B-Rep shape to the requested format on disk.
pub fn export_shape(
    shape: &TopoShape,
    format: ExportFormat,
    path: &Path,
    deflection: f64,
    label: &str,
) -> Result<ExportInfo, String> {
    export_shape_in_unit(shape, format, path, deflection, label, Unit::Millimeter)
}

fn scale_shape_copy(shape: &TopoShape, factor: f64) -> Result<TopoShape, String> {
    if (factor - 1.0).abs() < f64::EPSILON {
        return Ok(shape.clone());
    }
    let mut transform = GpTrsf::identity();
    transform
        .set_scale(&GpPnt::new(0.0, 0.0, 0.0), factor)
        .map_err(|err| format!("failed to build unit scale transform: {err}"))?;
    transformed_copy(shape, &transform)
}

/// Export a shape, converting the document unit into the STEP millimetre
/// representation expected by the kernel writer.
pub fn export_shape_in_unit(
    shape: &TopoShape,
    format: ExportFormat,
    path: &Path,
    deflection: f64,
    label: &str,
    unit: Unit,
) -> Result<ExportInfo, String> {
    if !(deflection.is_finite() && deflection > 0.0 && deflection <= 1.0) {
        return Err(format!(
            "parameter deflection must be in (0, 1], got {deflection}"
        ));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create export directory: {err}"))?;
    }
    let file_name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("export");
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or(format.as_str());
    let pid = std::process::id();
    let temp = path.with_file_name(format!(".{file_name}.{pid}.tmp.{extension}"));
    let temp_text = temp
        .to_str()
        .ok_or_else(|| "export temp path is not valid UTF-8".to_string())?;
    let write_result = (|| -> Result<(), String> {
        match format {
            ExportFormat::Step => {
                let step_shape = scale_shape_copy(shape, unit.to_mm_factor())?;
                let text = write_step_with_name(&step_shape, label)
                    .unwrap_or_else(|_| write_shape_step(&step_shape));
                if text.trim().is_empty() {
                    return Err("STEP export produced an empty file".to_string());
                }
                fs::write(&temp, text)
                    .map_err(|err| format!("failed to write STEP file: {err}"))?;
            }
            ExportFormat::Brep => {
                write_brep_file(shape, &temp)
                    .map_err(|err| format!("failed to write BREP file: {err}"))?;
            }
            ExportFormat::Stl => {
                brep_write_stl(temp_text, shape, deflection)
                    .map_err(|err| format!("failed to write STL file: {err}"))?;
            }
            ExportFormat::Obj => {
                brep_write_obj(temp_text, shape, deflection)
                    .map_err(|err| format!("failed to write OBJ file: {err}"))?;
            }
        }
        Ok(())
    })();
    if let Err(err) = write_result {
        let _ = fs::remove_file(&temp);
        return Err(err);
    }
    if let Err(err) = atomic_replace(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(err);
    }
    let bytes = fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
    Ok(ExportInfo {
        format: format.as_str().to_string(),
        path: path.to_string_lossy().into_owned(),
        bytes,
    })
}

fn atomic_replace(temp: &Path, target: &Path) -> Result<(), String> {
    if !target.exists() {
        return fs::rename(temp, target)
            .map_err(|err| format!("failed to publish export atomically: {err}"));
    }
    let backup = target.with_file_name(format!(
        ".{}.{}.bak",
        target
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("export"),
        std::process::id()
    ));
    fs::rename(target, &backup)
        .map_err(|err| format!("failed to stage existing export for overwrite: {err}"))?;
    match fs::rename(temp, target) {
        Ok(()) => {
            let _ = fs::remove_file(&backup);
            Ok(())
        }
        Err(err) => {
            let _ = fs::rename(&backup, target);
            Err(format!("failed to publish export atomically: {err}"))
        }
    }
}

/// Read a B-Rep shape from a STEP or BREP file.
pub fn import_shape(path: &Path, format: Option<ImportFormat>) -> Result<ImportedShape, String> {
    let budget = crate::budget::ResourceBudget::current();
    let started = std::time::Instant::now();
    budget.check_file_size(path)?;
    let format = format
        .or_else(|| ImportFormat::from_path(path))
        .ok_or_else(|| {
            "format_error: cannot infer import format from the file extension; use .step, .stp, or .brep"
                .to_string()
        })?;
    let source_bytes = fs::metadata(path)
        .map(|meta| meta.len())
        .map_err(|err| format!("format_error: failed to read file metadata: {err}"))?;
    let source_sha256 = sha256_file_hex(path)?;
    let path_text = path
        .to_str()
        .ok_or_else(|| "format_error: import path is not valid UTF-8".to_string())?;
    let file_name = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("imported")
        .to_string();
    // The kernel can panic on malformed or unsupported geometry; convert that
    // into a tool error so callers never lose the in-flight operation.
    let imported = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        read_imported_shape(path, path_text, &file_name, format)
    }));
    let mut imported = match imported {
        Ok(result) => result?,
        Err(payload) => {
            return Err(format!(
                "geometry_error: import of '{file_name}' failed: geometry kernel panicked: {}",
                panic_message(payload.as_ref())
            ));
        }
    };
    budget.check_topology(
        imported.face_count,
        imported.edge_count,
        imported.vertex_count,
    )?;
    budget.check_elapsed(started, "import")?;
    imported.source_bytes = source_bytes;
    imported.source_sha256 = source_sha256;
    Ok(imported)
}

/// Import a STEP/BREP shape (kernel reader returns millimetres) and convert
/// its geometry into the target document unit.
pub fn import_shape_in_unit(
    path: &Path,
    format: Option<ImportFormat>,
    unit: Unit,
) -> Result<ImportedShape, String> {
    let mut imported = import_shape(path, format)?;
    let factor = unit.scale_from(Unit::Millimeter);
    if (factor - 1.0).abs() >= f64::EPSILON {
        imported.shape = scale_shape_copy(&imported.shape, factor)?;
    }
    Ok(imported)
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_string()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "unknown panic".to_string()
    }
}

fn read_imported_shape(
    path: &Path,
    path_text: &str,
    file_name: &str,
    format: ImportFormat,
) -> Result<ImportedShape, String> {
    let (shape, kind, title, source, label) = match format {
        ImportFormat::Step => {
            let model = read_step_file(path_text)?;
            if model.shapes.is_empty() {
                return Err("STEP file contains no transferable shapes".to_string());
            }
            let count = model.shapes.len();
            let shape = if count == 1 {
                model.shapes[0].shape.clone()
            } else {
                model.as_compound()
            };
            let names: Vec<&str> = model
                .shapes
                .iter()
                .map(|item| item.name.as_str())
                .filter(|name| !name.trim().is_empty())
                .take(3)
                .collect();
            let label = if count == 1 {
                let name = names.first().copied().unwrap_or(file_name);
                format!("STEP {file_name} ({name})")
            } else {
                format!("STEP {file_name} ({count} shapes)")
            };
            (
                shape,
                "step_import".to_string(),
                "STEP Model".to_string(),
                "occt-exchange: STEPControl_Reader".to_string(),
                label,
            )
        }
        ImportFormat::Brep => {
            let shape = read_brep_file(path)
                .map_err(|err| format!("failed to read BREP file: {err}"))?;
            (
                shape,
                "brep_import".to_string(),
                "BREP Model".to_string(),
                "dogs: BRepTools::Read".to_string(),
                format!("BREP {file_name}"),
            )
        }
    };
    let face_count = faces_of(&shape).len();
    let edge_count = edges_of(&shape).len();
    let vertex_count = vertices_of(&shape).len();
    if face_count == 0 && edge_count == 0 && vertex_count == 0 {
        return Err("imported file contains no topology".to_string());
    }
    Ok(ImportedShape {
        shape,
        kind,
        title,
        source,
        label,
        face_count,
        edge_count,
        vertex_count,
        source_bytes: 0,
        source_sha256: String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `data/occ/T0M.stp` makes the kernel panic while reading; the import must
    /// surface that as an error instead of unwinding into the caller.
    #[test]
    fn kernel_panic_does_not_escape_import() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/occ/T0M.stp");
        if !path.is_file() {
            eprintln!("fixture {} is missing; skipping", path.display());
            return;
        }
        let result = std::panic::catch_unwind(|| import_shape(&path, Some(ImportFormat::Step)));
        assert!(result.is_ok(), "import_shape must not panic");
    }
}
