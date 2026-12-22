import type { RefObject } from "react";

import { useI18n } from "./i18n";
import TimelineEntryView from "./TimelineEntryView";
import type { TimelineEntry } from "./types";

type ChatTimelineProps = {
  scrollRef: RefObject<HTMLDivElement | null>;
  timeline: TimelineEntry[];
  sending: boolean;
  approvalBusyId: number | null;
  planBusy: boolean;
  onApproval: (approvalId: number, approved: boolean) => void;
  onPlanConfirm: () => void;
  onPlanReject: () => void;
  onRewindCheckpoint: (checkpointId: string) => void;
};

export default function ChatTimeline({
  scrollRef,
  timeline,
  sending,
  approvalBusyId,
  planBusy,
  onApproval,
  onPlanConfirm,
  onPlanReject,
  onRewindCheckpoint,
}: ChatTimelineProps) {
  const { t } = useI18n();
  return (
    <div className="chat-scroll" ref={scrollRef}>
      {timeline.map((entry) => (
        <TimelineEntryView
          key={entry.id}
          entry={entry}
          onApproval={onApproval}
          approvalBusyId={approvalBusyId}
          onPlanConfirm={onPlanConfirm}
          onPlanReject={onPlanReject}
          onRewindCheckpoint={onRewindCheckpoint}
          planBusy={planBusy}
        />
      ))}
      {sending ? (
        <div className="typing-row">
          <span className="assistant-avatar">
            <span className="typing-dots">
              <span />
              <span />
              <span />
            </span>
          </span>
          <span className="typing-text">{t("app.typing")}</span>
        </div>
      ) : null}
    </div>
  );
}
