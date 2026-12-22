import { useEffect, useState } from "react";

import InlineConfirmBar from "./InlineConfirmBar";
import { useI18n } from "./i18n";
import type { SessionHistory } from "./types";
import { useInlineConfirm } from "./useInlineConfirm";

type SessionHistoryDialogProps = {
  history: SessionHistory | null;
  busy: boolean;
  sending: boolean;
  onClose: () => void;
  onRefresh: () => void;
  onArchive: () => void;
  onRestore: (id: string) => void;
  onDelete: (id: string) => void;
  onDeleteActive: () => void;
  onClear: () => void;
};

type PendingConfirm =
  | { kind: "delete"; id: string; message: string }
  | { kind: "deleteActive"; message: string }
  | { kind: "clear"; message: string };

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
  sending,
  onClose,
  onRefresh,
  onArchive,
  onRestore,
  onDelete,
  onDeleteActive,
  onClear,
}: SessionHistoryDialogProps) {
  const { t, locale } = useI18n();
  const [restoringId, setRestoringId] = useState<string | null>(null);
  const {
    pending: pendingConfirm,
    request: requestConfirm,
    cancel: cancelConfirm,
  } = useInlineConfirm<PendingConfirm>({ disabled: busy });
  const archived = history?.archived ?? [];

  useEffect(() => {
    if (!busy) {
      setRestoringId(null);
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
    } else if (pendingConfirm.kind === "clear") {
      if (archived.length === 0) {
        cancelConfirm();
      }
    } else if (
      !history ||
      (history.active_prompt_count === 0 && history.active_timeline_len === 0)
    ) {
      cancelConfirm();
    }
  }, [archived, cancelConfirm, history, pendingConfirm]);

  useEffect(() => {
    const handleKeyDown = (event: globalThis.KeyboardEvent) => {
      if (event.key !== "Escape" || pendingConfirm) {
        return;
      }
      onClose();
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [onClose, pendingConfirm]);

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

  const activeHasContent =
    (history?.active_prompt_count ?? 0) > 0 || (history?.active_timeline_len ?? 0) > 0;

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
    } else {
      onClear();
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
        className="session-modal"
        role="dialog"
        aria-modal="true"
        aria-label={t("session.title")}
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
              className="preset-chip session-danger session-delete-active-button"
              onClick={requestDeleteActive}
              disabled={busy || sending || !activeHasContent}
            >
              {t("session.deleteActive")}
            </button>
          </div>
        </div>

        <div className="session-list-head">
          <span>{t("session.archived")}</span>
          <span className="session-count">{archived.length}</span>
          <button
            type="button"
            className="preset-chip session-danger session-clear-button"
            onClick={requestClear}
            disabled={busy || sending || archived.length === 0}
          >
            {t("session.clearAll")}
          </button>
        </div>

        <div className="session-list">
          {archived.length === 0 ? (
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

        {pendingConfirm ? (
          <InlineConfirmBar
            title={t("confirm.title")}
            message={pendingConfirm.message}
            cancelLabel={t("confirm.cancel")}
            confirmLabel={
              pendingConfirm.kind === "clear" ? t("confirm.clear") : t("confirm.delete")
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
