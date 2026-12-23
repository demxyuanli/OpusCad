//! Provider configuration shared by the agent loop and settings UI.

use serde::{Deserialize, Serialize};

use crate::egress::EgressPolicy;

pub const MODE_OPENAI: &str = "openai";
pub const MODE_LOCAL: &str = "local";

const DEFAULT_BASE_URL: &str = "https://api.openai.com/v1";
const DEFAULT_MODEL: &str = "gpt-4o-mini";
pub const DEEPSEEK_BASE_URL: &str = "https://api.deepseek.com";
pub const DEEPSEEK_MODEL: &str = "deepseek-flash";
pub const DEEPSEEK_MODEL_VERSION: &str = "DeepSeek-V4.1-Flash-1214";

const LEGACY_DEEPSEEK_MODELS: [&str; 4] = [
    "deepseek-chat",
    "deepseek-reasoner",
    "deepseek-v4-flash",
    "deepseek-v4-flash-vision-exp",
];

pub fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub mode: String,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub temperature: f32,
    pub max_tokens: u32,
    pub timeout_secs: u64,
    pub max_iterations: u32,
    #[serde(default = "default_true")]
    pub confirm_risky_tools: bool,
    #[serde(default)]
    pub egress: EgressPolicy,
}

impl Default for ProviderConfig {
    fn default() -> Self {
        Self {
            mode: MODE_LOCAL.to_string(),
            base_url: DEFAULT_BASE_URL.to_string(),
            api_key: String::new(),
            model: DEFAULT_MODEL.to_string(),
            temperature: 0.2,
            max_tokens: 8192,
            timeout_secs: 120,
            max_iterations: 24,
            confirm_risky_tools: true,
            egress: EgressPolicy::default(),
        }
    }
}

impl ProviderConfig {
    pub fn from_env() -> Self {
        let mut config = Self::default();
        let explicit_key = env_nonempty("OPUSCAD_API_KEY")
            .or_else(|| env_nonempty("THREED_EXPLORER_API_KEY"))
            .or_else(|| env_nonempty("OPENAI_API_KEY"));
        if let Some(key) = explicit_key {
            config.api_key = key;
        } else if let Some(key) = env_nonempty("DEEPSEEK_API_KEY") {
            config.api_key = key;
            config.base_url = DEEPSEEK_BASE_URL.to_string();
            config.model = DEEPSEEK_MODEL.to_string();
        }
        if let Some(base) = env_nonempty("OPUSCAD_BASE_URL")
            .or_else(|| env_nonempty("THREED_EXPLORER_BASE_URL"))
            .or_else(|| env_nonempty("OPENAI_BASE_URL"))
        {
            config.base_url = base;
        }
        if let Some(model) = env_nonempty("OPUSCAD_MODEL")
            .or_else(|| env_nonempty("THREED_EXPLORER_MODEL"))
            .or_else(|| env_nonempty("OPENAI_MODEL"))
        {
            config.model = model;
        }
        let explicit_mode = env_nonempty("OPUSCAD_MODE")
            .or_else(|| env_nonempty("THREED_EXPLORER_MODE"))
            .and_then(|value| normalize_mode(&value).map(|mode| mode.to_string()));
        config.mode = match explicit_mode {
            Some(mode) => mode,
            None if !config.api_key.trim().is_empty() => MODE_OPENAI.to_string(),
            None => MODE_LOCAL.to_string(),
        };
        config
    }

    pub fn normalized_mode(&self) -> String {
        normalize_mode(&self.mode).unwrap_or(MODE_LOCAL).to_string()
    }

    pub fn normalize_legacy_settings(mut self) -> Self {
        let endpoint = self.base_url.to_ascii_lowercase();
        let model = self.model.trim().to_ascii_lowercase();
        let is_deepseek = endpoint.contains("deepseek") || model.contains("deepseek");
        if endpoint.contains("api.deepseek.com") && LEGACY_DEEPSEEK_MODELS.contains(&model.as_str())
        {
            self.model = DEEPSEEK_MODEL.to_string();
        }
        if is_deepseek && self.max_tokens > 0 && self.max_tokens <= 1024 {
            // Older builds defaulted to 1024 tokens, which thinking models exhaust on
            // reasoning before they can emit a tool call.
            self.max_tokens = 8192;
        }
        self
    }

    pub fn apply_env_fallback(saved: Self, env: &Self) -> Self {
        let saved_uses_defaults =
            saved.base_url == DEFAULT_BASE_URL && saved.model == DEFAULT_MODEL;
        if !saved.api_key.trim().is_empty() || env.api_key.trim().is_empty() {
            return saved;
        }
        let mut merged = saved;
        merged.api_key = env.api_key.clone();
        if merged.base_url == DEFAULT_BASE_URL {
            merged.base_url = env.base_url.clone();
        }
        if merged.model == DEFAULT_MODEL {
            merged.model = env.model.clone();
        }
        if merged.normalized_mode() == MODE_LOCAL && saved_uses_defaults {
            merged.mode = env.normalized_mode();
        }
        merged
    }

