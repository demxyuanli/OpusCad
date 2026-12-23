import { useEffect, useState } from "react";

import InlineConfirmBar from "./InlineConfirmBar";
import { useI18n } from "./i18n";
import type { SessionBackupInfo, SessionHistory, SessionSearchHit } from "./types";
import { useInlineConfirm } from "./useInlineConfirm";
import { useModalFocus } from "./useModalFocus";

type SessionHistoryDialogProps = {
  history: SessionHistory | null;
  busy: boolean;
  searchQuery: string;
  searchResults: SessionSearchHit[];
  searchBusy: boolean;
  backups: SessionBackupInfo[];
  sending: boolean;
  errorText?: string;
  notice?: string;
  onClose: () => void;
  onRefresh: () => void;
  onSearch: (query: string) => void;
  onBackup: () => void;
  onRestoreBackup: (file: string) => void;
  onDeleteBackup: (file: string) => void;
  onArchive: () => void;
  onRestore: (id: string) => void;
  onDelete: (id: string) => void;
  onDeleteActive: () => void;
  onClear: () => void;
};

type PendingConfirm =
  | { kind: "delete"; id: string; message: string }
  | { kind: "deleteActive"; message: string }
  | { kind: "clear"; message: string }
  | { kind: "restoreBackup"; file: string; message: string }
  | { kind: "deleteBackup"; file: string; message: string };

function formatTime(ms: number, locale: string): string {
  if (!Number.isFinite(ms) || ms <= 0) {
    return "-";
  }
  try {
    return new Intl.DateTimeFormat(locale === "zh-CN" ? "zh-CN" : "en-US", {
      dateStyle: "short",
      timeStyle: "short",
    }).format(new Date(ms));
  } catch {
    return new Date(ms).toLocaleString();
  }
}

