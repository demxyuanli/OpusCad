//! Provider configuration persistence (credential references only) and construction.

use std::path::PathBuf;

use harness_agent::LocalProvider;
use harness_ai::{EgressPolicy, ModelProvider, OpenAiProvider, ProviderConfig};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::credentials;

fn config_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join("provider.json"))
}

/// On-disk representation. API keys are never serialized here: only an OS
/// credential reference is stored. `api_key` is read solely to migrate legacy
/// plaintext configs and is stripped immediately after import.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct DiskProviderConfig {
    mode: String,
    base_url: String,
    model: String,
    #[serde(default, skip_serializing)]
    api_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    api_key_ref: Option<String>,
    temperature: f32,
    max_tokens: u32,
    timeout_secs: u64,
    max_iterations: u32,
    #[serde(default = "harness_ai::config::default_true")]
    confirm_risky_tools: bool,
    #[serde(default)]
    egress: EgressPolicy,
}

impl DiskProviderConfig {
    fn from_config(config: &ProviderConfig, api_key_ref: Option<String>) -> Self {
        Self {
            mode: config.mode.clone(),
            base_url: config.base_url.clone(),
            model: config.model.clone(),
            api_key: String::new(),
            api_key_ref,
            temperature: config.temperature,
            max_tokens: config.max_tokens,
            timeout_secs: config.timeout_secs,
            max_iterations: config.max_iterations,
            confirm_risky_tools: config.confirm_risky_tools,
            egress: config.egress.clone(),
        }
    }

    fn into_config(self, api_key: String) -> ProviderConfig {
        ProviderConfig {
            mode: self.mode,
            base_url: self.base_url,
            api_key,
            model: self.model,
            temperature: self.temperature,
            max_tokens: self.max_tokens,
            timeout_secs: self.timeout_secs,
            max_iterations: self.max_iterations,
            confirm_risky_tools: self.confirm_risky_tools,
            egress: self.egress,
        }
    }
}

fn write_disk_config(path: &PathBuf, disk: &DiskProviderConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create config directory: {err}"))?;
    }
    let text = serde_json::to_string_pretty(disk)
        .map_err(|err| format!("failed to encode provider config: {err}"))?;
    if text.contains("\"api_key\"") {
        return Err("refusing to persist plaintext api_key in provider config".to_string());
    }
    std::fs::write(path, text).map_err(|err| format!("failed to save provider config: {err}"))
}

pub fn load_provider_config(app: &AppHandle) -> ProviderConfig {
    let env_config = ProviderConfig::from_env();
    let mut config = env_config.clone();
    if let Some(path) = config_path(app) {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(mut disk) = serde_json::from_str::<DiskProviderConfig>(&text) {
                let mut api_key = String::new();
                if !disk.api_key.trim().is_empty() {
                    let legacy = disk.api_key.trim().to_string();
                    match credentials::store_provider_secret(app, &legacy) {
                        Ok(reference) => {
                            api_key = legacy;
                            disk.api_key.clear();
                            disk.api_key_ref = Some(reference);
                            if let Err(err) = write_disk_config(&path, &disk) {
                                eprintln!("failed to rewrite legacy provider config: {err}");
                            }
                        }
                        Err(err) => {
                            eprintln!(
                                "failed to migrate plaintext provider key to OS credential store: {err}"
                            );
                            disk.api_key.clear();
                            let _ = write_disk_config(&path, &disk);
                        }
                    }
                } else if let Some(reference) = disk.api_key_ref.clone() {
                    match credentials::load_provider_secret(app, &reference) {
                        Ok(Some(secret)) => api_key = secret,
                        Ok(None) => {}
                        Err(err) => eprintln!("failed to load provider credential: {err}"),
                    }
                }
                let saved = disk.into_config(api_key).normalize_legacy_settings();
                if saved.validate().is_ok() {
                    config = ProviderConfig::apply_env_fallback(saved, &env_config);
                }
            }
        }
    }
    config
}

pub(super) fn save_provider_config(app: &AppHandle, config: &ProviderConfig) -> Result<(), String> {
    let Some(path) = config_path(app) else {
        return Ok(());
    };
    let key = config.api_key.trim();
    let api_key_ref = if key.is_empty() {
        credentials::delete_provider_secret(app)?;
        None
    } else {
        Some(credentials::store_provider_secret(app, key)?)
    };
    let disk = DiskProviderConfig::from_config(config, api_key_ref);
    write_disk_config(&path, &disk)
}

pub(super) fn build_provider(config: &ProviderConfig) -> Result<Box<dyn ModelProvider>, String> {
    if config.is_openai() {
        Ok(Box::new(OpenAiProvider::new(config.clone())?))
    } else {
        Ok(Box::new(LocalProvider::new()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_provider_config_never_serializes_api_key() {
        let mut config = ProviderConfig::default();
        config.api_key = "sk-should-never-hit-disk".to_string();
        let disk = DiskProviderConfig::from_config(&config, Some("os-dpapi:provider-api-key".to_string()));
        let text = serde_json::to_string_pretty(&disk).expect("serialize");
        assert!(!text.contains("sk-should-never-hit-disk"));
        assert!(!text.contains("\"api_key\""));
        assert!(text.contains("os-dpapi:provider-api-key"));
    }
}
