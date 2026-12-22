import { useEffect, useState } from "react";
import type { FormEvent } from "react";

import { configureProvider, testProvider } from "./api";
import { useI18n } from "./i18n";
import type { ProviderConfigInput, ProviderProbe, PublicProviderConfig } from "./types";

type ProviderSettingsProps = {
  config: PublicProviderConfig | null;
  onClose: () => void;
  onSaved: (config: PublicProviderConfig) => void;
};

type FormState = {
  mode: string;
  baseUrl: string;
  model: string;
  apiKey: string;
  clearApiKey: boolean;
  temperature: string;
  maxTokens: string;
  timeoutSecs: string;
  maxIterations: string;
  confirmRiskyTools: boolean;
};

const PRESETS = [
  { id: "openai", label: "OpenAI", baseUrl: "https://api.openai.com/v1", model: "gpt-4o-mini" },
  {
    id: "deepseek",
    label: "DeepSeek 4.1 Flash 1214",
    baseUrl: "https://api.deepseek.com",
    model: "deepseek-flash",
  },
  { id: "ollama", label: "Ollama", baseUrl: "http://localhost:11434/v1", model: "qwen2.5:7b" },
];

function resolvedEndpoint(baseUrl: string): string {
  const trimmed = baseUrl.trim().replace(/\/+$/, "");
  if (!trimmed) {
    return "";
  }
  if (trimmed.endsWith("/chat/completions")) {
    return trimmed;
  }
  return `${trimmed}/chat/completions`;
}

function initialState(config: PublicProviderConfig | null): FormState {
  return {
    mode: config?.mode ?? "local",
    baseUrl: config?.base_url ?? "https://api.openai.com/v1",
    model: config?.model ?? "gpt-4o-mini",
    apiKey: "",
    clearApiKey: false,
    temperature: String(config?.temperature ?? 0.2),
    maxTokens: String(config?.max_tokens ?? 8192),
    timeoutSecs: String(config?.timeout_secs ?? 120),
    maxIterations: String(config?.max_iterations ?? 24),
    confirmRiskyTools: config?.confirm_risky_tools ?? true,
  };
}

