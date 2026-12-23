//! Sandbox workspace management: listing, importing, and deleting CAD files.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Serialize;
use tauri::{AppHandle, Manager};

const LEGACY_APP_IDENTIFIER: &str = "com.explorer.threed";

pub fn sandbox_root(app: &AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join("sandbox"))
        .unwrap_or_else(|_| std::env::temp_dir().join("OpusCAD-sandbox"))
}

/// Copy sandbox data and provider config from the pre-rename application directory once.
pub fn migrate_legacy_app_data(app: &AppHandle) {
    let mut roots: Vec<(PathBuf, bool)> = Vec::new();
    if let Ok(dir) = app.path().app_data_dir() {
        roots.push((dir, true));
    }
    if let Ok(dir) = app.path().app_config_dir() {
        roots.push((dir, false));
    }
    for (new_root, is_data) in roots {
        let Some(parent) = new_root.parent() else {
            continue;
        };
        let legacy_root = parent.join(LEGACY_APP_IDENTIFIER);
        if !legacy_root.is_dir() {
            continue;
        }
        if is_data && new_root.join("sandbox").exists() {
            continue;
        }
        if !is_data && new_root.join("provider.json").exists() {
            continue;
        }
        if let Err(err) = copy_tree(&legacy_root, &new_root) {
            eprintln!("failed to migrate legacy app data: {err}");
        }
    }
}

fn copy_tree(source: &Path, target: &Path) -> std::io::Result<()> {
    fs::create_dir_all(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = target.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&from, &to)?;
        } else if !to.exists() {
            fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize)]
pub struct SandboxFile {
    pub name: String,
    pub relative_path: String,
    pub size: u64,
    pub modified_ms: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct SandboxListing {
    pub root: String,
    pub exports: Vec<SandboxFile>,
    pub imports: Vec<SandboxFile>,
    pub projects: Vec<SandboxFile>,
}

pub fn ensure_dirs(root: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(root).map_err(|err| format!("failed to create sandbox root: {err}"))?;
    for dir in ["exports", "imports", "projects"] {
        fs::create_dir_all(root.join(dir))
            .map_err(|err| format!("failed to create sandbox directory '{dir}': {err}"))?;
    }
    root.canonicalize()
        .map_err(|err| format!("failed to resolve sandbox directory: {err}"))
}

fn dir_path(root: &Path, dir: &str) -> Result<PathBuf, String> {
    match dir {
        "exports" | "imports" | "projects" => Ok(root.join(dir)),
        other => Err(format!("unknown sandbox directory: {other}")),
    }
}

pub fn project_file_name(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("project name is empty".to_string());
    }
    let invalid = |c: char| {
        c.is_control()
            || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
    };
    if trimmed.chars().any(invalid) {
        return Err(format!("project name contains invalid characters: {trimmed}"));
    }
    let name = trimmed.trim_end_matches(['.', ' ']).to_string();
    if name.is_empty() || name == "." || name == ".." {
        return Err(format!("project name is invalid: {trimmed}"));
    }
    let base = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit());
    if reserved {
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

pub fn resolve_project_path(root: &Path, raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("project path is empty".to_string());
    }
    let root = ensure_dirs(root)?;
    let projects = root
        .join("projects")
        .canonicalize()
        .map_err(|err| format!("failed to resolve projects directory: {err}"))?;
    let candidate = Path::new(trimmed);
    let mut joined = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else if candidate.components().count() == 1 && !trimmed.contains(['/', '\\']) {
        projects.join(candidate)
    } else {
        if candidate.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        }) {
            return Err(format!(
                "project path must be relative to the sandbox root: {trimmed}"
            ));
        }
        root.join(candidate)
    };
    if !joined.exists() && joined.extension().is_none() {
        let current = joined.with_extension(harness_cad::PROJECT_EXTENSION.trim_start_matches('.'));
        if current.exists() {
            joined = current;
        } else {
            let legacy =
                joined.with_extension(harness_cad::LEGACY_PROJECT_EXTENSION.trim_start_matches('.'));
            if legacy.exists() {
                joined = legacy;
            }
        }
    }
    let canonical = joined
        .canonicalize()
        .map_err(|err| format!("failed to access project file '{trimmed}': {err}"))?;
    if !canonical.starts_with(&projects) {
        return Err(format!(
            "project path must stay inside the projects directory: {trimmed}"
        ));
    }
    if !canonical.is_file() {
        return Err(format!("project path is not a file: {trimmed}"));
    }
    Ok(canonical)
}

fn safe_file_name(name: &str) -> Result<&str, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." || trimmed.contains('\0') {
        return Err(format!("invalid sandbox file name: {name}"));
    }
    let mut components = Path::new(trimmed).components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(_)), None) => Ok(trimmed),
        _ => Err(format!("sandbox file name must not contain path separators: {name}")),
    }
}

