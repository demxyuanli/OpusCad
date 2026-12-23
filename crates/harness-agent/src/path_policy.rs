//! Unified sandbox path policy shared by desktop and headless executors.
//!
//! Every path is normalized and verified to stay inside the canonical sandbox
//! directory after resolving symbolic links and junctions.

use std::fs;
use std::path::{Component, Path, PathBuf};

pub const EXPORTS_DIR: &str = "exports";
pub const IMPORTS_DIR: &str = "imports";
pub const PROJECTS_DIR: &str = "projects";

pub fn ensure_sandbox_dirs(root: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(root).map_err(|err| format!("failed to create sandbox root: {err}"))?;
    for dir in [EXPORTS_DIR, IMPORTS_DIR, PROJECTS_DIR] {
        fs::create_dir_all(root.join(dir))
            .map_err(|err| format!("failed to create sandbox directory '{dir}': {err}"))?;
    }
    root.canonicalize()
        .map_err(|err| format!("failed to resolve sandbox directory: {err}"))
}

fn canonical_subdir(root: &Path, name: &str) -> Result<(PathBuf, PathBuf), String> {
    let root = ensure_sandbox_dirs(root)?;
    let dir = root
        .join(name)
        .canonicalize()
        .map_err(|err| format!("failed to resolve {name} directory: {err}"))?;
    if !dir.starts_with(&root) {
        return Err(format!("sandbox directory '{name}' escapes the sandbox root"));
    }
    Ok((root, dir))
}

fn has_escape_components(candidate: &Path) -> bool {
    candidate.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    })
}

fn is_bare_name(raw: &str, candidate: &Path) -> bool {
    !raw.contains(['/', '\\'])
        && candidate.components().count() == 1
        && matches!(candidate.components().next(), Some(Component::Normal(_)))
}

fn ensure_contained(canonical: &Path, allowed_dir: &Path, label: &str, raw: &str) -> Result<(), String> {
    if canonical.starts_with(allowed_dir) {
        return Ok(());
    }
    Err(format!(
        "{label} must stay inside the {} directory: {raw}",
        allowed_dir
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("sandbox")
    ))
}

fn reject_symlink_target(path: &Path, label: &str, raw: &str) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(format!(
                    "{label} target must not be a symbolic link or junction: {raw}"
                ));
            }
            if !meta.is_file() {
                return Err(format!("{label} target is not a regular file: {raw}"));
            }
            Ok(())
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("failed to inspect {label} target '{raw}': {err}")),
    }
}

/// Resolve an import request to a canonical regular file inside `imports/`.
pub fn resolve_import_file(root: &Path, raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("import path is empty".to_string());
    }
    if trimmed.contains('\0') {
        return Err("import path must not contain NUL bytes".to_string());
    }
    let (root, imports) = canonical_subdir(root, IMPORTS_DIR)?;
    let candidate = Path::new(trimmed);
    let joined = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else if is_bare_name(trimmed, candidate) {
        imports.join(candidate)
    } else {
        if has_escape_components(candidate) {
            return Err(format!(
                "import path must be relative to the sandbox root: {trimmed}"
            ));
        }
        root.join(candidate)
    };
    let canonical = joined
        .canonicalize()
        .map_err(|err| format!("failed to access import file '{trimmed}': {err}"))?;
    if !canonical.starts_with(&root) {
        return Err(format!("import path escapes the sandbox: {trimmed}"));
    }
    if !canonical.is_file() {
        return Err(format!("import path is not a file: {trimmed}"));
    }
    Ok(canonical)
}

/// Resolve a project load request to a canonical regular file inside `projects/`.
pub fn resolve_project_file(root: &Path, raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("project path is empty".to_string());
    }
    if trimmed.contains('\0') {
        return Err("project path must not contain NUL bytes".to_string());
    }
    let (root, projects) = canonical_subdir(root, PROJECTS_DIR)?;
    let candidate = Path::new(trimmed);
    let mut joined = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else if is_bare_name(trimmed, candidate) {
        projects.join(candidate)
    } else {
        if has_escape_components(candidate) {
            return Err(format!(
                "project path must be relative to the sandbox root: {trimmed}"
            ));
        }
        root.join(candidate)
    };
    if !joined.exists() && joined.extension().is_none() {
        let current = joined.with_extension(crate::path_policy::project_extension());
        if current.exists() {
            joined = current;
        } else {
            let legacy = joined.with_extension(legacy_project_extension());
            if legacy.exists() {
                joined = legacy;
            }
        }
    }
    let canonical = joined
        .canonicalize()
        .map_err(|err| format!("failed to access project file '{trimmed}': {err}"))?;
    ensure_contained(&canonical, &projects, "project path", trimmed)?;
    if !canonical.is_file() {
        return Err(format!("project path is not a file: {trimmed}"));
    }
    Ok(canonical)
}