    pub fn is_openai(&self) -> bool {
        self.normalized_mode() == MODE_OPENAI
    }

    pub fn endpoint(&self) -> String {
        chat_completions_url(&self.base_url)
    }

    pub fn provider_label(&self) -> String {
        if self.is_openai() {
            format!("openai-compatible / {}", self.model.trim())
        } else {
            "local deterministic fallback".to_string()
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if normalize_mode(&self.mode).is_none() {
            return Err(format!(
                "provider mode must be '{}' or '{}', got '{}'",
                MODE_OPENAI, MODE_LOCAL, self.mode
            ));
        }
        if !self.temperature.is_finite() || !(0.0..=2.0).contains(&self.temperature) {
            return Err("temperature must be between 0 and 2".to_string());
        }
        if self.max_tokens > 32768 {
            return Err("max_tokens must be 32768 or less".to_string());
        }
        if !(5..=600).contains(&self.timeout_secs) {
            return Err("timeout_secs must be between 5 and 600".to_string());
        }
        if !(1..=32).contains(&self.max_iterations) {
            return Err("max_iterations must be between 1 and 32".to_string());
        }
        if self.is_openai() {
            let base = self.base_url.trim();
            if base.is_empty() {
                return Err("base_url is required for OpenAI-compatible mode".to_string());
            }
            if !(base.starts_with("http://") || base.starts_with("https://")) {
                return Err("base_url must start with http:// or https://".to_string());
            }
            if self.model.trim().is_empty() {
                return Err("model is required for OpenAI-compatible mode".to_string());
            }
        }
        Ok(())
    }

    pub fn merge_input(&self, input: &ProviderConfigInput) -> Self {
        let api_key = if input.clear_api_key {
            String::new()
        } else if let Some(value) = input.api_key.as_ref() {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                self.api_key.clone()
            } else {
                trimmed.to_string()
            }
        } else {
            self.api_key.clone()
        };
        let mode = normalize_mode(&input.mode)
            .map(|value| value.to_string())
            .unwrap_or_else(|| input.mode.trim().to_string());
        Self {
            mode,
            base_url: input.base_url.trim().to_string(),
            api_key,
            model: input.model.trim().to_string(),
            temperature: input.temperature,
            max_tokens: input.max_tokens,
            timeout_secs: input.timeout_secs,
            max_iterations: input.max_iterations,
            confirm_risky_tools: input.confirm_risky_tools,
            egress: input
                .egress
                .clone()
                .unwrap_or_else(|| self.egress.clone()),
        }
    }

    pub fn to_public(&self) -> PublicProviderConfig {
        let key = self.api_key.trim();
        let api_key_hint = if key.is_empty() {
            String::new()
        } else if key.len() <= 4 {
            "****".to_string()
        } else {
            format!("...{}", &key[key.len() - 4..])
        };
        PublicProviderConfig {
            mode: self.normalized_mode(),
            base_url: self.base_url.clone(),
            model: self.model.clone(),
            temperature: self.temperature,
            max_tokens: self.max_tokens,
            timeout_secs: self.timeout_secs,
            max_iterations: self.max_iterations,
            confirm_risky_tools: self.confirm_risky_tools,
            egress: self.egress.clone(),
            api_key_set: !key.is_empty(),
            api_key_hint,
            endpoint: self.endpoint(),
            label: self.provider_label(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct PublicProviderConfig {
    pub mode: String,
    pub base_url: String,
    pub model: String,
    pub temperature: f32,
    pub max_tokens: u32,
    pub timeout_secs: u64,
    pub max_iterations: u32,
    pub confirm_risky_tools: bool,
    pub egress: EgressPolicy,
    pub api_key_set: bool,
    pub api_key_hint: String,
    pub endpoint: String,
    pub label: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ProviderConfigInput {
    pub mode: String,
    pub base_url: String,
    pub model: String,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub clear_api_key: bool,
    pub temperature: f32,
    pub max_tokens: u32,
    pub timeout_secs: u64,
    pub max_iterations: u32,
    #[serde(default = "default_true")]
    pub confirm_risky_tools: bool,
    #[serde(default)]
    pub egress: Option<EgressPolicy>,
}

pub fn normalize_mode(value: &str) -> Option<&'static str> {
    let lowered = value.trim().to_ascii_lowercase().replace('-', "_");
    match lowered.as_str() {
        "openai" | "openai_compatible" | "openai_compat" | "compatible" => Some(MODE_OPENAI),
        "local" | "fallback" | "local_fallback" | "offline" => Some(MODE_LOCAL),
        _ => None,
    }
}

fn env_nonempty(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .filter(|value| !value.trim().is_empty())
}

pub fn chat_completions_url(base_url: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.ends_with("/chat/completions") {
        trimmed.to_string()
    } else {
        format!("{trimmed}/chat/completions")
    }
}
