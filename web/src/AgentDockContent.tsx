import type { FormEvent, KeyboardEvent, RefObject } from "react";

import AgentComposer from "./AgentComposer";
import AgentHeader from "./AgentHeader";
import ApprovalInbox from "./ApprovalInbox";
import ChatTimeline from "./ChatTimeline";
import { useI18n } from "./i18n";
import InlineConfirmBar from "./InlineConfirmBar";
import type {
  AgentMode,
  EgressManifest,
  SelectionTarget,
  TimelineEntry,
} from "./types";

type AgentDockContentProps = {
  sessionTitle: string;
  plannerDisplay: string;
  turns: number;
  mode: AgentMode;
  sending: boolean;
  stopping: boolean;
  pendingPlan: boolean;
  awaitingApproval: boolean;
  exportBusy: boolean;
  chatScrollRef: RefObject<HTMLDivElement | null>;
  timeline: TimelineEntry[];
  editAvailable: boolean;
  approvalBusyId: number | null;
  planBusy: boolean;
  pendingApprovals: TimelineEntry[];
  rewindPending: string | null;
  prompt: string;
  activeCheckpoint: string;
  selectionTarget: SelectionTarget | null;
  showFoot: boolean;
  egressManifest: EgressManifest | null;
  onOpenHistory: () => void;
  onExportConversation: () => void;
  onModeChange: (mode: string) => void;
  onApproval: (approvalId: number, approved: boolean) => void;
  onPlanConfirm: () => void;
  onPlanReject: () => void;
  onRewindCheckpoint: (checkpointId: string) => void;
  onRetryTurn: () => void;
  onEditRequest: () => void;
  onCancelRewind: () => void;
  onConfirmRewind: () => void;
  onPromptChange: (value: string) => void;
  onSubmit: (event: FormEvent<HTMLFormElement>) => void;
  onStop: () => void;
  onClearSelection: () => void;
  onKeyDown: (event: KeyboardEvent<HTMLTextAreaElement>) => void;
};

export default function AgentDockContent({
  sessionTitle,
  plannerDisplay,
  turns,
  mode,
  sending,
  stopping,
  pendingPlan,
  awaitingApproval,
  exportBusy,
  chatScrollRef,
  timeline,
  editAvailable,
  approvalBusyId,
  planBusy,
  pendingApprovals,
  rewindPending,
  prompt,
  activeCheckpoint,
  selectionTarget,
  showFoot,
  egressManifest,
  onOpenHistory,
  onExportConversation,
  onModeChange,
  onApproval,
  onPlanConfirm,
  onPlanReject,
  onRewindCheckpoint,
  onRetryTurn,
  onEditRequest,
  onCancelRewind,
  onConfirmRewind,
  onPromptChange,
  onSubmit,
  onStop,
  onClearSelection,
  onKeyDown,
}: AgentDockContentProps) {
  const { t } = useI18n();

  return (
    <>
      <AgentHeader
        sessionTitle={sessionTitle}
        plannerDisplay={plannerDisplay}
        turns={turns}
        mode={mode}
        sending={sending}
        pendingPlan={pendingPlan}
        awaitingApproval={awaitingApproval}
        exportBusy={exportBusy}
        onOpenHistory={onOpenHistory}
        onExportConversation={onExportConversation}
        onModeChange={onModeChange}
      />

      <ChatTimeline
        scrollRef={chatScrollRef}
        timeline={timeline}
        sending={sending}
        approvalBusyId={approvalBusyId}
        planBusy={planBusy}
        onApproval={onApproval}
        onPlanConfirm={onPlanConfirm}
        onPlanReject={onPlanReject}
        onRewindCheckpoint={onRewindCheckpoint}
        onRetryTurn={onRetryTurn}
        onEditRequest={onEditRequest}
        editAvailable={editAvailable}
      />

      {rewindPending ? (
        <InlineConfirmBar
          className="rewind-confirm"
          title={t("rewind.confirmTitle")}
          message={t("rewind.confirmBody", { id: rewindPending })}
          cancelLabel={t("rewind.confirmCancel")}
          confirmLabel={t("rewind.confirmOk")}
          onCancel={onCancelRewind}
          onConfirm={onConfirmRewind}
        />
      ) : null}
      <ApprovalInbox
        entries={pendingApprovals}
        approvalBusyId={approvalBusyId}
        onApproval={onApproval}
      />

      <AgentComposer
        prompt={prompt}
        sending={sending}
        stopping={stopping}
        activeCheckpoint={activeCheckpoint}
        selectionTarget={selectionTarget}
        showFoot={showFoot}
        egressManifest={egressManifest}
        onPromptChange={onPromptChange}
        onSubmit={onSubmit}
        onStop={onStop}
        onClearSelection={onClearSelection}
        onKeyDown={onKeyDown}
      />
    </>
  );
}
