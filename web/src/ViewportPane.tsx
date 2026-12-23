import type { RefObject } from "react";

import DocumentTabBar from "./DocumentTabBar";
import { useI18n } from "./i18n";
import type { ViewportStatus } from "./types";
import ViewportToolbar from "./ViewportToolbar";

type ViewportPaneProps = {
  status: ViewportStatus;
  cadMode: boolean;
  toolbarTitle: string;
  toolbarSource: string;
  displayMode: string;
  stageRef: RefObject<HTMLDivElement | null>;
  onActivateTab: (id: number) => void;
  onCloseTab: (id: number) => void;
  onCreateTab: () => void;
  onNewDocument: () => void;
  onOpenFile: () => void;
  onImportFile: () => void;
  onSaveProject: () => void;
  onExportFile: () => void;
  onUndo: () => void;
  onRedo: () => void;
  onSelectDisplayMode: (mode: string) => void;
  onResetView: () => void;
  onError: (message: string) => void;
};

export default function ViewportPane({
  status,
  cadMode,
  toolbarTitle,
  toolbarSource,
  displayMode,
  stageRef,
  onActivateTab,
  onCloseTab,
  onCreateTab,
  onNewDocument,
  onOpenFile,
  onImportFile,
  onSaveProject,
  onExportFile,
  onUndo,
  onRedo,
  onSelectDisplayMode,
  onResetView,
  onError,
}: ViewportPaneProps) {
  const { t } = useI18n();
  const currentTab = status.workspace.tabs.find((tab) => tab.active) ?? null;
  const activeImport = status.import && status.import.active ? status.import : null;

  return (
    <main className="viewport-pane">
      <DocumentTabBar
        workspace={status.workspace}
        onActivate={onActivateTab}
        onCreate={onCreateTab}
        onClose={onCloseTab}
        onNewDocument={onNewDocument}
        onOpenFile={onOpenFile}
        onImportFile={onImportFile}
        onSaveProject={onSaveProject}
        onExportFile={onExportFile}
      />
      <ViewportToolbar
        cadMode={cadMode}
        cadActive={status.cad.active}
        title={toolbarTitle}
        source={toolbarSource}
        displayMode={displayMode}
        canUndo={status.history.can_undo}
        canRedo={status.history.can_redo}
        onUndo={onUndo}
        onRedo={onRedo}
        onSelectDisplayMode={onSelectDisplayMode}
        onResetView={onResetView}
        onError={onError}
      />

      <div className="viewport-stage">
        <div ref={stageRef} className="stage-surface" />
      </div>

      <div className="viewport-task-bar">
        <span className="viewport-task-doc">
          {currentTab?.title ?? toolbarTitle}
          {currentTab?.dirty ? " *" : ""}
        </span>
        <span className="viewport-task-meta">
          {activeImport
            ? t("status.importProgress", {
                state: activeImport.state,
                stage: activeImport.stage,
                percent: Math.round(activeImport.progress * 100),
              })
            : status.history.features.length > 0
              ? t("viewport.taskFeatures", { count: status.history.features.length })
              : t("viewport.taskReady")}
        </span>
        <span className="viewport-task-meta">
          {status.evidence
            ? status.evidence.geometry.passed
              ? t("viewport.taskGeometryPass")
              : t("viewport.taskGeometryFail")
            : t("status.verificationNone")}
        </span>
      </div>
    </main>
  );
}
