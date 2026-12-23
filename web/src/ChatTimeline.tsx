import { useMemo, type RefObject } from "react";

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
  onRetryTurn?: () => void;
  onEditRequest?: () => void;
  editAvailable?: boolean;
};

type Turn = {
  key: number;
  head: TimelineEntry[];
  body: TimelineEntry[];
};

function groupTurns(timeline: TimelineEntry[]): Turn[] {
  const turns: Turn[] = [];
  for (const entry of timeline) {
    const isHead = entry.kind === "checkpoint" || entry.kind === "user";
    if (isHead || turns.length === 0) {
      turns.push({ key: entry.id, head: [], body: [] });
    }
    const turn = turns[turns.length - 1];
    if (isHead) {
      turn.head.push(entry);
    } else {
      turn.body.push(entry);
    }
  }
  return turns;
}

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
  onRetryTurn,
  onEditRequest,
  editAvailable,
}: ChatTimelineProps) {
  const { t } = useI18n();
  const turns = useMemo(() => groupTurns(timeline), [timeline]);
  return (
    <div className="chat-scroll" ref={scrollRef}>
      {turns.map((turn) => (
        <section className="turn" key={turn.key}>
          {turn.head.map((entry) => (
            <TimelineEntryView
              key={entry.id}
              entry={entry}
              onApproval={onApproval}
              approvalBusyId={approvalBusyId}
              onPlanConfirm={onPlanConfirm}
              onPlanReject={onPlanReject}
              onRewindCheckpoint={onRewindCheckpoint}
              onRetryTurn={onRetryTurn}
              onEditRequest={onEditRequest}
              editAvailable={editAvailable}
              planBusy={planBusy}
            />
          ))}
          {turn.body.length > 0 ? (
            <div className="turn-log">
              {turn.body.map((entry) => (
                <TimelineEntryView
                  key={entry.id}
                  entry={entry}
                  onApproval={onApproval}
                  approvalBusyId={approvalBusyId}
                  onPlanConfirm={onPlanConfirm}
                  onPlanReject={onPlanReject}
                  onRewindCheckpoint={onRewindCheckpoint}
                  onRetryTurn={onRetryTurn}
                  onEditRequest={onEditRequest}
                  editAvailable={editAvailable}
                  planBusy={planBusy}
                />
              ))}
            </div>
          ) : null}
        </section>
      ))}
      {sending ? (
        <div className="typing-row">
          <span className="typing-dots">
            <span />
            <span />
            <span />
          </span>
          <span className="typing-text">{t("app.typing")}</span>
        </div>
      ) : null}
    </div>
  );
}
