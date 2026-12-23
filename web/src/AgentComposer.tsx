import type { FormEvent, KeyboardEvent } from "react";

import { useI18n } from "./i18n";
import { SendIcon, StopIcon } from "./Icons";
import type { EgressManifest, SelectionTarget } from "./types";

type AgentComposerProps = {
  prompt: string;
  sending: boolean;
  stopping: boolean;
  activeCheckpoint: string;
  selectionTarget: SelectionTarget | null;
  showFoot: boolean;
  egressManifest: EgressManifest | null;
  onPromptChange: (value: string) => void;
  onSubmit: (event: FormEvent<HTMLFormElement>) => void;
  onStop: () => void;
  onClearSelection: () => void;
  onKeyDown: (event: KeyboardEvent<HTMLTextAreaElement>) => void;
};

export default function AgentComposer({
  prompt,
  sending,
  stopping,
  activeCheckpoint,
  selectionTarget,
  showFoot,
  egressManifest,
  onPromptChange,
  onSubmit,
  onStop,
  onClearSelection,
  onKeyDown,
}: AgentComposerProps) {
  const { t } = useI18n();
  const selectionPoint = selectionTarget
    ? selectionTarget.point.map((value) => value.toFixed(2)).join(", ")
    : "";
  return (
    <>
      <form className="composer" onSubmit={onSubmit}>
        <textarea
          className="composer-input"
          rows={3}
          value={prompt}
          onChange={(event) => onPromptChange(event.target.value)}
          onKeyDown={onKeyDown}
          placeholder={t("app.composerPlaceholder")}
          spellCheck={false}
        />
        <div className="composer-bar">
          <div className="composer-hints">
            {selectionTarget ? (
              <span
                className="selection-chip"
                title={`${selectionTarget.selection_id} (${selectionTarget.document_id}@${selectionTarget.revision_id})`}
                data-selection-id={selectionTarget.selection_id}
              >
                <span className="selection-chip-label">
                  {t("selection.chip", {
                    id: selectionTarget.face_id,
                    point: selectionPoint,
                  })}
                </span>
                <button
                  type="button"
                  className="selection-chip-clear"
                  onClick={onClearSelection}
                  aria-label={t("selection.clear")}
                  title={t("selection.clear")}
                >
                  &times;
                </button>
              </span>
            ) : null}
            {activeCheckpoint ? (
              <span className="checkpoint-chip" title={t("timeline.checkpointActive", { id: activeCheckpoint })}>
                {activeCheckpoint}
              </span>
            ) : null}
            <span className="composer-hint">
              {t("composer.geometry")} · {t("composer.viewport")} · {t("composer.loop")}
            </span>
          </div>
          {sending ? (
            <button
              type="button"
              className="send-button stop-button"
              onClick={onStop}
              disabled={stopping}
              title={stopping ? t("app.stopping") : t("app.stopTitle")}
              aria-label={t("app.stopTitle")}
            >
              {stopping ? <span className="stop-spinner" aria-hidden="true" /> : <StopIcon size={14} />}
            </button>
          ) : (
            <button
              type="submit"
              className="send-button"
              disabled={!prompt.trim()}
              title={t("app.sendTitle")}
            >
              <SendIcon size={15} />
            </button>
          )}
        </div>
      </form>
      {egressManifest ? (
        <details className="egress-disclosure">
          <summary>
            {egressManifest.network
              ? t("egress.summaryNetwork", { count: egressManifest.total_items })
              : t("egress.summaryLocal")}
          </summary>
          <div className="egress-body">
            <div className="egress-endpoint">
              {egressManifest.network
                ? `${egressManifest.provider_mode} -> ${egressManifest.endpoint}`
                : t("egress.localOffline")}
            </div>
            <ul className="egress-list">
              {egressManifest.sections.map((section) => (
                <li key={section.id} className={section.included ? "is-in" : "is-out"}>
                  <span>{section.label}</span>
                  <span className="egress-state">
                    {section.included
                      ? t("egress.includedCount", { count: section.item_count })
                      : t("egress.excluded")}
                  </span>
                </li>
              ))}
            </ul>
            <div className="egress-rules">
              {t("egress.redactionRules", {
                rules: egressManifest.redaction_rules.join(", "),
              })}
            </div>
          </div>
        </details>
      ) : null}
      {showFoot ? <div className="agent-foot">{t("app.foot")}</div> : null}
    </>
  );
}
