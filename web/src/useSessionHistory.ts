import { useCallback, useState } from "react";

import {
  archiveCurrentSession,
  clearArchivedSessions,
  deleteActiveSession,
  deleteArchivedSession,
  listSessionHistory,
  restoreArchivedSession,
} from "./api";
import type { TranslateFn } from "./i18n";
import type { HarnessSnapshot, SessionHistory } from "./types";

type UseSessionHistoryParams = {
  applySnapshot: (next: HarnessSnapshot) => void;
  sendingRef: { current: boolean };
  t: TranslateFn;
  onRestored?: () => void;
  onError: (message: string) => void;
  onNotice: (message: string) => void;
};

export function useSessionHistory({
  applySnapshot,
  sendingRef,
  t,
  onRestored,
  onError,
  onNotice,
}: UseSessionHistoryParams) {
  const [historyOpen, setHistoryOpen] = useState(false);
  const [historyBusy, setHistoryBusy] = useState(false);
  const [sessionHistory, setSessionHistory] = useState<SessionHistory | null>(null);

  const close = useCallback(() => setHistoryOpen(false), []);

  const load = useCallback(() => {
    setHistoryBusy(true);
    listSessionHistory()
      .then((next) => setSessionHistory(next))
      .catch((error) => {
        onError(String(error));
        console.error("list_session_history failed", error);
      })
      .finally(() => setHistoryBusy(false));
  }, [onError]);

  const refreshAfterNewSession = useCallback(() => {
    listSessionHistory()
      .then((next) => setSessionHistory(next))
      .catch((error) => console.error("list_session_history failed", error));
  }, []);

  const open = useCallback(() => {
    onError("");
    onNotice("");
    setHistoryOpen(true);
    load();
  }, [load, onError, onNotice]);

  const archive = useCallback(() => {
    if (sendingRef.current || historyBusy) {
      return;
    }
    setHistoryBusy(true);
    onError("");
    onNotice("");
    archiveCurrentSession()
      .then((next) => {
        setSessionHistory(next);
        onNotice(t("session.archivedNotice", { directory: next.directory }));
      })
      .catch((error) => {
        onError(String(error));
        console.error("archive_current_session failed", error);
      })
      .finally(() => setHistoryBusy(false));
  }, [historyBusy, onError, onNotice, sendingRef, t]);

  const restore = useCallback(
    (id: string) => {
      if (sendingRef.current || historyBusy) {
        return;
      }
      setHistoryBusy(true);
      onError("");
      onNotice("");
      restoreArchivedSession(id)
        .then((next) => {
          applySnapshot(next);
          onRestored?.();
          onNotice(t("session.restoredNotice"));
          listSessionHistory()
            .then((refreshed) => setSessionHistory(refreshed))
            .catch((error) => console.error("list_session_history failed", error));
        })
        .catch((error) => {
          onError(String(error));
          console.error("restore_archived_session failed", error);
        })
        .finally(() => setHistoryBusy(false));
    },
    [applySnapshot, historyBusy, onError, onNotice, onRestored, sendingRef, t],
  );

  const remove = useCallback(
    (id: string) => {
      if (sendingRef.current || historyBusy) {
        return;
      }
      setHistoryBusy(true);
      onError("");
      onNotice("");
      deleteArchivedSession(id)
        .then((next) => {
          setSessionHistory(next);
          onNotice(t("session.deletedNotice"));
        })
        .catch((error) => {
          onError(String(error));
          console.error("delete_archived_session failed", error);
        })
        .finally(() => setHistoryBusy(false));
    },
    [historyBusy, onError, onNotice, sendingRef, t],
  );

  const clear = useCallback(() => {
    if (sendingRef.current || historyBusy) {
      return;
    }
    const count = sessionHistory?.archived.length ?? 0;
    if (count === 0) {
      return;
    }
    setHistoryBusy(true);
    onError("");
    onNotice("");
    clearArchivedSessions()
      .then((next) => {
        setSessionHistory(next);
        onNotice(t("session.clearedNotice", { count }));
      })
      .catch((error) => {
        onError(String(error));
        console.error("clear_archived_sessions failed", error);
      })
      .finally(() => setHistoryBusy(false));
  }, [historyBusy, onError, onNotice, sendingRef, sessionHistory, t]);

  const removeActive = useCallback(() => {
    if (sendingRef.current || historyBusy) {
      return;
    }
    setHistoryBusy(true);
    onError("");
    onNotice("");
    deleteActiveSession()
      .then((next) => {
        applySnapshot(next);
        onRestored?.();
        onNotice(t("session.activeDeletedNotice"));
        listSessionHistory()
          .then((refreshed) => setSessionHistory(refreshed))
          .catch((error) => console.error("list_session_history failed", error));
      })
      .catch((error) => {
        onError(String(error));
        console.error("delete_active_session failed", error);
      })
      .finally(() => setHistoryBusy(false));
  }, [applySnapshot, historyBusy, onError, onNotice, onRestored, sendingRef, t]);

  return {
    historyOpen,
    close,
    historyBusy,
    sessionHistory,
    load,
    refreshAfterNewSession,
    open,
    archive,
    restore,
    remove,
    removeActive,
    clear,
  };
}
