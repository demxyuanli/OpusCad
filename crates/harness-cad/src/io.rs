//! CAD file exchange (STEP, BREP, STL, OBJ) backed by the dogs kernel.

use std::fs;
use std::path::Path;

use occt_exchange::brep_exchange::{brep_write_obj, brep_write_stl};
use occt_exchange::step::{read_step_file, write_shape_step, write_step_with_name};
use occt_topo::brep_tools_io::{read_brep_file, write_brep_file};
use occt_topo::shape::TopoShape;
use occt_topo::topo_tools::{edges_of, faces_of, vertices_of};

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
}

/// Serialize a B-Rep shape to the requested format on disk.
pub fn export_shape(
    shape: &TopoShape,
    format: ExportFormat,
    path: &Path,
    deflection: f64,
    label: &str,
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
    let path_text = path
        .to_str()
        .ok_or_else(|| "export path is not valid UTF-8".to_string())?;
    match format {
        ExportFormat::Step => {
            let text = write_step_with_name(shape, label)
                .unwrap_or_else(|_| write_shape_step(shape));
            if text.trim().is_empty() {
                return Err("STEP export produced an empty file".to_string());
            }
            fs::write(path, text).map_err(|err| format!("failed to write STEP file: {err}"))?;
        }
        ExportFormat::Brep => {
            write_brep_file(shape, path)
                .map_err(|err| format!("failed to write BREP file: {err}"))?;
        }
        ExportFormat::Stl => {
            brep_write_stl(path_text, shape, deflection)
                .map_err(|err| format!("failed to write STL file: {err}"))?;
        }
        ExportFormat::Obj => {
            brep_write_obj(path_text, shape, deflection)
                .map_err(|err| format!("failed to write OBJ file: {err}"))?;
        }
    }
    let bytes = fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
    Ok(ExportInfo {
        format: format.as_str().to_string(),
        path: path.to_string_lossy().into_owned(),
        bytes,
    })
}

/// Read a B-Rep shape from a STEP or BREP file.
pub fn import_shape(path: &Path, format: Option<ImportFormat>) -> Result<ImportedShape, String> {
    let format = format
        .or_else(|| ImportFormat::from_path(path))
        .ok_or_else(|| {
            "cannot infer import format from the file extension; use .step, .stp, or .brep"
                .to_string()
        })?;
    let path_text = path
        .to_str()
        .ok_or_else(|| "import path is not valid UTF-8".to_string())?;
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
    match imported {
        Ok(result) => result,
        Err(payload) => Err(format!(
            "import of '{file_name}' failed: geometry kernel panicked: {}",
            panic_message(payload.as_ref())
        )),
    }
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
