import { useI18n } from "./i18n";
import { DownloadIcon, FolderIcon } from "./Icons";
import type { AgentMode } from "./types";

const AGENT_MODES: AgentMode[] = ["ask", "plan", "build", "inspect"];

type AgentHeaderProps = {
  sessionTitle: string;
  plannerDisplay: string;
  turns: number;
  mode: AgentMode;
  sending: boolean;
  pendingPlan: boolean;
  awaitingApproval: boolean;
  exportBusy: boolean;
  onOpenHistory: () => void;
  onExportConversation: () => void;
  onModeChange: (mode: string) => void;
};

export default function AgentHeader({
  sessionTitle,
  plannerDisplay,
  turns,
  mode,
  sending,
  pendingPlan,
  awaitingApproval,
  exportBusy,
  onOpenHistory,
  onExportConversation,
  onModeChange,
}: AgentHeaderProps) {
  const { t } = useI18n();
  return (
    <div className="agent-header">
      <div className="agent-heading">
        <div className="agent-title">{sessionTitle}</div>
        <div className="agent-sub">
          {t("app.agentMeta", {
            planner: plannerDisplay,
            turns,
          })}
        </div>
      </div>
      <div className="agent-header-actions">
        <button
          type="button"
          className="agent-icon-button"
          onClick={onOpenHistory}
          title={t("app.sessionHistoryTitle")}
          aria-label={t("app.sessionHistory")}
        >
          <FolderIcon size={13} />
        </button>
        <button
          type="button"
          className="agent-icon-button"
          onClick={onExportConversation}
          disabled={exportBusy}
          title={exportBusy ? t("app.exporting") : t("app.exportConversationTitle")}
          aria-label={t("app.exportConversation")}
        >
          <DownloadIcon size={13} />
        </button>
        <select
          className="mode-select agent-mode-select"
          value={mode}
          onChange={(event) => onModeChange(event.target.value)}
          disabled={sending}
          aria-label={t("app.modeAria")}
          title={t(`mode.${mode}Hint` as Parameters<typeof t>[0])}
        >
          {AGENT_MODES.map((mode) => (
            <option key={mode} value={mode} title={t(`mode.${mode}Hint` as Parameters<typeof t>[0])}>
              {t(`mode.${mode}` as Parameters<typeof t>[0])}
            </option>
          ))}
        </select>
        <span
          className={`turn-chip ${
            pendingPlan
              ? "waiting"
              : awaitingApproval
                ? "waiting"
                : sending
                  ? "busy"
                  : ""
          }`}
        >
          {pendingPlan
            ? t("app.statusPlanPending")
            : awaitingApproval
              ? t("app.statusWaiting")
              : sending
                ? t("app.statusRunning")
                : t("app.statusIdle")}
        </span>
      </div>
    </div>
  );
}
