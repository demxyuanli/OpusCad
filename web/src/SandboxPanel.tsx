import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { FormEvent } from "react";

import {
  deleteSandboxFile,
  listSandboxFiles,
  loadProjectFile,
  openSandboxFolder,
  pickImportFile,
  saveProjectFile,
} from "./api";
import { useI18n, type TranslateFn } from "./i18n";
import { FolderIcon, ResetIcon } from "./Icons";
import InlineConfirmBar from "./InlineConfirmBar";
import type { SandboxFile, SandboxListing } from "./types";
import { useInlineConfirm } from "./useInlineConfirm";

type SandboxPanelProps = {
  sending: boolean;
  onLoadImport: (path: string) => void;
  onDocumentOpened: () => void;
  onError: (message: string) => void;
};

type SandboxDir = "imports" | "exports" | "projects";

type PendingDelete = {
  dir: SandboxDir;
  file: SandboxFile;
};

const IMPORTABLE_EXTENSIONS = [".step", ".stp", ".brep"];

function formatBytes(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  if (bytes < 1024 * 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  }
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

function formatTime(ms: number): string {
  if (!ms) {
    return "-";
  }
  const date = new Date(ms);
  if (Number.isNaN(date.getTime())) {
    return "-";
  }
  return date.toLocaleString(undefined, {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function isImportableFile(name: string): boolean {
  const lower = name.toLowerCase();
  return IMPORTABLE_EXTENSIONS.some((extension) => lower.endsWith(extension));
}

function loadableInDir(dir: SandboxDir, file: SandboxFile): boolean {
  if (dir === "projects") {
    const lower = file.name.toLowerCase();
    return lower.endsWith(".opuscad") || lower.endsWith(".3dxproj");
  }
  return isImportableFile(file.name);
}

function loadHint(dir: SandboxDir, loadable: boolean, t: TranslateFn): string {
  if (dir === "projects") {
    return loadable
      ? t("sandbox.loadHintProject")
      : t("sandbox.loadHintProjectInvalid");
  }
  return loadable
    ? t("sandbox.loadHintImport")
    : t("sandbox.loadHintImportInvalid");
}

function SandboxFileRow({
  dir,
  file,
  sending,
  busy,
  onLoad,
  onDelete,
}: {
  dir: SandboxDir;
  file: SandboxFile;
  sending: boolean;
  busy: string;
  onLoad: (dir: SandboxDir, file: SandboxFile) => void;
  onDelete: (dir: SandboxDir, file: SandboxFile) => void;
}) {
  const { t } = useI18n();
  const loadable = loadableInDir(dir, file);
  const deleting = busy === `delete:${dir}/${file.name}`;
  const loading = busy === `load:${dir}/${file.name}`;
  const blocked = dir === "projects" ? false : sending;
  return (
    <div className="sandbox-row">
      <div className="sandbox-row-main">
        <span className="sandbox-file-name" title={file.relative_path}>
          {file.name}
        </span>
        <span className="sandbox-file-meta">
          {formatBytes(file.size)} / {formatTime(file.modified_ms)}
        </span>
      </div>
      <div className="sandbox-row-actions">
        <button
          type="button"
          className="sandbox-button"
          disabled={blocked || !loadable || Boolean(busy)}
          title={loadHint(dir, loadable, t)}
          onClick={() => onLoad(dir, file)}
        >
          {loading ? "..." : t("sandbox.load")}
        </button>
        <button
          type="button"
          className="sandbox-button danger"
          disabled={Boolean(busy)}
          onClick={() => onDelete(dir, file)}
        >
          {deleting ? "..." : t("sandbox.delete")}
        </button>
      </div>
    </div>
  );
}

function SandboxSection({
  dir,
  title,
  files,
  sending,
  busy,
  wide,
  onLoad,
  onDelete,
  onOpenFolder,
}: {
  dir: SandboxDir;
  title: string;
  files: SandboxFile[];
  sending: boolean;
  busy: string;
  wide?: boolean;
  onLoad: (dir: SandboxDir, file: SandboxFile) => void;
  onDelete: (dir: SandboxDir, file: SandboxFile) => void;
  onOpenFolder: (dir: SandboxDir) => void;
}) {
  const { t } = useI18n();
  const emptyText =
    dir === "imports"
      ? t("sandbox.emptyImports")
      : dir === "exports"
        ? t("sandbox.emptyExports")
        : t("sandbox.emptyProjects");
  return (
    <div className={`sandbox-card ${wide ? "sandbox-card-wide" : ""}`}>
      <div className="sandbox-card-head">
        <div className="mini-title sandbox-card-title">
          {title} <span className="count-pill">{files.length}</span>
        </div>
        <button
          type="button"
          className="sandbox-link"
          onClick={() => onOpenFolder(dir)}
          title={t("sandbox.openFolderTitle", { dir })}
        >
          <FolderIcon size={12} /> {t("sandbox.openFolder")}
        </button>
      </div>
      {files.length === 0 ? (
        <div className="sandbox-empty">{emptyText}</div>
      ) : (
        <div className="sandbox-list">
          {files.map((file) => (
            <SandboxFileRow
              key={file.name}
              dir={dir}
              file={file}
              sending={sending}
              busy={busy}
              onLoad={onLoad}
              onDelete={onDelete}
            />
          ))}
        </div>
      )}
    </div>
  );
}

function sameFiles(a: SandboxFile[], b: SandboxFile[]): boolean {
  if (a.length !== b.length) {
    return false;
  }
  for (let index = 0; index < a.length; index += 1) {
    const left = a[index];
    const right = b[index];
    if (
      left.name !== right.name ||
      left.relative_path !== right.relative_path ||
      left.size !== right.size ||
      left.modified_ms !== right.modified_ms
    ) {
      return false;
    }
  }
  return true;
}

function sameListing(a: SandboxListing | null, b: SandboxListing): boolean {
  if (!a) {
    return false;
  }
  return (
    a.root === b.root &&
    sameFiles(a.exports, b.exports) &&
    sameFiles(a.imports, b.imports) &&
    sameFiles(a.projects, b.projects)
  );
}

function SandboxPanel({
  sending,
  onLoadImport,
  onDocumentOpened,
  onError,
}: SandboxPanelProps) {
  const { t } = useI18n();
  const [listing, setListing] = useState<SandboxListing | null>(null);
  const [busy, setBusy] = useState("");
  const [projectName, setProjectName] = useState("project");
  const [overwriteProject, setOverwriteProject] = useState(false);
  const {
    pending: pendingDelete,
    request: requestConfirmDelete,
    cancel: cancelDelete,
  } = useInlineConfirm<PendingDelete>({ disabled: Boolean(busy) });
  const previousSending = useRef(sending);

  const applyListing = useCallback((next: SandboxListing) => {
    setListing((current) => (sameListing(current, next) ? current : next));
  }, []);

  const refresh = useCallback(() => {
    listSandboxFiles()
      .then(applyListing)
      .catch((error) => onError(String(error)));
  }, [applyListing, onError]);

  useEffect(() => {
    refresh();
    const timer = window.setInterval(() => {
      if (document.visibilityState !== "visible") {
        return;
      }
      listSandboxFiles()
        .then(applyListing)
        .catch(() => undefined);
    }, 4000);
    const handleFocus = () => {
      listSandboxFiles()
        .then(applyListing)
        .catch(() => undefined);
    };
    window.addEventListener("focus", handleFocus);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", handleFocus);
    };
  }, [refresh, applyListing]);

  useEffect(() => {
    if (previousSending.current && !sending) {
      refresh();
    }
    previousSending.current = sending;
  }, [sending, refresh]);

  const handlePick = useCallback(() => {
    setBusy("pick");
    pickImportFile()
      .then((next) => {
        if (next) {
          applyListing(next);
        }
      })
      .catch((error) => onError(String(error)))
      .finally(() => setBusy(""));
  }, [applyListing, onError]);

  const handleRefresh = useCallback(() => {
    setBusy("refresh");
    listSandboxFiles()
      .then(applyListing)
      .catch((error) => onError(String(error)))
      .finally(() => setBusy(""));
  }, [applyListing, onError]);

  useEffect(() => {
    if (!pendingDelete || !listing) {
      return;
    }
    const files = listing[pendingDelete.dir];
    if (!files.some((file) => file.name === pendingDelete.file.name)) {
      cancelDelete();
    }
  }, [cancelDelete, listing, pendingDelete]);

  const requestDelete = useCallback(
    (dir: SandboxDir, file: SandboxFile) => {
      requestConfirmDelete({ dir, file });
    },
    [requestConfirmDelete],
  );

  const confirmDelete = useCallback(() => {
    const pending = pendingDelete;
    cancelDelete();
    if (!pending || busy) {
      return;
    }
    setBusy(`delete:${pending.dir}/${pending.file.name}`);
    deleteSandboxFile(pending.dir, pending.file.name)
      .then(applyListing)
      .catch((error) => onError(String(error)))
      .finally(() => setBusy(""));
  }, [applyListing, busy, cancelDelete, onError, pendingDelete]);

  const handleOpenFolder = useCallback(
    (dir: SandboxDir) => {
      openSandboxFolder(dir).catch((error) => onError(String(error)));
    },
    [onError],
  );

  const handleLoad = useCallback(
    (dir: SandboxDir, file: SandboxFile) => {
      if (dir === "projects") {
        setBusy(`load:${dir}/${file.name}`);
        loadProjectFile(file.relative_path)
          .then(() => onDocumentOpened())
          .catch((error) => onError(String(error)))
          .finally(() => setBusy(""));
        return;
      }
      onLoadImport(file.relative_path);
    },
    [onLoadImport, onDocumentOpened, onError],
  );

  const targetProjectName = useMemo(() => {
    const trimmed = (projectName.trim() || "project").toLowerCase();
    return trimmed.endsWith(".opuscad") ? trimmed : `${trimmed}.opuscad`;
  }, [projectName]);
  const projectExists = Boolean(
    listing?.projects.some((file) => file.name.toLowerCase() === targetProjectName),
  );

  const handleSaveProject = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      const trimmed = projectName.trim();
      if (!trimmed) {
        return;
      }
      setBusy("save-project");
      saveProjectFile(trimmed, overwriteProject)
        .then((next) => {
          applyListing(next);
          setOverwriteProject(false);
          onDocumentOpened();
        })
        .catch((error) => onError(String(error)))
        .finally(() => setBusy(""));
    },
    [projectName, overwriteProject, applyListing, onDocumentOpened, onError],
  );

  const picking = busy === "pick";
  const refreshing = busy === "refresh";
  const saving = busy === "save-project";

  return (
    <div className="sandbox-panel">
      <div className="sandbox-header">
        <div className="sandbox-root" title={listing?.root ?? t("sandbox.rootTitle")}>
          <span className="sandbox-root-label">{t("sandbox.rootLabel")}</span>
          <code>{listing?.root ?? t("sandbox.loading")}</code>
        </div>
        <div className="sandbox-header-actions">
          <button
            type="button"
            className="sandbox-button primary"
            onClick={handlePick}
            disabled={Boolean(busy)}
          >
            {picking ? t("sandbox.choosing") : t("sandbox.importFile")}
          </button>
          <button
            type="button"
            className="sandbox-button"
            onClick={handleRefresh}
            disabled={Boolean(busy)}
            title={t("sandbox.refreshTitle")}
          >
            <ResetIcon size={11} /> {refreshing ? t("sandbox.refreshing") : t("sandbox.refresh")}
          </button>
        </div>
      </div>
      <div className="sandbox-hint">{t("sandbox.hint")}</div>
      {pendingDelete ? (
        <InlineConfirmBar
          title={t("confirm.title")}
          message={t("sandbox.confirmDelete", { path: pendingDelete.file.relative_path })}
          cancelLabel={t("confirm.cancel")}
          confirmLabel={t("confirm.delete")}
          disabled={Boolean(busy)}
          onCancel={cancelDelete}
          onConfirm={confirmDelete}
          className="sandbox-confirm"
          textClassName="sandbox-confirm-text"
          actionsClassName="sandbox-row-actions"
          cancelClassName="sandbox-button sandbox-confirm-cancel"
          confirmClassName="sandbox-button danger sandbox-confirm-action"
        />
      ) : null}
      <form className="sandbox-save" onSubmit={handleSaveProject}>
        <span className="sandbox-root-label">{t("sandbox.projectLabel")}</span>
        <input
          className="sandbox-input"
          value={projectName}
          onChange={(event) => {
            setProjectName(event.target.value);
            setOverwriteProject(false);
          }}
          placeholder={t("sandbox.projectPlaceholder")}
          spellCheck={false}
          aria-label={t("sandbox.projectNameAria")}
        />
        {projectExists ? (
          <label className="sandbox-overwrite">
            <input
              type="checkbox"
              checked={overwriteProject}
              onChange={(event) => setOverwriteProject(event.target.checked)}
            />
            <span>{t("file.overwriteProject", { name: targetProjectName })}</span>
          </label>
        ) : null}
        <button
          type="submit"
          className="sandbox-button primary"
          disabled={
            Boolean(busy) ||
            !projectName.trim() ||
            (projectExists && !overwriteProject)
          }
          title={t("sandbox.saveTitle")}
        >
          {saving ? t("sandbox.saving") : t("sandbox.saveCurrent")}
        </button>
      </form>
      <div className="sandbox-grid">
        <SandboxSection
          dir="imports"
          title={t("sandbox.imports")}
          files={listing?.imports ?? []}
          sending={sending}
          busy={busy}
          onLoad={handleLoad}
          onDelete={requestDelete}
          onOpenFolder={handleOpenFolder}
        />
        <SandboxSection
          dir="exports"
          title={t("sandbox.exports")}
          files={listing?.exports ?? []}
          sending={sending}
          busy={busy}
          onLoad={handleLoad}
          onDelete={requestDelete}
          onOpenFolder={handleOpenFolder}
        />
        <SandboxSection
          dir="projects"
          title={t("sandbox.projects")}
          files={listing?.projects ?? []}
          sending={sending}
          busy={busy}
          wide
          onLoad={handleLoad}
          onDelete={requestDelete}
          onOpenFolder={handleOpenFolder}
        />
      </div>
    </div>
  );
}

export default SandboxPanel;
