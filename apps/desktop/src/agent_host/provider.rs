//! Provider configuration persistence and provider construction.

use std::path::PathBuf;

use harness_agent::LocalProvider;
use harness_ai::{ModelProvider, OpenAiProvider, ProviderConfig};
use tauri::{AppHandle, Manager};

fn config_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join("provider.json"))
}

pub fn load_provider_config(app: &AppHandle) -> ProviderConfig {
    let env_config = ProviderConfig::from_env();
    let mut config = env_config.clone();
    if let Some(path) = config_path(app) {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(saved) = serde_json::from_str::<ProviderConfig>(&text) {
                let saved = saved.normalize_legacy_settings();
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
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create config directory: {err}"))?;
    }
    let text = serde_json::to_string_pretty(config)
        .map_err(|err| format!("failed to encode provider config: {err}"))?;
    std::fs::write(&path, text).map_err(|err| format!("failed to save provider config: {err}"))
}

pub(super) fn build_provider(config: &ProviderConfig) -> Result<Box<dyn ModelProvider>, String> {
    if config.is_openai() {
        Ok(Box::new(OpenAiProvider::new(config.clone())?))
    } else {
        Ok(Box::new(LocalProvider::new()))
    }
}
