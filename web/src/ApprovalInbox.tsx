import { useI18n } from "./i18n";
import type { TimelineEntry } from "./types";

type ApprovalInboxProps = {
  entries: TimelineEntry[];
  approvalBusyId: number | null;
  onApproval: (approvalId: number, approved: boolean) => void;
};

function ApprovalInbox({ entries, approvalBusyId, onApproval }: ApprovalInboxProps) {
  const { t } = useI18n();
  if (entries.length === 0) {
    return null;
  }
  return (
    <div className="approval-inbox" role="alert">
      <div className="approval-inbox-head">
        <span className="approval-inbox-title">{t("approval.required")}</span>
        <span className="approval-inbox-count">
          {t("approval.pendingCount", { count: entries.length })}
        </span>
      </div>
      {entries.map((entry) => {
        const busy = approvalBusyId === entry.approval_id;
        return (
          <div className="approval-inbox-row" key={entry.approval_id}>
            <div className="approval-inbox-info">
              <span className="approval-inbox-tool">
                {entry.tool || entry.title || t("timeline.toolFallback")}
              </span>
              <span className="approval-inbox-args" title={entry.args}>
                {entry.args || "{}"}
              </span>
            </div>
            <div className="approval-inbox-actions">
              <button
                type="button"
                className="approval-approve"
                disabled={busy}
                onClick={() => onApproval(entry.approval_id, true)}
              >
                {busy ? t("approval.sending") : t("approval.approve")}
              </button>
              <button
                type="button"
                className="approval-reject"
                disabled={busy}
                onClick={() => onApproval(entry.approval_id, false)}
              >
                {t("approval.reject")}
              </button>
            </div>
          </div>
        );
      })}
    </div>
  );
}

export default ApprovalInbox;