/// Resolve an export request to a canonical target path inside `exports/`.
pub fn resolve_export_target(root: &Path, file_name: &str) -> Result<PathBuf, String> {
    let name = safe_file_name(file_name)?;
    let (_root, exports) = canonical_subdir(root, EXPORTS_DIR)?;
    let target = exports.join(name);
    if target.exists() || fs::symlink_metadata(&target).is_ok() {
        let meta = fs::symlink_metadata(&target)
            .map_err(|err| format!("failed to inspect export target '{name}': {err}"))?;
        if meta.file_type().is_symlink() {
            return Err(format!(
                "export target must not be a symbolic link or junction: {name}"
            ));
        }
        let canonical = target
            .canonicalize()
            .map_err(|err| format!("failed to resolve export target '{name}': {err}"))?;
        ensure_contained(&canonical, &exports, "export path", name)?;
        if !canonical.is_file() {
            return Err(format!("export target is not a regular file: {name}"));
        }
    }
    Ok(target)
}

/// Resolve a project save target inside `projects/`, rejecting traversal and symlink targets.
pub fn resolve_project_save_target(root: &Path, file_name: &str) -> Result<PathBuf, String> {
    let name = safe_file_name(file_name)?;
    let (_root, projects) = canonical_subdir(root, PROJECTS_DIR)?;
    let target = projects.join(name);
    reject_symlink_target(&target, "project save", name)?;
    if target.exists() {
        let canonical = target
            .canonicalize()
            .map_err(|err| format!("failed to resolve project target '{name}': {err}"))?;
        ensure_contained(&canonical, &projects, "project path", name)?;
    }
    Ok(target)
}

/// Resolve a sandbox file target inside an allowed subdirectory.
pub fn resolve_sandbox_target(root: &Path, dir: &str, file_name: &str) -> Result<PathBuf, String> {
    let allowed = match dir {
        EXPORTS_DIR | IMPORTS_DIR | PROJECTS_DIR => dir,
        other => return Err(format!("unknown sandbox directory: {other}")),
    };
    let name = safe_file_name(file_name)?;
    let (_root, directory) = canonical_subdir(root, allowed)?;
    let target = directory.join(name);
    reject_symlink_target(&target, "sandbox", name)?;
    if target.exists() {
        let canonical = target
            .canonicalize()
            .map_err(|err| format!("failed to resolve sandbox target '{name}': {err}"))?;
        ensure_contained(&canonical, &directory, "sandbox path", name)?;
    }
    Ok(target)
}

pub fn safe_file_name(name: &str) -> Result<&str, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." || trimmed.contains('\0') {
        return Err(format!("invalid sandbox file name: {name}"));
    }
    if trimmed.chars().any(|ch| ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '|' | '?' | '*')) {
        return Err(format!("sandbox file name contains invalid characters: {name}"));
    }
    let mut components = Path::new(trimmed).components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(_)), None) => Ok(trimmed),
        _ => Err(format!(
            "sandbox file name must not contain path separators: {name}"
        )),
    }
}

pub fn project_extension() -> &'static str {
    harness_cad::PROJECT_EXTENSION.trim_start_matches('.')
}

pub fn legacy_project_extension() -> &'static str {
    harness_cad::LEGACY_PROJECT_EXTENSION
        .trim_start_matches('.')
}

fn is_reserved_device_name(name: &str) -> bool {
    let base = name
        .split('.')
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit())
}

pub fn project_file_name(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("project name is empty".to_string());
    }
    let invalid = |c: char| {
        c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
    };
    if trimmed.chars().any(invalid) {
        return Err(format!("project name contains invalid characters: {trimmed}"));
    }
    let name = trimmed.trim_end_matches(['.', ' ']).to_string();
    if name.is_empty() || name == "." || name == ".." {
        return Err(format!("project name is invalid: {trimmed}"));
    }
    if is_reserved_device_name(&name) {
        return Err(format!("project name is a reserved device name: {trimmed}"));
    }
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(harness_cad::PROJECT_EXTENSION)
        || lower.ends_with(harness_cad::LEGACY_PROJECT_EXTENSION)
    {
        Ok(name)
    } else {
        Ok(format!("{name}{}", harness_cad::PROJECT_EXTENSION))
    }
}

pub fn export_file_name(raw: &str, extension: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("export filename is empty".to_string());
    }
    let invalid = |c: char| {
        c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
    };
    if trimmed.chars().any(invalid) {
        return Err(format!(
            "export filename contains invalid characters: {trimmed}"
        ));
    }
    let name = trimmed.trim_end_matches(['.', ' ']).to_string();
    if name.is_empty() || name == "." || name == ".." {
        return Err(format!("export filename is invalid: {trimmed}"));
    }
    if is_reserved_device_name(&name) {
        return Err(format!("export filename is a reserved device name: {trimmed}"));
    }
    let suffix = format!(".{extension}");
    if name.to_ascii_lowercase().ends_with(&suffix) {
        Ok(name)
    } else {
        Ok(format!("{name}{suffix}"))
    }
}
