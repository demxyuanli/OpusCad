import { useI18n } from "./i18n";
import { PlusIcon } from "./Icons";
import type { DocumentWorkspace } from "./types";

type DocumentTabBarProps = {
  workspace: DocumentWorkspace;
  onActivate: (id: number) => void;
  onCreate: () => void;
  onClose: (id: number) => void;
  onNewDocument: () => void;
  onOpenFile: () => void;
  onImportFile: () => void;
  onSaveProject: () => void;
  onExportFile: () => void;
};

function DocumentTabBar({
  workspace,
  onActivate,
  onCreate,
  onClose,
  onNewDocument,
  onOpenFile,
  onImportFile,
  onSaveProject,
  onExportFile,
}: DocumentTabBarProps) {
  const { t } = useI18n();
  const tabs = workspace.tabs;
  const closable = tabs.length > 1;
  return (
    <div className="document-tabs" role="tablist" aria-label={t("tabs.openDocuments")}>
      <div className="document-tabs-scroll">
        {tabs.map((tab) => (
          <div key={tab.id} className={`document-tab ${tab.active ? "active" : ""}`}>
            <button
              type="button"
              role="tab"
              aria-selected={tab.active}
              className="document-tab-main"
              onClick={() => onActivate(tab.id)}
              title={t("tabs.tooltip", {
                title: tab.title,
                features: t("tabs.featureCount", { count: tab.feature_count }),
              })}
            >
              <span className={`document-tab-dot ${tab.has_document ? "filled" : ""}`} />
              <span className="document-tab-title">{tab.title}</span>
              {tab.dirty ? (
                <span
                  className="document-tab-dirty"
                  title={t("tabs.unsaved")}
                  aria-label={t("tabs.unsaved")}
                >
                  *
                </span>
              ) : null}
              {tab.has_document ? <span className="document-tab-count">{tab.feature_count}</span> : null}
            </button>
            {closable ? (
              <button
                type="button"
                className="document-tab-close"
                onClick={() => onClose(tab.id)}
                title={t("tabs.close", { title: tab.title })}
                aria-label={t("tabs.close", { title: tab.title })}
              >
                x
              </button>
            ) : null}
          </div>
        ))}
      </div>
      <button
        type="button"
        className="document-tab-add"
        onClick={onCreate}
        title={t("tabs.new")}
        aria-label={t("tabs.new")}
      >
        <PlusIcon size={12} />
      </button>
      <div className="document-file-actions">
        <button
          type="button"
          className="document-file-action"
          onClick={onNewDocument}
          title={t("file.newDocumentTitle")}
        >
          {t("file.newDocument")}
        </button>
        <button
          type="button"
          className="document-file-action"
          onClick={onOpenFile}
          title={t("file.openTitle")}
        >
          {t("file.open")}
        </button>
        <button
          type="button"
          className="document-file-action"
          onClick={onImportFile}
          title={t("file.importTitle")}
        >
          {t("file.import")}
        </button>
        <button
          type="button"
          className="document-file-action"
          onClick={onSaveProject}
          title={t("file.saveTitleAction")}
        >
          {t("file.save")}
        </button>
        <button
          type="button"
          className="document-file-action"
          onClick={onExportFile}
          title={t("file.exportTitle")}
        >
          {t("file.export")}
        </button>
      </div>
    </div>
  );
}

export default DocumentTabBar;
