import { useI18n } from "./i18n";
import { PlusIcon } from "./Icons";
import type { DocumentWorkspace } from "./types";

type DocumentTabBarProps = {
  workspace: DocumentWorkspace;
  disabled: boolean;
  onActivate: (id: number) => void;
  onCreate: () => void;
  onClose: (id: number) => void;
};

function DocumentTabBar({
  workspace,
  disabled,
  onActivate,
  onCreate,
  onClose,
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
              disabled={disabled}
              onClick={() => onActivate(tab.id)}
              title={t("tabs.tooltip", {
                title: tab.title,
                features: t("tabs.featureCount", { count: tab.feature_count }),
              })}
            >
              <span className={`document-tab-dot ${tab.has_document ? "filled" : ""}`} />
              <span className="document-tab-title">{tab.title}</span>
              {tab.has_document ? <span className="document-tab-count">{tab.feature_count}</span> : null}
            </button>
            {closable ? (
              <button
                type="button"
                className="document-tab-close"
                disabled={disabled}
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
        disabled={disabled}
        onClick={onCreate}
        title={t("tabs.new")}
        aria-label={t("tabs.new")}
      >
        <PlusIcon size={12} />
      </button>
    </div>
  );
}

export default DocumentTabBar;
