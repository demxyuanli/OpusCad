//! Tauri commands exposing the headless CAD agent benchmark.

use harness_eval::{run_benchmark, BenchmarkReport};

#[tauri::command]
pub async fn run_evaluation() -> Result<BenchmarkReport, String> {
    tauri::async_runtime::spawn_blocking(run_benchmark)
        .await
        .map_err(|err| format!("evaluation task failed: {err}"))
}

#[tauri::command]
pub fn save_eval_report(
    app: tauri::AppHandle,
    name: String,
    report: BenchmarkReport,
) -> Result<String, String> {
    let root = crate::sandbox::ensure_dirs(&crate::sandbox::sandbox_root(&app))?;
    let file_name = report_file_name(&name)?;
    let path = root.join("exports").join(&file_name);
    report.write(&path)?;
    Ok(format!("exports/{file_name}"))
}

fn report_file_name(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("report name is empty".to_string());
    }
    let invalid = |c: char| {
        c.is_control()
            || matches!(
                c,
                '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'
            )
    };
    if trimmed.chars().any(invalid) {
        return Err(format!("report name contains invalid characters: {trimmed}"));
    }
    let name = trimmed.trim_end_matches(['.', ' ']).to_string();
    if name.is_empty() || name == "." || name == ".." {
        return Err(format!("report name is invalid: {trimmed}"));
    }
    let base = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit());
    if reserved {
        return Err(format!("report name is a reserved device name: {trimmed}"));
    }
    if name.to_ascii_lowercase().ends_with(".json") {
        Ok(name)
    } else {
        Ok(format!("{name}.json"))
    }
}