fn describe_file(dir: &str, name: &str, path: &Path) -> Result<SandboxFile, String> {
    let meta = fs::metadata(path)
        .map_err(|err| format!("failed to read metadata for '{name}': {err}"))?;
    let modified_ms = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0);
    Ok(SandboxFile {
        name: name.to_string(),
        relative_path: format!("{dir}/{name}"),
        size: meta.len(),
        modified_ms,
    })
}

fn scan_dir(root: &Path, dir: &str) -> Result<Vec<SandboxFile>, String> {
    let path = root.join(dir);
    let mut files = Vec::new();
    let entries =
        fs::read_dir(&path).map_err(|err| format!("failed to read sandbox '{dir}': {err}"))?;
    for entry in entries {
        let entry = entry.map_err(|err| format!("failed to read sandbox entry: {err}"))?;
        let entry_path = entry.path();
        let meta = match fs::metadata(&entry_path) {
            Ok(meta) => meta,
            Err(_) => continue,
        };
        if !meta.is_file() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(|value| value.to_string()) else {
            continue;
        };
        files.push(describe_file(dir, &name, &entry_path)?);
    }
    files.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
    Ok(files)
}

pub fn list(root: &Path) -> Result<SandboxListing, String> {
    let root = ensure_dirs(root)?;
    let text = root.to_string_lossy().into_owned();
    let display_root = text.strip_prefix(r"\\?\").unwrap_or(&text).to_string();
    Ok(SandboxListing {
        root: display_root,
        exports: scan_dir(&root, "exports")?,
        imports: scan_dir(&root, "imports")?,
        projects: scan_dir(&root, "projects")?,
    })
}

pub fn delete(root: &Path, dir: &str, name: &str) -> Result<SandboxListing, String> {
    let root = ensure_dirs(root)?;
    let dir_abs = dir_path(&root, dir)?
        .canonicalize()
        .map_err(|err| format!("failed to resolve sandbox '{dir}': {err}"))?;
    let name = safe_file_name(name)?;
    let target = dir_abs.join(name);
    let meta = fs::symlink_metadata(&target)
        .map_err(|err| format!("failed to access sandbox file '{name}': {err}"))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(format!("sandbox entry '{name}' is not a regular file"));
    }
    let canonical = target
        .canonicalize()
        .map_err(|err| format!("failed to resolve sandbox file '{name}': {err}"))?;
    if !canonical.starts_with(&dir_abs) {
        return Err(format!("sandbox file escapes its directory: {name}"));
    }
    fs::remove_file(&canonical)
        .map_err(|err| format!("failed to delete sandbox file '{name}': {err}"))?;
    list(&root)
}

pub(crate) fn unique_target(dir: &Path, file_name: &str) -> PathBuf {
    let candidate = dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("model");
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| format!(".{value}"))
        .unwrap_or_default();
    for index in 1..=9999 {
        let next = dir.join(format!("{stem}-{index}{extension}"));
        if !next.exists() {
            return next;
        }
    }
    dir.join(format!("{stem}-copy{extension}"))
}

pub fn copy_into_imports(root: &Path, source: &Path) -> Result<SandboxFile, String> {
    let meta = fs::metadata(source)
        .map_err(|err| format!("failed to read source file: {err}"))?;
    if !meta.is_file() {
        return Err("selected path is not a file".to_string());
    }
    let extension = source
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase())
        .unwrap_or_default();
    if !matches!(extension.as_str(), "step" | "stp" | "brep") {
        return Err(
            "only STEP (.step, .stp) and BREP (.brep) files can be copied into the sandbox imports directory"
                .to_string(),
        );
    }
    let root = ensure_dirs(root)?;
    let imports = root.join("imports");
    let file_name = source
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| "source file name is not valid UTF-8".to_string())?;
    let target = unique_target(&imports, file_name);
    fs::copy(source, &target).map_err(|err| format!("failed to copy file into sandbox: {err}"))?;
    let copied_name = target
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or(file_name);
    describe_file("imports", copied_name, &target)
}

#[tauri::command]
pub fn list_sandbox_files(app: AppHandle) -> Result<SandboxListing, String> {
    list(&sandbox_root(&app))
}

#[tauri::command]
pub fn delete_sandbox_file(
    app: AppHandle,
    dir: String,
    name: String,
) -> Result<SandboxListing, String> {
    delete(&sandbox_root(&app), &dir, &name)
}

#[tauri::command]
pub async fn pick_import_file(app: AppHandle) -> Result<Option<SandboxListing>, String> {
    let owner = crate::platform::viewport_parent_handle(&app)?;
    let picked = tauri::async_runtime::spawn_blocking(move || crate::platform::open_file_dialog(owner))
        .await
        .map_err(|err| format!("file dialog task failed: {err}"))??;
    let Some(source) = picked else {
        return Ok(None);
    };
    let root = sandbox_root(&app);
    copy_into_imports(&root, &source)?;
    list(&root).map(Some)
}

#[tauri::command]
pub fn open_sandbox_folder(app: AppHandle, dir: String) -> Result<(), String> {
    let root = ensure_dirs(&sandbox_root(&app))?;
    let target = dir_path(&root, &dir)?;
    crate::platform::open_folder(&target)
}
