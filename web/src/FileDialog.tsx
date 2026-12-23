import { useCallback, useEffect, useMemo, useState } from "react";
import type { FormEvent } from "react";

import {
  exportModelFile,
  importModelFile,
  listSandboxFiles,
  loadProjectFile,
  pickImportFile,
  saveProjectFile,
} from "./api";
import { useI18n } from "./i18n";
import type {
  DocumentWorkspace,
  SandboxFile,
  SandboxListing,
  ViewportStatus,
} from "./types";
import { useModalFocus } from "./useModalFocus";

export type FileDialogMode = "open" | "import" | "save" | "export";

type FileDialogProps = {
  mode: FileDialogMode;
  initialFile?: string;
  status: ViewportStatus;
  onClose: () => void;
  onWorkspace: (workspace?: DocumentWorkspace) => void;
  onSaved?: () => void;
  onNotice: (message: string) => void;
  onError: (message: string) => void;
};

const EXPORT_FORMATS = ["step", "stl", "obj", "brep"];

function formatBytes(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function normalizedExt(name: string, ext: string): string {
  const lower = name.toLowerCase();
  const suffix = `.${ext}`;
  return lower.endsWith(suffix) ? lower : `${lower}${suffix}`;
}

function FileList({
  files,
  selected,
  onSelect,
  emptyText,
}: {
  files: SandboxFile[];
  selected: string;
  onSelect: (file: SandboxFile) => void;
  emptyText: string;
}) {
  if (files.length === 0) {
    return <div className="file-dialog-empty">{emptyText}</div>;
  }
  return (
    <div className="file-dialog-list">
      {files.map((file) => (
        <button
          key={file.relative_path}
          type="button"
          className={`file-dialog-row ${
            selected === file.relative_path ? "active" : ""
          }`}
          onClick={() => onSelect(file)}
        >
          <span className="file-dialog-row-name">{file.name}</span>
          <span className="file-dialog-row-meta">{formatBytes(file.size)}</span>
        </button>
      ))}
    </div>
  );
}

function FileDialog({
  mode,
  initialFile,
  status,
  onClose,
  onWorkspace,
  onSaved,
  onNotice,
  onError,
}: FileDialogProps) {
  const { t } = useI18n();
  const [tab, setTab] = useState<FileDialogMode>(mode);
  const [listing, setListing] = useState<SandboxListing | null>(null);
  const [selectedImport, setSelectedImport] = useState(initialFile ?? "");
  const [selectedProject, setSelectedProject] = useState("");
  const [importUnit, setImportUnit] = useState(status.evidence?.unit ?? "mm");
  const [importTarget, setImportTarget] = useState<"current" | "new_tab">(
    "current",
  );
  const [importOverwrite, setImportOverwrite] = useState(false);
  const [exportFormat, setExportFormat] = useState("step");
  const [exportName, setExportName] = useState(
    status.workspace.tabs.find((item) => item.active)?.title || "model",
  );
  const [exportOverwrite, setExportOverwrite] = useState(false);
  const [projectName, setProjectName] = useState(
    status.workspace.tabs.find((item) => item.active)?.title || "project",
  );
  const [projectOverwrite, setProjectOverwrite] = useState(false);
  const [busy, setBusy] = useState("");
  const [localError, setLocalError] = useState("");
  const modalRef = useModalFocus<HTMLElement>(onClose);
  const reportError = useCallback(
    (message: string) => {
      setLocalError(message);
      onError(message);
    },
    [onError],
  );

  const refreshListing = useCallback(() => {
    return listSandboxFiles()
      .then((next) => {
        setListing(next);
        return next;
      })
      .catch((error) => {
        reportError(String(error));
        return null;
      });
  }, [reportError]);

  useEffect(() => {
    refreshListing();
  }, [refreshListing]);

  useEffect(() => {
    if (initialFile) {
      setTab("import");
      setSelectedImport(initialFile);
    }
  }, [initialFile]);

  const activeTab = status.workspace.tabs.find((item) => item.active) ?? null;
  const hasActiveDocument = Boolean(activeTab?.has_document);
  const importFiles = listing?.imports ?? [];
  const projectFiles = listing?.projects ?? [];
  const exportFiles = listing?.exports ?? [];

  const selectedImportFile = useMemo(
    () => importFiles.find((file) => file.relative_path === selectedImport) ?? null,
    [importFiles, selectedImport],
  );
  const exportTargetName = normalizedExt(exportName.trim() || "model", exportFormat);
  const exportExists = exportFiles.some(
    (file) => file.name.toLowerCase() === exportTargetName.toLowerCase(),
  );
  const projectTargetName = normalizedExt(projectName.trim() || "project", "opuscad");
  const projectExists = projectFiles.some(
    (file) => file.name.toLowerCase() === projectTargetName.toLowerCase(),
  );
  const importBlockedByOverwrite =
    importTarget === "current" && hasActiveDocument && !importOverwrite;
  const geometryFailed =
    Boolean(status.cad.active) && status.evidence?.geometry.passed === false;

  const handleChooseFile = useCallback(() => {
    setBusy("choose");
    setLocalError("");
    pickImportFile()
      .then((next) => {
        if (!next) {
          return;
        }
        setListing(next);
        const existing = new Set(importFiles.map((file) => file.relative_path));
        const fresh = next.imports.find((file) => !existing.has(file.relative_path));
        setSelectedImport(fresh?.relative_path ?? next.imports[0]?.relative_path ?? "");
      })
      .catch((error) => reportError(String(error)))
      .finally(() => setBusy(""));
  }, [importFiles, reportError]);

  const handleImport = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      if (!selectedImportFile || busy) {
        return;
      }
      setBusy("import");
      setLocalError("");
      importModelFile({
        name: selectedImportFile.relative_path,
        target: importTarget,
        unit: importUnit,
        overwrite: importOverwrite,
      })
        .then((response) => {
          onWorkspace(response.workspace);
          onNotice(t("file.imported", { file: selectedImportFile.name }));
          onClose();
        })
        .catch((error) => reportError(String(error)))
        .finally(() => setBusy(""));
    },
    [
      busy,
      importOverwrite,
      importTarget,
      importUnit,
      onClose,
      onNotice,
      onWorkspace,
      reportError,
      selectedImportFile,
      t,
    ],
  );

  const handleExport = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      if (busy) {
        return;
      }
      setBusy("export");
      setLocalError("");
      exportModelFile({
        format: exportFormat,
        name: exportName,
        overwrite: exportOverwrite,
      })
        .then((response) => {
          onNotice(
            t("file.exported", {
              path: response.relative_path,
              bytes: response.bytes,
            }),
          );
          refreshListing();
          onClose();
        })
        .catch((error) => reportError(String(error)))
        .finally(() => setBusy(""));
    },
    [
      busy,
      exportFormat,
      exportName,
      exportOverwrite,
      onClose,
      onNotice,
      refreshListing,
      reportError,
      t,
    ],
  );

  const handleSaveProject = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      if (busy || !projectName.trim()) {
        return;
      }
      setBusy("save");
      setLocalError("");
      saveProjectFile(projectName.trim(), projectOverwrite)
        .then((next) => {
          setListing(next);
          onWorkspace();
          onSaved?.();
          onNotice(t("file.saved", { name: projectTargetName }));
          onClose();
        })
        .catch((error) => reportError(String(error)))
        .finally(() => setBusy(""));
    },
    [
      busy,
      onClose,
      onNotice,
      onWorkspace,
      onSaved,
      projectName,
      projectOverwrite,
      projectTargetName,
      reportError,
      t,
    ],
  );

  const handleOpenProject = useCallback(
    (file: SandboxFile) => {
      if (busy) {
        return;
      }
      setBusy("open");
      setLocalError("");
      loadProjectFile(file.relative_path)
        .then(() => {
          onWorkspace();
          onNotice(t("file.opened", { name: file.name }));
          onClose();
        })
        .catch((error) => reportError(String(error)))
        .finally(() => setBusy(""));
    },
    [busy, onClose, onNotice, onWorkspace, reportError, t],
  );

  const tabs: { id: FileDialogMode; label: string }[] = [
    { id: "open", label: t("file.tabOpen") },
    { id: "import", label: t("file.tabImport") },
    { id: "save", label: t("file.tabSave") },
    { id: "export", label: t("file.tabExport") },
  ];

  return (
    <div className="file-dialog-backdrop" role="presentation">
      <section
        ref={modalRef}
        className="file-dialog"
        role="dialog"
        aria-modal="true"
        aria-label={t("file.dialogTitle")}
        tabIndex={-1}
      >
        <header className="file-dialog-head">
          <div className="file-dialog-tabs" role="tablist">
            {tabs.map((item) => (
              <button
                key={item.id}
                type="button"
                role="tab"
                aria-selected={tab === item.id}
                className={`file-dialog-tab ${tab === item.id ? "active" : ""}`}
                onClick={() => setTab(item.id)}
              >
                {item.label}
              </button>
            ))}
          </div>
          <button
            type="button"
            className="file-dialog-close"
            onClick={onClose}
            aria-label={t("file.close")}
          >
            x
          </button>
        </header>
        <div className="file-dialog-body">
          {localError ? (
            <div className="agent-error" role="alert">
              {localError}
            </div>
          ) : null}
          {tab === "open" ? (
            <div className="file-dialog-section">
              <div className="file-dialog-hint">{t("file.openHint")}</div>
              <button
                type="button"
                className="file-dialog-button"
                onClick={() => refreshListing()}
                disabled={Boolean(busy)}
              >
                {t("file.refresh")}
              </button>
              <FileList
                files={projectFiles}
                selected={selectedProject}
                onSelect={(file) => setSelectedProject(file.relative_path)}
                emptyText={t("sandbox.emptyProjects")}
              />
              <div className="file-dialog-actions">
                <button
                  type="button"
                  className="file-dialog-button primary"
                  disabled={busy === "open" || !selectedProject}
                  onClick={() => {
                    const file = projectFiles.find(
                      (item) => item.relative_path === selectedProject,
                    );
                    if (file) {
                      handleOpenProject(file);
                    }
                  }}
                >
                  {busy === "open" ? t("file.loading") : t("file.openSelected")}
                </button>
              </div>
            </div>
          ) : null}

          {tab === "import" ? (
            <form className="file-dialog-section" onSubmit={handleImport}>
              <div className="file-dialog-hint">{t("file.importHint")}</div>
              <div className="file-dialog-toolbar">
                <button
                  type="button"
                  className="file-dialog-button"
                  onClick={handleChooseFile}
                  disabled={Boolean(busy)}
                >
                  {busy === "choose" ? t("sandbox.choosing") : t("sandbox.importFile")}
                </button>
                <button
                  type="button"
                  className="file-dialog-button"
                  onClick={() => refreshListing()}
                  disabled={Boolean(busy)}
                >
                  {t("file.refresh")}
                </button>
              </div>
              <FileList
                files={importFiles}
                selected={selectedImport}
                onSelect={(file) => setSelectedImport(file.relative_path)}
                emptyText={t("sandbox.emptyImports")}
              />
              {selectedImportFile ? (
                <div className="file-dialog-preview">
                  <span>{selectedImportFile.name}</span>
                  <span>{formatBytes(selectedImportFile.size)}</span>
                </div>
              ) : null}
              <div className="file-dialog-grid">
                <label className="file-dialog-field">
                  <span>{t("file.targetLabel")}</span>
                  <select
                    value={importTarget}
                    onChange={(event) => {
                      setImportTarget(event.target.value as "current" | "new_tab");
                      setImportOverwrite(false);
                    }}
                  >
                    <option value="current">{t("file.targetCurrent")}</option>
                    <option value="new_tab">{t("file.targetNewTab")}</option>
                  </select>
                </label>
                <label className="file-dialog-field">
                  <span>{t("file.unitLabel")}</span>
                  <select
                    value={importUnit}
                    onChange={(event) => setImportUnit(event.target.value)}
                  >
                    <option value="mm">mm</option>
                    <option value="inch">inch</option>
                  </select>
                </label>
              </div>
              {importTarget === "current" && hasActiveDocument ? (
                <label className="file-dialog-check">
                  <input
                    type="checkbox"
                    checked={importOverwrite}
                    onChange={(event) => setImportOverwrite(event.target.checked)}
                  />
                  <span>{t("file.overwriteCurrent")}</span>
                </label>
              ) : null}
              {status.import && status.import.active ? (
                <div className="file-dialog-progress">
                  {t("status.importProgress", {
                    state: status.import.state,
                    stage: status.import.stage,
                    percent: Math.round(status.import.progress * 100),
                  })}
                </div>
              ) : null}
              <div className="file-dialog-actions">
                <button
                  type="button"
                  className="file-dialog-button"
                  onClick={onClose}
                  disabled={busy === "import"}
                >
                  {t("confirm.cancel")}
                </button>
                <button
                  type="submit"
                  className="file-dialog-button primary"
                  disabled={
                    Boolean(busy) ||
                    !selectedImportFile ||
                    importBlockedByOverwrite
                  }
                >
                  {busy === "import" ? t("file.importing") : t("file.importAction")}
                </button>
              </div>
            </form>
          ) : null}

          {tab === "save" ? (
            <form className="file-dialog-section" onSubmit={handleSaveProject}>
              <div className="file-dialog-hint">{t("file.saveHint")}</div>
              <label className="file-dialog-field">
                <span>{t("sandbox.projectLabel")}</span>
                <input
                  value={projectName}
                  onChange={(event) => {
                    setProjectName(event.target.value);
                    setProjectOverwrite(false);
                  }}
                  placeholder={t("sandbox.projectPlaceholder")}
                  spellCheck={false}
                />
              </label>
              {projectExists ? (
                <label className="file-dialog-check">
                  <input
                    type="checkbox"
                    checked={projectOverwrite}
                    onChange={(event) => setProjectOverwrite(event.target.checked)}
                  />
                  <span>{t("file.overwriteProject", { name: projectTargetName })}</span>
                </label>
              ) : null}
              <div className="file-dialog-actions">
                <button
                  type="button"
                  className="file-dialog-button"
                  onClick={onClose}
                  disabled={busy === "save"}
                >
                  {t("confirm.cancel")}
                </button>
                <button
                  type="submit"
                  className="file-dialog-button primary"
                  disabled={
                    Boolean(busy) ||
                    !projectName.trim() ||
                    !hasActiveDocument ||
                    (projectExists && !projectOverwrite)
                  }
                >
                  {busy === "save" ? t("sandbox.saving") : t("sandbox.saveCurrent")}
                </button>
              </div>
            </form>
          ) : null}

          {tab === "export" ? (
            <form className="file-dialog-section" onSubmit={handleExport}>
              <div className="file-dialog-hint">{t("file.exportHint")}</div>
              <div className="file-dialog-verification">
                {!status.cad.active
                  ? t("file.exportNoModel")
                  : geometryFailed
                    ? t("file.exportVerificationFailed")
                    : t("file.exportVerificationPassed")}
              </div>
              <div className="file-dialog-grid">
                <label className="file-dialog-field">
                  <span>{t("file.formatLabel")}</span>
                  <select
                    value={exportFormat}
                    onChange={(event) => {
                      setExportFormat(event.target.value);
                      setExportOverwrite(false);
                    }}
                  >
                    {EXPORT_FORMATS.map((format) => (
                      <option key={format} value={format}>
                        {format.toUpperCase()}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="file-dialog-field">
                  <span>{t("file.nameLabel")}</span>
                  <input
                    value={exportName}
                    onChange={(event) => {
                      setExportName(event.target.value);
                      setExportOverwrite(false);
                    }}
                    spellCheck={false}
                  />
                </label>
              </div>
              <div className="file-dialog-preview">
                <span>exports/{exportTargetName}</span>
              </div>
              {exportExists ? (
                <label className="file-dialog-check">
                  <input
                    type="checkbox"
                    checked={exportOverwrite}
                    onChange={(event) => setExportOverwrite(event.target.checked)}
                  />
                  <span>{t("file.overwriteExport", { name: exportTargetName })}</span>
                </label>
              ) : null}
              <div className="file-dialog-actions">
                <button
                  type="button"
                  className="file-dialog-button"
                  onClick={onClose}
                  disabled={busy === "export"}
                >
                  {t("confirm.cancel")}
                </button>
                <button
                  type="submit"
                  className="file-dialog-button primary"
                  disabled={
                    Boolean(busy) ||
                    !status.cad.active ||
                    geometryFailed ||
                    !exportName.trim() ||
                    (exportExists && !exportOverwrite)
                  }
                >
                  {busy === "export" ? t("file.exporting") : t("file.exportAction")}
                </button>
              </div>
            </form>
          ) : null}
        </div>
      </section>
    </div>
  );
}

export default FileDialog;
