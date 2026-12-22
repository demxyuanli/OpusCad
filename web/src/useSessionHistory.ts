import { useCallback, useRef, useState } from "react";

import {
  archiveCurrentSession,
  backupSessionDatabase,
  clearArchivedSessions,
  deleteActiveSession,
  deleteArchivedSession,
  deleteSessionBackup,
  listSessionBackups,
  listSessionHistory,
  restoreArchivedSession,
  restoreSessionBackup,
  searchSessionHistory,
} from "./api";
import type { TranslateFn } from "./i18n";
import type {
  HarnessSnapshot,
  SessionBackupInfo,
  SessionHistory,
  SessionSearchHit,
} from "./types";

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
  const [searchQuery, setSearchQuery] = useState("");
  const [searchResults, setSearchResults] = useState<SessionSearchHit[]>([]);
  const [searchBusy, setSearchBusy] = useState(false);
  const [backups, setBackups] = useState<SessionBackupInfo[]>([]);
  const searchSeq = useRef(0);
  const searchQueryRef = useRef("");

  const close = useCallback(() => setHistoryOpen(false), []);

  const refreshBackups = useCallback(() => {
    listSessionBackups()
      .then((next) => setBackups(next))
      .catch((error) => console.error("list_session_backups failed", error));
  }, []);

  const refreshSearch = useCallback(() => {
    const query = searchQueryRef.current.trim();
    if (!query) {
      return;
    }
    searchSessionHistory(query)
      .then((next) => setSearchResults(next))
      .catch((error) => console.error("search_session_history failed", error));
  }, []);

  const search = useCallback((query: string) => {
    const trimmed = query.trim();
    searchQueryRef.current = query;
    setSearchQuery(query);
    searchSeq.current += 1;
    const seq = searchSeq.current;
    if (!trimmed) {
      setSearchResults([]);
      setSearchBusy(false);
      return;
    }
    setSearchBusy(true);
    searchSessionHistory(trimmed)
      .then((next) => {
        if (searchSeq.current === seq) {
          setSearchResults(next);
        }
      })
      .catch((error) => {
        console.error("search_session_history failed", error);
        if (searchSeq.current === seq) {
          setSearchResults([]);
        }
      })
      .finally(() => {
        if (searchSeq.current === seq) {
          setSearchBusy(false);
        }
      });
  }, []);

  const load = useCallback(() => {
    setHistoryBusy(true);
    listSessionHistory()
      .then((next) => setSessionHistory(next))
      .catch((error) => {
        onError(String(error));
        console.error("list_session_history failed", error);
      })
      .finally(() => setHistoryBusy(false));
    refreshBackups();
  }, [onError, refreshBackups]);

  const refreshAfterNewSession = useCallback(() => {
    listSessionHistory()
      .then((next) => setSessionHistory(next))
      .catch((error) => console.error("list_session_history failed", error));
  }, []);

  const open = useCallback(() => {
    onError("");
    onNotice("");
    searchSeq.current += 1;
    searchQueryRef.current = "";
    setSearchQuery("");
    setSearchResults([]);
    setSearchBusy(false);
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
        refreshSearch();
        onNotice(t("session.archivedNotice", { directory: next.directory }));
      })
      .catch((error) => {
        onError(String(error));
        console.error("archive_current_session failed", error);
      })
      .finally(() => setHistoryBusy(false));
  }, [historyBusy, onError, onNotice, refreshSearch, sendingRef, t]);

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
          refreshSearch();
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
    [applySnapshot, historyBusy, onError, onNotice, onRestored, refreshSearch, sendingRef, t],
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
          refreshSearch();
          onNotice(t("session.deletedNotice"));
        })
        .catch((error) => {
          onError(String(error));
          console.error("delete_archived_session failed", error);
        })
        .finally(() => setHistoryBusy(false));
    },
    [historyBusy, onError, onNotice, refreshSearch, sendingRef, t],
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
        refreshSearch();
        onNotice(t("session.clearedNotice", { count }));
      })
      .catch((error) => {
        onError(String(error));
        console.error("clear_archived_sessions failed", error);
      })
      .finally(() => setHistoryBusy(false));
  }, [historyBusy, onError, onNotice, refreshSearch, sendingRef, sessionHistory, t]);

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
        refreshSearch();
        listSessionHistory()
          .then((refreshed) => setSessionHistory(refreshed))
          .catch((error) => console.error("list_session_history failed", error));
      })
      .catch((error) => {
        onError(String(error));
        console.error("delete_active_session failed", error);
      })
      .finally(() => setHistoryBusy(false));
  }, [applySnapshot, historyBusy, onError, onNotice, onRestored, refreshSearch, sendingRef, t]);

  const backup = useCallback(() => {
    if (sendingRef.current || historyBusy) {
      return;
    }
    setHistoryBusy(true);
    onError("");
    onNotice("");
    backupSessionDatabase()
      .then((info) => {
        refreshBackups();
        onNotice(
          t("session.backupNotice", {
            file: info.relative_path,
            bytes: info.bytes,
            sessions: info.sessions,
            checkpoints: info.checkpoints,
          }),
        );
      })
      .catch((error) => {
        onError(String(error));
        console.error("backup_session_database failed", error);
      })
      .finally(() => setHistoryBusy(false));
  }, [historyBusy, onError, onNotice, refreshBackups, sendingRef, t]);

  const restoreBackup = useCallback(
    (file: string) => {
      if (sendingRef.current || historyBusy) {
        return;
      }
      setHistoryBusy(true);
      onError("");
      onNotice("");
      restoreSessionBackup(file)
        .then((result) => {
          applySnapshot(result.snapshot);
          onRestored?.();
          onNotice(
            t("session.restoreBackupNotice", {
              file: result.backup_file,
              safety: result.safety_file ?? "-",
              sessions: result.sessions,
              archived: result.archived,
              checkpoints: result.checkpoints,
            }),
          );
          refreshSearch();
          listSessionHistory()
            .then((refreshed) => setSessionHistory(refreshed))
            .catch((error) => console.error("list_session_history failed", error));
          refreshBackups();
        })
        .catch((error) => {
          onError(String(error));
          console.error("restore_session_backup failed", error);
        })
        .finally(() => setHistoryBusy(false));
    },
    [applySnapshot, historyBusy, onError, onNotice, onRestored, refreshBackups, refreshSearch, sendingRef, t],
  );

  const removeBackup = useCallback(
    (file: string) => {
      if (sendingRef.current || historyBusy) {
        return;
      }
      setHistoryBusy(true);
      onError("");
      onNotice("");
      deleteSessionBackup(file)
        .then((next) => {
          setBackups(next);
          onNotice(t("session.backupDeletedNotice", { file }));
        })
        .catch((error) => {
          onError(String(error));
          console.error("delete_session_backup failed", error);
        })
        .finally(() => setHistoryBusy(false));
    },
    [historyBusy, onError, onNotice, sendingRef, t],
  );

  return {
    historyOpen,
    close,
    historyBusy,
    sessionHistory,
    searchQuery,
    searchResults,
    searchBusy,
    search,
    backups,
    backup,
    restoreBackup,
    removeBackup,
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
