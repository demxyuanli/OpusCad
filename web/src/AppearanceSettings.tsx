import { useEffect, useState } from "react";

import {
  ACCENT_PRESETS,
  DEFAULT_APPEARANCE,
  FONT_FAMILY_PRESETS,
  FONT_SIZE_PRESETS,
  MAX_FONT_SIZE,
  MIN_FONT_SIZE,
  THEME_PRESETS,
  applyAppearance,
  normalizeHex,
  themeDefaultAccent,
  type AppearanceSettings,
  type FontFamilyId,
  type ThemeId,
} from "./appearance";
import { LOCALE_OPTIONS, localeLabel, tr, useI18n } from "./i18n";

type AppearanceSettingsProps = {
  settings: AppearanceSettings;
  onClose: () => void;
  onSave: (settings: AppearanceSettings) => void;
  onPreview?: (settings: AppearanceSettings) => void;
};

function AppearanceSettings({ settings, onClose, onSave, onPreview }: AppearanceSettingsProps) {
  const { t } = useI18n();
  const [draft, setDraft] = useState<AppearanceSettings>(settings);
  const [hexInput, setHexInput] = useState(settings.accent ?? "");

  useEffect(() => {
    applyAppearance(draft);
    onPreview?.(draft);
  }, [draft, onPreview]);

  const handleCancel = () => {
    applyAppearance(settings);
    onClose();
  };

  useEffect(() => {
    const onKeyDown = (event: globalThis.KeyboardEvent) => {
      if (event.key === "Escape") {
        applyAppearance(settings);
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onClose, settings]);

  const update = <K extends keyof AppearanceSettings>(key: K, value: AppearanceSettings[K]) => {
    setDraft((current) => ({ ...current, [key]: value }));
  };

  const selectTheme = (theme: ThemeId) => {
    setDraft((current) => ({ ...current, theme }));
  };

  const selectAccent = (accent: string | null) => {
    update("accent", accent);
    setHexInput(accent ?? "");
  };

  const handleCustomColor = (value: string) => {
    const normalized = normalizeHex(value);
    setHexInput(value);
    if (normalized) {
      update("accent", normalized);
    }
  };

  const handleHexBlur = () => {
    if (!hexInput.trim()) {
      selectAccent(null);
      return;
    }
    const normalized = normalizeHex(hexInput);
    if (normalized) {
      setHexInput(normalized);
      update("accent", normalized);
    } else {
      setHexInput(draft.accent ?? "");
    }
  };

  const handleReset = () => {
    setDraft(DEFAULT_APPEARANCE);
    setHexInput("");
  };

  const activeTheme = THEME_PRESETS.find((item) => item.id === draft.theme) ?? THEME_PRESETS[0];
  const activeThemeLabel = tr(t, `theme.${activeTheme.id}.label`, activeTheme.label);
  const effectiveAccent = draft.accent ?? themeDefaultAccent(draft.theme);
  const activeFamily = FONT_FAMILY_PRESETS.find((item) => item.id === draft.fontFamily) ?? FONT_FAMILY_PRESETS[0];
  const activeFamilyLabel = tr(t, `fontFamily.${activeFamily.id}`, activeFamily.label);

  return (
    <div
      className="modal-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) {
          handleCancel();
        }
      }}
    >
      <div
        className="provider-modal appearance-modal"
        role="dialog"
        aria-modal="true"
        aria-label={t("settings.dialogAria")}
      >
        <div className="provider-modal-head">
          <div>
            <div className="provider-modal-title">{t("settings.title")}</div>
            <div className="provider-modal-sub">{t("settings.subtitle")}</div>
          </div>
          <button type="button" className="ghost-button" onClick={handleCancel}>
            {t("settings.close")}
          </button>
        </div>

        <div className="appearance-section">
          <div className="appearance-section-head">
            <span className="provider-label-inline">{t("settings.language")}</span>
            <span className="appearance-section-value">{localeLabel(draft.locale, t)}</span>
          </div>
          <div className="segmented appearance-language-presets" role="radiogroup" aria-label={t("settings.language")}>
            {LOCALE_OPTIONS.map((option) => (
              <button
                key={option.id}
                type="button"
                role="radio"
                aria-checked={draft.locale === option.id}
                className={`segment-button ${draft.locale === option.id ? "active" : ""}`}
                onClick={() => update("locale", option.id)}
              >
                {t(option.labelKey)}
              </button>
            ))}
          </div>
        </div>

        <div className="appearance-section">
          <div className="appearance-section-head">
            <span className="provider-label-inline">{t("settings.theme")}</span>
            <span className="appearance-section-value">{activeThemeLabel}</span>
          </div>
          <div className="appearance-theme-grid">
            {THEME_PRESETS.map((theme) => (
              <button
                key={theme.id}
                type="button"
                className={`theme-card ${draft.theme === theme.id ? "active" : ""}`}
                onClick={() => selectTheme(theme.id)}
              >
                <span className="theme-swatches">
                  {theme.swatches.map((color, index) => (
                    <span key={color} className="theme-swatch" style={{ background: color, zIndex: 3 - index }} />
                  ))}
                </span>
                <span className="theme-card-title">
                  {tr(t, `theme.${theme.id}.label`, theme.label)}
                </span>
                <span className="theme-card-desc">
                  {tr(t, `theme.${theme.id}.desc`, theme.description)}
                </span>
              </button>
            ))}
          </div>
        </div>

        <div className="appearance-section">
          <div className="appearance-section-head">
            <span className="provider-label-inline">{t("settings.accentColor")}</span>
            <span className="appearance-section-value">{effectiveAccent.toUpperCase()}</span>
          </div>
          <div className="accent-row">
            <button
              type="button"
              className={`accent-swatch accent-default ${draft.accent === null ? "active" : ""}`}
              onClick={() => selectAccent(null)}
              title={t("settings.autoTitle")}
              style={{ background: activeTheme.defaultAccent }}
            >
              <span>{t("settings.auto")}</span>
            </button>
            {ACCENT_PRESETS.map((preset) => {
              const presetLabel = tr(t, `accent.${preset.id}`, preset.label);
              return (
                <button
                  key={preset.id}
                  type="button"
                  className={`accent-swatch ${draft.accent === preset.color ? "active" : ""}`}
                  style={{ background: preset.color }}
                  onClick={() => selectAccent(preset.color)}
                  title={presetLabel}
                  aria-label={presetLabel}
                />
              );
            })}
            <label className="accent-custom" title={t("settings.customTitle")}>
              <input
                type="color"
                value={effectiveAccent}
                onChange={(event) => handleCustomColor(event.target.value)}
                aria-label={t("settings.customTitle")}
              />
              <span>{t("settings.custom")}</span>
            </label>
            <input
              type="text"
              className="accent-hex"
              value={hexInput}
              onChange={(event) => setHexInput(event.target.value)}
              onBlur={handleHexBlur}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  handleHexBlur();
                }
              }}
              placeholder={t("settings.auto")}
              spellCheck={false}
              aria-label={t("settings.accentHexAria")}
            />
          </div>
        </div>

        <div className="appearance-section">
          <div className="appearance-section-head">
            <span className="provider-label-inline">{t("settings.typography")}</span>
            <span className="appearance-section-value">{draft.fontSize} px</span>
          </div>
          <div className="appearance-font-row">
            <span className="appearance-row-label">{t("settings.fontSize")}</span>
            <input
              type="range"
              className="appearance-range"
              min={MIN_FONT_SIZE}
              max={MAX_FONT_SIZE}
              step={1}
              value={draft.fontSize}
              onChange={(event) => update("fontSize", Number(event.target.value))}
              aria-label={t("settings.fontSizeAria")}
            />
            <div className="segmented appearance-size-presets">
              {FONT_SIZE_PRESETS.map((preset) => (
                <button
                  key={preset.label}
                  type="button"
                  className={`segment-button ${draft.fontSize === preset.size ? "active" : ""}`}
                  onClick={() => update("fontSize", preset.size)}
                  title={`${preset.size} px`}
                >
                  {preset.label}
                </button>
              ))}
            </div>
          </div>
          <div className="appearance-font-row">
            <span className="appearance-row-label">{t("settings.fontFamily")}</span>
            <div className="segmented appearance-family-presets">
              {FONT_FAMILY_PRESETS.map((family) => (
                <button
                  key={family.id}
                  type="button"
                  className={`segment-button ${draft.fontFamily === family.id ? "active" : ""}`}
                  onClick={() => update("fontFamily", family.id as FontFamilyId)}
                >
                  {tr(t, `fontFamily.${family.id}`, family.label)}
                </button>
              ))}
            </div>
          </div>
        </div>

        <div className="appearance-preview">
          <div className="appearance-preview-head">
            <span className="provider-label-inline">{t("settings.preview")}</span>
            <span className="appearance-preview-meta">
              {activeThemeLabel} / {activeFamilyLabel} / {draft.fontSize} px
            </span>
          </div>
          <div className="appearance-preview-body">
            <div className="appearance-preview-bubble">{t("settings.previewBubble")}</div>
            <div className="appearance-preview-row">
              <span className="appearance-preview-badge">{t("settings.previewRunning")}</span>
              <span className="appearance-preview-text">
                {t("settings.previewTextBefore")}
                <code>dogs / OCCT</code>
                {t("settings.previewTextAfter")}
              </span>
            </div>
            <div className="appearance-preview-actions">
              <button type="button" className="primary-button">
                {t("settings.previewPrimary")}
              </button>
              <span className="chip">{t("settings.previewChip")}</span>
              <span className="chip">
                <span className="dot live" /> {t("settings.previewLive")}
              </span>
            </div>
          </div>
        </div>

        <div className="provider-modal-foot appearance-foot">
          <button type="button" className="ghost-button" onClick={handleReset}>
            {t("settings.reset")}
          </button>
          <div className="appearance-foot-actions">
            <button type="button" className="ghost-button" onClick={handleCancel}>
              {t("settings.cancel")}
            </button>
            <button
              type="button"
              className="primary-button"
              onClick={() => {
                onSave(draft);
                onClose();
              }}
            >
              {t("settings.save")}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

export default AppearanceSettings;
