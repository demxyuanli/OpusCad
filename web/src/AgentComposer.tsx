import type { FormEvent, KeyboardEvent } from "react";

import { useI18n } from "./i18n";
import { SendIcon } from "./Icons";

type AgentComposerProps = {
  prompt: string;
  sending: boolean;
  activeCheckpoint: string;
  showFoot: boolean;
  onPromptChange: (value: string) => void;
  onSubmit: (event: FormEvent<HTMLFormElement>) => void;
  onKeyDown: (event: KeyboardEvent<HTMLTextAreaElement>) => void;
};

export default function AgentComposer({
  prompt,
  sending,
  activeCheckpoint,
  showFoot,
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
            {activeCheckpoint ? (
              <span className="checkpoint-chip" title={t("timeline.checkpointActive", { id: activeCheckpoint })}>
                {activeCheckpoint}
              </span>
            ) : null}
            <span className="composer-hint">
              {t("composer.geometry")} · {t("composer.viewport")} · {t("composer.loop")}
            </span>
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
      {showFoot ? <div className="agent-foot">{t("app.foot")}</div> : null}
    </>
  );
}