function ProviderSettings({ config, onClose, onSaved }: ProviderSettingsProps) {
  const { t } = useI18n();
  const [form, setForm] = useState<FormState>(() => initialState(config));
  const [saving, setSaving] = useState(false);
  const [testing, setTesting] = useState(false);
  const [probe, setProbe] = useState<ProviderProbe | null>(null);
  const [testError, setTestError] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    const onKeyDown = (event: globalThis.KeyboardEvent) => {
      if (event.key === "Escape") {
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onClose]);

  const resetProbe = () => {
    setProbe(null);
    setTestError("");
  };

  const update = <K extends keyof FormState>(key: K, value: FormState[K]) => {
    resetProbe();
    setForm((current) => ({ ...current, [key]: value }));
  };

  const applyPreset = (preset: (typeof PRESETS)[number]) => {
    resetProbe();
    setForm((current) => ({
      ...current,
      mode: "openai",
      baseUrl: preset.baseUrl,
      model: preset.model,
    }));
  };

  const buildInput = (): ProviderConfigInput | null => {
    const temperature = Number(form.temperature);
    const maxTokens = Number(form.maxTokens);
    const timeoutSecs = Number(form.timeoutSecs);
    const maxIterations = Number(form.maxIterations);
    if (![temperature, maxTokens, timeoutSecs, maxIterations].every((value) => Number.isFinite(value))) {
      setError(t("provider.numericError"));
      return null;
    }
    return {
      mode: form.mode,
      base_url: form.baseUrl.trim(),
      model: form.model.trim(),
      api_key: form.apiKey.trim() ? form.apiKey.trim() : null,
      clear_api_key: form.clearApiKey,
      temperature,
      max_tokens: Math.round(maxTokens),
      timeout_secs: Math.round(timeoutSecs),
      max_iterations: Math.round(maxIterations),
      confirm_risky_tools: form.confirmRiskyTools,
    };
  };

  const handleTest = () => {
    setError("");
    resetProbe();
    const input = buildInput();
    if (!input) {
      return;
    }
    setTesting(true);
    testProvider(input)
      .then((result) => {
        setProbe(result);
      })
      .catch((reason) => {
        setTestError(String(reason));
      })
      .finally(() => {
        setTesting(false);
      });
  };

  const handleSubmit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setError("");
    resetProbe();
    const input = buildInput();
    if (!input) {
      return;
    }
    setSaving(true);
    configureProvider(input)
      .then((saved) => {
        onSaved(saved);
        onClose();
      })
      .catch((reason) => {
        setError(String(reason));
      })
      .finally(() => {
        setSaving(false);
      });
  };

  const openai = form.mode === "openai";
  const endpoint = resolvedEndpoint(form.baseUrl);
  const keepSavedKey = Boolean(config?.api_key_set) && !form.clearApiKey && !form.apiKey.trim();

  return (
    <div
      className="modal-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) {
          onClose();
        }
      }}
    >
      <form className="provider-modal" onSubmit={handleSubmit}>
        <div className="provider-modal-head">
          <div>
            <div className="provider-modal-title">{t("provider.modalTitle")}</div>
            <div className="provider-modal-sub">{t("provider.modalSub")}</div>
          </div>
          <button type="button" className="ghost-button" onClick={onClose}>
            {t("provider.close")}
          </button>
        </div>

        <div className="provider-mode-row">
          <button
            type="button"
            className={`mode-tab ${openai ? "active" : ""}`}
            onClick={() => update("mode", "openai")}
          >
            {t("provider.modeOpenAi")}
          </button>
          <button
            type="button"
            className={`mode-tab ${!openai ? "active" : ""}`}
            onClick={() => update("mode", "local")}
          >
            {t("provider.modeLocal")}
          </button>
        </div>

        <div className="provider-presets">
          <span className="provider-label-inline">{t("provider.presets")}</span>
          {PRESETS.map((preset) => (
            <button
              key={preset.id}
              type="button"
              className="preset-chip"
              onClick={() => applyPreset(preset)}
            >
              {preset.label}
            </button>
          ))}
        </div>

        <div className={`provider-grid ${openai ? "" : "is-dimmed"}`}>
          <label className="provider-field provider-field-wide">
            <span>{t("provider.baseUrl")}</span>
            <input
              type="text"
              value={form.baseUrl}
              onChange={(event) => update("baseUrl", event.target.value)}
              placeholder="https://api.openai.com/v1"
              spellCheck={false}
              disabled={!openai}
            />
          </label>
          <label className="provider-field">
            <span>{t("provider.model")}</span>
            <input
              type="text"
              value={form.model}
              onChange={(event) => update("model", event.target.value)}
              placeholder="gpt-4o-mini"
              spellCheck={false}
              disabled={!openai}
            />
          </label>
          <label className="provider-field">
            <span>{t("provider.apiKey")}</span>
            <input
              type="password"
              value={form.apiKey}
              onChange={(event) => update("apiKey", event.target.value)}
              placeholder={
                config?.api_key_set
                  ? t("provider.apiKeyKeepPlaceholder")
                  : t("provider.apiKeyOptionalPlaceholder")
              }
              autoComplete="off"
              disabled={!openai || form.clearApiKey}
            />
          </label>
          <div className="provider-field provider-field-wide provider-key-row">
            <div className="provider-key-note">
              {config?.api_key_set
                ? t("provider.savedKey", {
                    hint: config.api_key_hint,
                    suffix: keepSavedKey ? t("provider.willBeKept") : "",
                  })
                : t("provider.noKey")}
            </div>
            {config?.api_key_set ? (
              <label className="provider-check">
                <input
                  type="checkbox"
                  checked={form.clearApiKey}
                  onChange={(event) => update("clearApiKey", event.target.checked)}
                  disabled={!openai}
                />
                <span>{t("provider.clearSavedKey")}</span>
              </label>
            ) : null}
          </div>
          <label className="provider-field">
            <span>{t("provider.temperature")}</span>
            <input
              type="number"
              min={0}
              max={2}
              step={0.05}
              value={form.temperature}
              onChange={(event) => update("temperature", event.target.value)}
            />
          </label>
          <label className="provider-field">
            <span>{t("provider.maxTokens")}</span>
            <input
              type="number"
              min={0}
              max={32768}
              step={64}
              value={form.maxTokens}
              onChange={(event) => update("maxTokens", event.target.value)}
            />
          </label>
          <label className="provider-field">
            <span>{t("provider.timeout")}</span>
            <input
              type="number"
              min={5}
              max={600}
              step={5}
              value={form.timeoutSecs}
              onChange={(event) => update("timeoutSecs", event.target.value)}
            />
          </label>
          <label className="provider-field">
            <span>{t("provider.maxIterations")}</span>
            <input
              type="number"
              min={1}
              max={32}
              step={1}
              value={form.maxIterations}
              onChange={(event) => update("maxIterations", event.target.value)}
            />
          </label>
        </div>
        <div className="provider-hint">{t("provider.maxTokensHint")}</div>

        <div className="provider-approval-row">
          <label className="provider-check">
            <input
              type="checkbox"
              checked={form.confirmRiskyTools}
              onChange={(event) => update("confirmRiskyTools", event.target.checked)}
            />
            <span>{t("provider.confirmRisky")}</span>
          </label>
          <div className="provider-hint">{t("provider.confirmHint")}</div>
        </div>

        <div className="provider-endpoint">
          <span>POST</span>
          <code>
            {openai
              ? endpoint || t("provider.baseUrlRequired")
              : t("provider.localNoRequest")}
          </code>
        </div>

        {!openai ? <div className="provider-hint">{t("provider.localHint")}</div> : null}

        {probe ? (
          <div className={`provider-probe ${probe.ok ? "is-ok" : "is-bad"}`}>
            <span className="provider-probe-title">
              {probe.ok ? t("provider.connectionOk") : t("provider.connectionFailed")}
            </span>
            <span className="provider-probe-detail">
              {probe.model} / {probe.endpoint} / {probe.latency_ms} ms / {probe.message}
            </span>
          </div>
        ) : null}

        {testError ? <div className="agent-error">{testError}</div> : null}
        {error ? <div className="agent-error">{error}</div> : null}

        <div className="provider-modal-foot">
          <button
            type="button"
            className="ghost-button"
            onClick={handleTest}
            disabled={testing || saving}
          >
            {testing ? t("provider.testing") : t("provider.test")}
          </button>
          <div className="provider-foot-spacer" />
          <button type="button" className="ghost-button" onClick={onClose}>
            {t("provider.cancel")}
          </button>
          <button type="submit" className="primary-button" disabled={saving || testing}>
            {saving ? t("provider.saving") : t("provider.save")}
          </button>
        </div>
      </form>
    </div>
  );
}

export default ProviderSettings;
