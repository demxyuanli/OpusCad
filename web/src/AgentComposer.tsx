import type { FormEvent, KeyboardEvent } from "react";

import { useI18n } from "./i18n";
import { SendIcon } from "./Icons";

type AgentComposerProps = {
  prompt: string;
  sending: boolean;
  activeCheckpoint: string;
  onPromptChange: (value: string) => void;
  onSubmit: (event: FormEvent<HTMLFormElement>) => void;
  onKeyDown: (event: KeyboardEvent<HTMLTextAreaElement>) => void;
};

export default function AgentComposer({
  prompt,
  sending,
  activeCheckpoint,
  onPromptChange,
  onSubmit,
  onKeyDown,
}: AgentComposerProps) {
  const { t } = useI18n();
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
            <span className="composer-chip">{t("composer.geometry")}</span>
            <span className="composer-chip">{t("composer.viewport")}</span>
            <span className="composer-chip">{t("composer.loop")}</span>
          </div>
          <button
            type="submit"
            className="send-button"
            disabled={sending || !prompt.trim()}
            title={t("app.sendTitle")}
          >
            <SendIcon size={15} />
          </button>
        </div>
      </form>
      {activeCheckpoint ? (
        <div className="agent-checkpoint">
          <span className="checkpoint-chip">{activeCheckpoint}</span>
          <span>{t("timeline.checkpointActive", { id: activeCheckpoint })}</span>
        </div>
      ) : null}
      <div className="agent-foot">{t("app.foot")}</div>
    </>
  );
}
