import { useState } from "react";

import { getDocumentSection, setStandardView } from "./api";
import { useI18n } from "./i18n";
import { RedoIcon, ResetIcon, UndoIcon } from "./Icons";
import { displayModeLabel } from "./labels";
import { DISPLAY_MODES } from "./types";

const STANDARD_VIEWS = ["iso", "top", "bottom", "front", "back", "left", "right"] as const;

type ViewportToolbarProps = {
  cadMode: boolean;
  cadActive: boolean;
  title: string;
  source: string;
  displayMode: string;
  canUndo: boolean;
  canRedo: boolean;
  onUndo: () => void;
  onRedo: () => void;
  onSelectDisplayMode: (mode: string) => void;
  onResetView: () => void;
  onError: (message: string) => void;
};

export default function ViewportToolbar({
  cadMode,
  cadActive,
  title,
  source,
  displayMode,
  canUndo,
  canRedo,
  onUndo,
  onRedo,
  onSelectDisplayMode,
  onResetView,
  onError,
}: ViewportToolbarProps) {
  const { t } = useI18n();
  const [sectionOpen, setSectionOpen] = useState(false);
  const [sectionAxis, setSectionAxis] = useState("z");
  const [sectionPosition, setSectionPosition] = useState("0");
  const [sectionBusy, setSectionBusy] = useState(false);
  const [sectionResult, setSectionResult] = useState("");
  const [sectionError, setSectionError] = useState("");

  const chooseStandardView = (view: string) => {
    if (!view) {
      return;
    }
    onError("");
    setStandardView(view).catch((error) => onError(String(error)));
  };

  const runSection = () => {
    if (sectionBusy) {
      return;
    }
    const position = Number(sectionPosition);
    if (!Number.isFinite(position)) {
      setSectionError(t("section.invalidPosition"));
      return;
    }
    setSectionBusy(true);
    setSectionError("");
    setSectionResult("");
    getDocumentSection(sectionAxis, position)
      .then((result) => setSectionResult(result))
      .catch((error) => setSectionError(String(error)))
      .finally(() => setSectionBusy(false));
  };

  return (
    <div className="viewport-toolbar">
      <div className="viewport-title-block">
        <div className="viewport-eyebrow">
          {cadMode ? t("app.eyebrowCad") : t("app.eyebrowScene")} /{" "}
          {cadActive ? t("app.eyebrowKernel") : t("app.eyebrowRenderer")}
        </div>
        <div className="viewport-title-row">
          <span className="viewport-title">{title || t("app.titleViewport")}</span>
          <span className="viewport-source">{source}</span>
        </div>
      </div>
      <div className="viewport-actions">
        <button
          type="button"
          className="ghost-button"
          onClick={onUndo}
          disabled={!canUndo}
          title={t("app.undoTitle")}
        >
          <UndoIcon size={13} /> {t("app.undo")}
        </button>
        <button
          type="button"
          className="ghost-button"
          onClick={onRedo}
          disabled={!canRedo}
          title={t("app.redoTitle")}
        >
          <RedoIcon size={13} /> {t("app.redo")}
        </button>
        <select
          className="mode-select"
          value=""
          onChange={(event) => chooseStandardView(event.target.value)}
          aria-label={t("app.standardViewAria")}
          title={t("app.standardViewAria")}
        >
          <option value="">{t("app.standardView")}</option>
          {STANDARD_VIEWS.map((view) => (
            <option key={view} value={view}>
              {t(`view.${view}`)}
            </option>
          ))}
        </select>
        <select
          className="mode-select"
          value={displayMode}
          onChange={(event) => onSelectDisplayMode(event.target.value)}
          aria-label={t("app.displayModeAria")}
        >
          {DISPLAY_MODES.map((item) => (
            <option key={item.id} value={item.id}>
              {displayModeLabel(item.id, t)}
            </option>
          ))}
        </select>
        <button
          type="button"
          className="ghost-button"
          onClick={() => {
            setSectionError("");
            setSectionOpen((prev) => !prev);
          }}
          aria-expanded={sectionOpen}
          title={t("section.toggleHint")}
        >
          {t("section.toggle")}
        </button>
        <button type="button" className="ghost-button" onClick={onResetView}>
          <ResetIcon size={13} /> {t("app.resetView")}
        </button>
      </div>
      {sectionOpen ? (
        <div className="viewport-section-panel" role="region" aria-label={t("section.title")}>
          <div className="viewport-section-row">
            <label className="viewport-section-field">
              <span>{t("section.axis")}</span>
              <select
                className="mode-select"
                value={sectionAxis}
                onChange={(event) => setSectionAxis(event.target.value)}
              >
                <option value="x">X</option>
                <option value="y">Y</option>
                <option value="z">Z</option>
              </select>
            </label>
            <label className="viewport-section-field">
              <span>{t("section.position")}</span>
              <input
                type="number"
                step={0.1}
                value={sectionPosition}
                onChange={(event) => setSectionPosition(event.target.value)}
              />
            </label>
            <button
              type="button"
              className="ghost-button"
              onClick={runSection}
              disabled={sectionBusy || !cadActive}
            >
              {sectionBusy ? t("section.computing") : t("section.compute")}
            </button>
          </div>
          <div className="viewport-section-hint">{t("section.hint")}</div>
          {sectionResult ? (
            <pre className="viewport-section-result">{sectionResult}</pre>
          ) : null}
          {sectionError ? <div className="inline-error">{sectionError}</div> : null}
        </div>
      ) : null}
    </div>
  );
}
