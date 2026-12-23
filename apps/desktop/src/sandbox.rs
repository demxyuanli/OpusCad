//! Sandbox workspace management: listing, importing, and deleting CAD files.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use harness_agent::path_policy;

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
    path_policy::ensure_sandbox_dirs(root)
}

fn dir_path(root: &Path, dir: &str) -> Result<PathBuf, String> {
    match dir {
        "exports" | "imports" | "projects" => Ok(root.join(dir)),
        other => Err(format!("unknown sandbox directory: {other}")),
    }
}

/// Resolve an import request to a canonical regular file inside `imports/`.
pub fn resolve_import_path(root: &Path, raw: &str) -> Result<PathBuf, String> {
    path_policy::resolve_import_file(root, raw)
}

/// Resolve an export request to a canonical target path inside `exports/`.
pub fn resolve_export_path(root: &Path, file_name: &str) -> Result<PathBuf, String> {
    path_policy::resolve_export_target(root, file_name)
}

pub fn project_file_name(raw: &str) -> Result<String, String> {
    path_policy::project_file_name(raw)
}

pub fn export_file_name(raw: &str, extension: &str) -> Result<String, String> {
    path_policy::export_file_name(raw, extension)
}

pub fn resolve_project_path(root: &Path, raw: &str) -> Result<PathBuf, String> {
    path_policy::resolve_project_file(root, raw)
}

pub fn resolve_project_save_target(root: &Path, file_name: &str) -> Result<PathBuf, String> {
    path_policy::resolve_project_save_target(root, file_name)
}

fn safe_file_name(name: &str) -> Result<&str, String> {
    path_policy::safe_file_name(name)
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
