import { useI18n } from "./i18n";
import { RedoIcon, ResetIcon, UndoIcon } from "./Icons";
import { displayModeLabel } from "./labels";
import { DISPLAY_MODES } from "./types";

type ViewportToolbarProps = {
  cadMode: boolean;
  cadActive: boolean;
  title: string;
  source: string;
  displayMode: string;
  canUndo: boolean;
  canRedo: boolean;
  sending: boolean;
  onUndo: () => void;
  onRedo: () => void;
  onSelectDisplayMode: (mode: string) => void;
  onResetView: () => void;
};

export default function ViewportToolbar({
  cadMode,
  cadActive,
  title,
  source,
  displayMode,
  canUndo,
  canRedo,
  sending,
  onUndo,
  onRedo,
  onSelectDisplayMode,
  onResetView,
}: ViewportToolbarProps) {
  const { t } = useI18n();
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
          disabled={sending || !canUndo}
          title={t("app.undoTitle")}
        >
          <UndoIcon size={13} /> {t("app.undo")}
        </button>
        <button
          type="button"
          className="ghost-button"
          onClick={onRedo}
          disabled={sending || !canRedo}
          title={t("app.redoTitle")}
        >
          <RedoIcon size={13} /> {t("app.redo")}
        </button>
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
        <button type="button" className="ghost-button" onClick={onResetView}>
          <ResetIcon size={13} /> {t("app.resetView")}
        </button>
      </div>
    </div>
  );
}
