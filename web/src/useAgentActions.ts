import { useCallback } from "react";
import type { Dispatch, SetStateAction } from "react";

import {
  cancelAgentTurn,
  confirmPlan,
  confirmToolCall,
  exportConversationMarkdown,
  newSession,
  rejectPlan,
  retryLastTurn,
  rewindCheckpoint,
  setAgentMode as setAgentModeRequest,
  submitPrompt,
} from "./api";
import type { TranslateFn } from "./i18n";
import type { HarnessSnapshot } from "./types";
import { useInlineConfirm } from "./useInlineConfirm";

type UseAgentActionsParams = {
  applySnapshot: (next: HarnessSnapshot) => void;
  sendingRef: { current: boolean };
  stickToBottomRef: { current: boolean };
  t: TranslateFn;
  stopping: boolean;
  exportBusy: boolean;
  setStopping: Dispatch<SetStateAction<boolean>>;
  setExportBusy: Dispatch<SetStateAction<boolean>>;
  setApprovalBusyId: Dispatch<SetStateAction<number | null>>;
  setPlanBusy: Dispatch<SetStateAction<boolean>>;
  setHarness: Dispatch<SetStateAction<HarnessSnapshot | null>>;
  setSending: Dispatch<SetStateAction<boolean>>;
  setActionError: Dispatch<SetStateAction<string>>;
  setActionNotice: Dispatch<SetStateAction<string>>;
  setPrompt: Dispatch<SetStateAction<string>>;
  refreshStatusNow: () => void;
  refreshAfterNewSession: () => void;
};