export default function SessionHistoryDialog({
  history,
  busy,
  searchQuery,
  searchResults,
  searchBusy,
  backups,
  sending,
  errorText,
  notice,
  onClose,
  onRefresh,
  onSearch,
  onBackup,
  onRestoreBackup,
  onDeleteBackup,
  onArchive,
  onRestore,
  onDelete,
  onDeleteActive,
  onClear,
}: SessionHistoryDialogProps) {
  const { t, locale } = useI18n();
  const [restoringId, setRestoringId] = useState<string | null>(null);
  const [restoringBackup, setRestoringBackup] = useState<string | null>(null);
  const [query, setQuery] = useState(searchQuery);
  const {
    pending: pendingConfirm,
    request: requestConfirm,
    cancel: cancelConfirm,
  } = useInlineConfirm<PendingConfirm>({ disabled: busy });
  const archived = history?.archived ?? [];
  const searching = query.trim().length > 0;

  useEffect(() => {
    if (query === searchQuery) {
      return;
    }
    const timer = window.setTimeout(() => onSearch(query), 180);
    return () => window.clearTimeout(timer);
  }, [onSearch, query, searchQuery]);

  useEffect(() => {
    if (!busy) {
      setRestoringId(null);
      setRestoringBackup(null);
    }
  }, [busy]);

  useEffect(() => {
    if (!pendingConfirm) {
      return;
    }
    if (pendingConfirm.kind === "delete") {
      if (!archived.some((item) => item.id === pendingConfirm.id)) {
        cancelConfirm();
      }
    } else if (pendingConfirm.kind === "restoreBackup" || pendingConfirm.kind === "deleteBackup") {
      if (!backups.some((item) => item.file === pendingConfirm.file)) {
        cancelConfirm();
      }
    } else if (pendingConfirm.kind === "clear") {
      if (archived.length === 0) {
        cancelConfirm();
      }
    } else if (!history || history.active_prompt_count === 0) {
      cancelConfirm();
    }
  }, [archived, backups, cancelConfirm, history, pendingConfirm]);

  const modalRef = useModalFocus<HTMLDivElement>(() => {
    if (pendingConfirm) {
      cancelConfirm();
    } else {
      onClose();
    }
  });

  const handleRestore = (id: string) => {
    cancelConfirm();
    setRestoringId(id);
    onRestore(id);
  };

  const requestDelete = (id: string, title: string) => {
    if (busy || sending) {
      return;
    }
    requestConfirm({
      kind: "delete",
      id,
      message: t("session.confirmDelete", { title }),
    });
  };

  const activeHasContent = (history?.active_prompt_count ?? 0) > 0;

  const requestDeleteActive = () => {
    if (busy || sending || !activeHasContent) {
      return;
    }
    requestConfirm({
      kind: "deleteActive",
      message: t("session.confirmDeleteActive"),
    });
  };

  const requestClear = () => {
    if (busy || sending || archived.length === 0) {
      return;
    }
    requestConfirm({
      kind: "clear",
      message: t("session.confirmClear", { count: archived.length }),
    });
  };

  const requestRestoreBackup = (file: string) => {
    if (busy || sending) {
      return;
    }
    requestConfirm({
      kind: "restoreBackup",
      file,
      message: t("session.confirmRestoreBackup", { file }),
    });
  };

  const requestDeleteBackup = (file: string) => {
    if (busy || sending) {
      return;
    }
    requestConfirm({
      kind: "deleteBackup",
      file,
      message: t("session.confirmDeleteBackup", { file }),
    });
  };

  const confirmPending = () => {
    const pending = pendingConfirm;
    cancelConfirm();
    if (!pending) {
      return;
    }
    if (pending.kind === "delete") {
      onDelete(pending.id);
    } else if (pending.kind === "deleteActive") {
      onDeleteActive();
    } else if (pending.kind === "clear") {
      onClear();
    } else if (pending.kind === "restoreBackup") {
      setRestoringBackup(pending.file);
      onRestoreBackup(pending.file);
    } else {
      onDeleteBackup(pending.file);
    }
  };

  return (
    <div
      className="modal-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) {
          if (pendingConfirm) {
            cancelConfirm();
          } else {
            onClose();
          }
        }
      }}
    >
      <div
        ref={modalRef}
        className="session-modal"
        role="dialog"
        aria-modal="true"
        aria-label={t("session.title")}
        tabIndex={-1}
      >
        <div className="provider-modal-head">
          <div>
            <div className="provider-modal-title">{t("session.title")}</div>
            <div className="provider-modal-sub">{t("session.sub")}</div>
          </div>
          <button type="button" className="ghost-button" onClick={onClose}>
            {t("session.close")}
          </button>
        </div>

        {errorText ? (
          <div className="agent-error" role="alert">
            {errorText}
          </div>
        ) : null}
        {notice ? (
          <div className="context-banner notice" role="status">
            {notice}
          </div>
        ) : null}

        <div className="session-active-row">
          <div className="session-row-main">
            <div className="session-label">{t("session.active")}</div>
            <div className="session-row-title">{history?.active_title ?? "-"}</div>
            <div className="session-meta">
              {t("session.activeMeta", {
                mode: history?.active_mode ?? "-",
                turns: history?.active_prompt_count ?? 0,
                entries: history?.active_timeline_len ?? 0,
              })}
            </div>
          </div>
          <div className="session-actions">
            <button type="button" className="preset-chip" onClick={onRefresh} disabled={busy}>
              {t("session.refresh")}
            </button>
            <button
              type="button"
              className="preset-chip"
              onClick={onArchive}
              disabled={busy || sending || !history || history.active_prompt_count === 0}
            >
              {busy ? t("session.archiving") : t("session.archiveCurrent")}
            </button>
            <button
              type="button"
              className="preset-chip session-backup-button"
              onClick={onBackup}
              disabled={busy || sending}
            >
              {t("session.backup")}
            </button>
            <button
              type="button"
              className="preset-chip session-danger session-delete-active-button"
              onClick={requestDeleteActive}
              disabled={busy || sending || !activeHasContent}
            >
              {t("session.deleteActive")}
            </button>
          </div>
        </div>

        <div className="session-search">
          <input
            type="search"
            className="session-search-input"
            value={query}
            placeholder={t("session.searchPlaceholder")}
            aria-label={t("session.searchPlaceholder")}
            onChange={(event) => setQuery(event.target.value)}
            disabled={busy}
          />
          {searching && !searchBusy ? (
            <span className="session-count">{searchResults.length}</span>
          ) : null}
        </div>

        <div className="session-list-head">
          <span>{searching ? t("session.searchResults") : t("session.archived")}</span>
          <span className="session-count">{searching ? searchResults.length : archived.length}</span>
          {!searching ? (
            <button
              type="button"
              className="preset-chip session-danger session-clear-button"
              onClick={requestClear}
              disabled={busy || sending || archived.length === 0}
            >
              {t("session.clearAll")}
            </button>
          ) : null}
        </div>

        <div className="session-list">
          {searching ? (
            searchBusy ? (
              <div className="session-empty">{t("session.searching")}</div>
            ) : searchResults.length === 0 ? (
              <div className="session-empty">{t("session.searchEmpty")}</div>
            ) : (
              searchResults.map((item) => (
                <div className="session-row session-search-row" key={item.id}>
                  <div className="session-row-main">
                    <div className="session-row-title" title={item.id}>
                      {item.title}
                      <span
                        className={
                          item.archived
                            ? "session-badge"
                            : "session-badge session-badge-active"
                        }
                      >
                        {item.archived ? t("session.archivedBadge") : t("session.activeBadge")}
                      </span>
                    </div>
                    <div className="session-meta">
                      {t("session.searchHitMeta", {
                        mode: item.mode,
                        turns: item.prompt_count,
                        messages: item.message_count,
                      })}{" "}
                      / {t("session.updated", { time: formatTime(item.updated_ms, locale) })}
                    </div>
                    {item.snippet ? <div className="session-snippet">{item.snippet}</div> : null}
                  </div>
                  {item.archived ? (
                    <div className="session-actions">
                      <button
                        type="button"
                        className="preset-chip"
                        onClick={() => handleRestore(item.id)}
                        disabled={busy || sending}
                      >
                        {restoringId === item.id
                          ? t("session.restoring")
                          : t("session.restore")}
                      </button>
                      <button
                        type="button"
                        className="preset-chip session-danger session-delete-button"
                        onClick={() => requestDelete(item.id, item.title)}
                        disabled={busy || sending}
                      >
                        {t("session.delete")}
                      </button>
                    </div>
                  ) : null}
                </div>
              ))
            )
          ) : archived.length === 0 ? (
            <div className="session-empty">{t("session.empty")}</div>
          ) : (
            archived.map((item) => (
              <div className="session-row" key={item.id}>
                <div className="session-row-main">
                  <div className="session-row-title" title={item.id}>
                    {item.title}
                  </div>
                  <div className="session-meta">
                    {t("session.meta", {
                      mode: item.mode,
                      turns: item.prompt_count,
                      messages: item.message_count,
                      checkpoints: item.checkpoint_count,
                    })}{" "}
                    / {t("session.updated", { time: formatTime(item.updated_ms, locale) })}
                  </div>
                </div>
                <div className="session-actions">
                  <button
                    type="button"
                    className="preset-chip"
                    onClick={() => handleRestore(item.id)}
                    disabled={busy || sending}
                  >
                    {restoringId === item.id ? t("session.restoring") : t("session.restore")}
                  </button>
                  <button
                    type="button"
                    className="preset-chip session-danger session-delete-button"
                    onClick={() => requestDelete(item.id, item.title)}
                    disabled={busy || sending}
                  >
                    {t("session.delete")}
                  </button>
                </div>
              </div>
            ))
          )}
        </div>

        <div className="session-list-head">
          <span>{t("session.backups")}</span>
          <span className="session-count">{backups.length}</span>
        </div>

        <div className="session-list session-backup-list">
          {backups.length === 0 ? (
            <div className="session-empty">{t("session.backupsEmpty")}</div>
          ) : (
            backups.map((item) => (
              <div className="session-row session-backup-row" key={item.file}>
                <div className="session-row-main">
                  <div className="session-row-title" title={item.path}>
                    {item.file}
                    <span
                      className={
                        item.valid
                          ? "session-badge session-badge-active"
                          : "session-badge session-badge-error"
                      }
                    >
                      {item.valid ? t("session.backupValid") : t("session.backupInvalid")}
                    </span>
                  </div>
                  <div className="session-meta">
                    {item.valid
                      ? t("session.backupMeta", {
                          sessions: item.sessions,
                          archived: item.archived,
                          checkpoints: item.checkpoints,
                          bytes: item.bytes,
                        })
                      : item.error ?? t("session.backupInvalid")}
                    {" / "}
                    {t("session.updated", { time: formatTime(item.modified_ms, locale) })}
                  </div>
                </div>
                <div className="session-actions">
                  <button
                    type="button"
                    className="preset-chip session-restore-backup-button"
                    onClick={() => requestRestoreBackup(item.file)}
                    disabled={busy || sending || !item.valid}
                  >
                    {restoringBackup === item.file
                      ? t("session.restoring")
                      : t("session.restoreBackup")}
                  </button>
                  <button
                    type="button"
                    className="preset-chip session-danger session-delete-backup-button"
                    onClick={() => requestDeleteBackup(item.file)}
                    disabled={busy || sending}
                  >
                    {t("session.delete")}
                  </button>
                </div>
              </div>
            ))
          )}
        </div>

        {pendingConfirm ? (
          <InlineConfirmBar
            title={t("confirm.title")}
            message={pendingConfirm.message}
            cancelLabel={t("confirm.cancel")}
            confirmLabel={
              pendingConfirm.kind === "clear"
                ? t("confirm.clear")
                : pendingConfirm.kind === "restoreBackup"
                  ? t("session.confirmRestoreAction")
                  : t("confirm.delete")
            }
            disabled={busy || sending}
            onCancel={cancelConfirm}
            onConfirm={confirmPending}
            className="session-confirm"
            textClassName="session-confirm-text"
            actionsClassName="session-actions"
            cancelClassName="preset-chip session-confirm-cancel"
            confirmClassName="preset-chip session-danger session-confirm-action"
          />
        ) : null}

        {history?.directory ? <div className="session-dir">{history.directory}</div> : null}
      </div>
    </div>
  );
}