export function useAgentActions({
  applySnapshot,
  sendingRef,
  stickToBottomRef,
  t,
  stopping,
  exportBusy,
  setStopping,
  setExportBusy,
  setApprovalBusyId,
  setPlanBusy,
  setHarness,
  setSending,
  setActionError,
  setActionNotice,
  setPrompt,
  refreshStatusNow,
  refreshAfterNewSession,
}: UseAgentActionsParams) {
  const sendPrompt = useCallback(
    (text: string, clearComposer = false) => {
      const trimmed = text.trim();
      if (!trimmed || sendingRef.current) {
        return;
      }
      sendingRef.current = true;
      stickToBottomRef.current = true;
      setSending(true);
      setActionError("");
      setActionNotice("");
      submitPrompt(trimmed)
        .then(() => {
          if (clearComposer) {
            setPrompt("");
          }
        })
        .catch((error) => {
          sendingRef.current = false;
          setSending(false);
          setActionError(String(error));
          console.error("submit_prompt failed", error);
        });
    },
    [sendingRef, setActionError, setActionNotice, setPrompt, setSending, stickToBottomRef],
  );

  const handleRetryTurn = useCallback(() => {
    if (sendingRef.current) {
      return;
    }
    sendingRef.current = true;
    stickToBottomRef.current = true;
    setSending(true);
    setActionError("");
    setActionNotice("");
    retryLastTurn()
      .then((next) => applySnapshot(next))
      .catch((error) => {
        sendingRef.current = false;
        setSending(false);
        setActionError(String(error));
        console.error("retry_last_turn failed", error);
      });
  }, [
    applySnapshot,
    sendingRef,
    setActionError,
    setActionNotice,
    setSending,
    stickToBottomRef,
  ]);

  const handleStop = useCallback(() => {
    if (!sendingRef.current || stopping) {
      return;
    }
    setStopping(true);
    setActionError("");
    cancelAgentTurn().catch((error) => {
      setStopping(false);
      setActionError(String(error));
      console.error("cancel_agent_turn failed", error);
    });
  }, [sendingRef, setActionError, setStopping, stopping]);

  const handleExportConversation = useCallback(() => {
    if (exportBusy) {
      return;
    }
    setExportBusy(true);
    setActionError("");
    setActionNotice("");
    exportConversationMarkdown()
      .then((result) => {
        setActionNotice(
          t("app.exportDone", {
            path: result.relative_path,
            bytes: result.bytes,
          }),
        );
      })
      .catch((error) => {
        setActionError(String(error));
        console.error("export_conversation_markdown failed", error);
      })
      .finally(() => setExportBusy(false));
  }, [exportBusy, setActionError, setActionNotice, setExportBusy, t]);

  const handleNewSession = useCallback(() => {
    if (sendingRef.current) {
      return;
    }
    setActionError("");
    setActionNotice("");
    newSession()
      .then((next) => {
        setHarness(next);
        sendingRef.current = next.busy;
        setSending(next.busy);
        refreshAfterNewSession();
      })
      .catch((error) => {
        setActionError(String(error));
        console.error("new_session failed", error);
      });
  }, [
    refreshAfterNewSession,
    sendingRef,
    setActionError,
    setActionNotice,
    setHarness,
    setSending,
  ]);

  const handleApproval = useCallback(
    (approvalId: number, approved: boolean) => {
      setApprovalBusyId(approvalId);
      setActionError("");
      confirmToolCall(approvalId, approved)
        .then((resolved) => {
          if (!resolved) {
            setActionError(t("app.approvalStale"));
          }
        })
        .catch((error) => {
          setActionError(String(error));
          console.error("confirm_tool_call failed", error);
        })
        .finally(() => {
          setApprovalBusyId((current) => (current === approvalId ? null : current));
        });
    },
    [setActionError, setApprovalBusyId, t],
  );

  const handleModeChange = useCallback(
    (mode: string) => {
      if (sendingRef.current) {
        return;
      }
      setActionError("");
      setAgentModeRequest(mode)
        .then((next) => {
          setHarness(next);
        })
        .catch((error) => {
          setActionError(String(error));
          console.error("set_agent_mode failed", error);
        });
    },
    [sendingRef, setActionError, setHarness],
  );

  const handlePlanConfirm = useCallback(() => {
    if (sendingRef.current) {
      return;
    }
    setPlanBusy(true);
    setActionError("");
    sendingRef.current = true;
    setSending(true);
    confirmPlan()
      .catch((error) => {
        sendingRef.current = false;
        setSending(false);
        setActionError(String(error));
        console.error("confirm_plan failed", error);
      })
      .finally(() => setPlanBusy(false));
  }, [sendingRef, setActionError, setPlanBusy, setSending]);

  const handlePlanReject = useCallback(() => {
    if (sendingRef.current) {
      return;
    }
    setPlanBusy(true);
    setActionError("");
    rejectPlan()
      .then((next) => applySnapshot(next))
      .catch((error) => {
        setActionError(String(error));
        console.error("reject_plan failed", error);
      })
      .finally(() => setPlanBusy(false));
  }, [applySnapshot, sendingRef, setActionError, setPlanBusy]);

  const {
    pending: rewindPending,
    request: requestRewind,
    cancel: cancelRewindConfirm,
  } = useInlineConfirm<string>();

  const executeRewind = useCallback(
    (checkpointId: string) => {
      setActionError("");
      rewindCheckpoint(checkpointId)
        .then((next) => {
          applySnapshot(next);
          refreshStatusNow();
        })
        .catch((error) => {
          setActionError(String(error));
          console.error("rewind_checkpoint failed", error);
        });
    },
    [applySnapshot, refreshStatusNow, setActionError],
  );

  const handleRewindCheckpoint = useCallback(
    (checkpointId: string) => {
      if (sendingRef.current) {
        return;
      }
      requestRewind(checkpointId);
    },
    [requestRewind, sendingRef],
  );

  const confirmRewind = useCallback(() => {
    if (!rewindPending) {
      return;
    }
    const checkpointId = rewindPending;
    cancelRewindConfirm();
    executeRewind(checkpointId);
  }, [cancelRewindConfirm, executeRewind, rewindPending]);

  return {
    sendPrompt,
    handleRetryTurn,
    handleStop,
    handleExportConversation,
    handleNewSession,
    handleApproval,
    handleModeChange,
    handlePlanConfirm,
    handlePlanReject,
    rewindPending,
    handleRewindCheckpoint,
    confirmRewind,
    cancelRewindConfirm,
  };
}
