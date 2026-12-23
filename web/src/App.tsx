import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { FormEvent, KeyboardEvent } from "react";
import { listen } from "@tauri-apps/api/event";

import {
  activateDocumentTab,
  cancelImport,
  clearViewportSelection,
  closeDocumentTab,
  convertDocumentUnit,
  createDocumentTab,
  getEgressManifest,
  getHarnessState,
  getProviderConfig,
  getViewportStatus,
  newDocument,
  redoDocument,
  resetCamera,
  setDisplayMode as setDisplayModeRequest,
  undoDocument,
} from "./api";
import AgentDockContent from "./AgentDockContent";
import AppDialogs from "./AppDialogs";
import { applyAppearance, loadAppearance, saveAppearance, type AppearanceSettings as AppearanceState } from "./appearance";
import FileDialog, { type FileDialogMode } from "./FileDialog";
import { createTranslator, I18nProvider } from "./i18n";
import InspectorDock, { type DockTab } from "./InspectorDock";
import { plannerLabel, sceneTitleLabel } from "./labels";
import NavRail, { loadRailCollapsed, saveRailCollapsed } from "./NavRail";
import StatusBar from "./StatusBar";
import UnsavedCloseDialog from "./UnsavedCloseDialog";

import Titlebar from "./Titlebar";
import { useAgentActions } from "./useAgentActions";
import { useSessionHistory } from "./useSessionHistory";
import { useViewportRect } from "./useViewportRect";
import ViewportPane from "./ViewportPane";
import {
  EMPTY_STATUS,
  SCENES,
  type DocumentWorkspace,
  type EgressManifest,
  type HarnessEventPayload,
  type HarnessSnapshot,
  type PublicProviderConfig,
  type ViewportStatus,
} from "./types";

function App() {
  const chatScrollRef = useRef<HTMLDivElement | null>(null);
  const sendingRef = useRef(false);
  const seqRef = useRef(0);
  const stickToBottomRef = useRef(true);
  const [status, setStatus] = useState<ViewportStatus>(EMPTY_STATUS);
  const [harness, setHarness] = useState<HarnessSnapshot | null>(null);
  const [displayMode, setDisplayMode] = useState("shaded_with_edges");
  const [dockTab, setDockTab] = useState<DockTab>("agent");
  const [actionError, setActionError] = useState("");
  const [actionNotice, setActionNotice] = useState("");
  const [exportBusy, setExportBusy] = useState(false);
  const [prompt, setPrompt] = useState("");
  const [sending, setSending] = useState(false);
  const [stopping, setStopping] = useState(false);
  const [provider, setProvider] = useState<PublicProviderConfig | null>(null);
  const [providerOpen, setProviderOpen] = useState(false);
  const [egressManifest, setEgressManifest] = useState<EgressManifest | null>(null);
  const [appearance, setAppearance] = useState<AppearanceState>(() => loadAppearance());
  const [appearancePreview, setAppearancePreview] = useState<AppearanceState | null>(null);
  const [appearanceOpen, setAppearanceOpen] = useState(false);
  const [helpOpen, setHelpOpen] = useState(false);
  const [approvalBusyId, setApprovalBusyId] = useState<number | null>(null);
  const [planBusy, setPlanBusy] = useState(false);
  const [railCollapsed, setRailCollapsed] = useState<boolean>(() => loadRailCollapsed());
  const [fileDialog, setFileDialog] = useState<{
    mode: FileDialogMode;
    initialFile?: string;
  } | null>(null);
  const [closePending, setClosePending] = useState<{
    id: number;
    title: string;
  } | null>(null);
  const activeAppearance = appearancePreview ?? appearance;
  const t = useMemo(() => createTranslator(activeAppearance.locale), [activeAppearance.locale]);
  const applySnapshot = useCallback((next: HarnessSnapshot) => {
    setHarness(next);
    sendingRef.current = next.busy;
    setSending(next.busy);
    if (!next.busy) {
      setStopping(false);
    }
  }, []);
  const refreshStatusNow = useCallback(() => {
    getViewportStatus()
      .then((next) => setStatus(next))
      .catch((error) => console.error("get_viewport_status failed", error));
  }, []);
  const {
    historyOpen,
    close: closeHistory,
    historyBusy,
    sessionHistory,
    searchQuery: historySearchQuery,
    searchResults: historySearchResults,
    searchBusy: historySearchBusy,
    search: handleSearchHistory,
    backups: sessionBackups,
    backup: handleBackupSessionDatabase,
    restoreBackup: handleRestoreSessionBackup,
    removeBackup: handleDeleteSessionBackup,
    load: loadSessionHistory,
    refreshAfterNewSession,
    open: handleOpenHistory,
    archive: handleArchiveSession,
    restore: handleRestoreArchivedSession,
    remove: handleDeleteArchivedSession,
    removeActive: handleDeleteActiveSession,
    clear: handleClearArchivedSessions,
  } = useSessionHistory({
    applySnapshot,
    sendingRef,
    t,
    onRestored: refreshStatusNow,
    onError: setActionError,
    onNotice: setActionNotice,
  });
  const overlayOpen =
    providerOpen ||
    appearanceOpen ||
    helpOpen ||
    historyOpen ||
    Boolean(fileDialog) ||
    Boolean(closePending);
  const { stageRef } = useViewportRect(overlayOpen);
  const timeline = useMemo(() => harness?.timeline ?? [], [harness]);
  const activeCheckpoint = useMemo(() => {
    for (let index = timeline.length - 1; index >= 0; index -= 1) {
      const entry = timeline[index];
      if (entry.kind === "checkpoint") {
        return entry.meta || entry.checkpoint;
      }
    }
    return "";
  }, [timeline]);

  useEffect(() => {
    applyAppearance(activeAppearance);
  }, [activeAppearance]);

  useEffect(() => {
    let cancelled = false;
    const timer = window.setTimeout(() => {
      getEgressManifest(prompt)
        .then((manifest) => {
          if (!cancelled) {
            setEgressManifest(manifest);
          }
        })
        .catch((error) => console.error("get_egress_manifest failed", error));
    }, 250);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [
    prompt,
    provider?.mode,
    provider?.egress,
    status.evidence?.document_id,
    status.evidence?.revision_id,
    harness?.last_capture,
  ]);

  useEffect(() => {
    let cancelled = false;
    const refresh = () => {
      getViewportStatus()
        .then((next) => {
          if (!cancelled) {
            setStatus(next);
          }
        })
        .catch((error) => console.error("get_viewport_status failed", error));
    };
    refresh();
    const timer = window.setInterval(refresh, 300);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, []);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | null = null;
    listen<HarnessEventPayload>("harness-event", (event) => {
      const { snapshot, seq } = event.payload;
      if (typeof seq === "number" && seq > 0) {
        if (seq < seqRef.current) {
          return;
        }
        seqRef.current = seq;
      }
      applySnapshot(snapshot);
    })
      .then((dispose) => {
        if (cancelled) {
          dispose();
        } else {
          unlisten = dispose;
        }
      })
      .catch((error) => console.error("harness event listen failed", error));
    return () => {
      cancelled = true;
      if (unlisten) {
        unlisten();
      }
    };
  }, [applySnapshot]);

  useEffect(() => {
    let cancelled = false;
    getHarnessState()
      .then((next) => {
        if (!cancelled) {
          setHarness(next);
          sendingRef.current = next.busy;
          setSending(next.busy);
        }
      })
      .catch((error) => {
        if (!cancelled) {
          setActionError(String(error));
        }
        console.error("get_harness_state failed", error);
      });
    getProviderConfig()
      .then((next) => {
        if (!cancelled) {
          setProvider(next);
        }
      })
      .catch((error) => console.error("get_provider_config failed", error));
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (status.display_mode) {
      setDisplayMode(status.display_mode);
    }
  }, [status.display_mode]);

  useEffect(() => {
    const element = chatScrollRef.current;
    if (element && stickToBottomRef.current) {
      element.scrollTop = element.scrollHeight;
    }
  }, [harness?.timeline]);

  useEffect(() => {
    const element = chatScrollRef.current;
    if (!element) {
      return;
    }
    const onScroll = () => {
      const distance = element.scrollHeight - element.scrollTop - element.clientHeight;
      stickToBottomRef.current = distance < 48;
    };
    element.addEventListener("scroll", onScroll, { passive: true });
    return () => element.removeEventListener("scroll", onScroll);
  }, []);

  const {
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
  } = useAgentActions({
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
  });

  const handleProviderSaved = useCallback((saved: PublicProviderConfig) => {
    setProvider(saved);
    getHarnessState()
      .then((next) => setHarness(next))
      .catch((error) => console.error("get_harness_state failed", error));
  }, []);

  const handleAppearanceSave = useCallback((next: AppearanceState) => {
    applyAppearance(next);
    saveAppearance(next);
    setAppearance(next);
    setAppearancePreview(null);
  }, []);

  const handleAppearanceClose = useCallback(() => {
    setAppearanceOpen(false);
    setAppearancePreview(null);
  }, []);

  const toggleRail = useCallback(() => {
    setRailCollapsed((current) => {
      const next = !current;
      saveRailCollapsed(next);
      return next;
    });
  }, []);

  const selectDisplayMode = useCallback((mode: string) => {
    setDisplayMode(mode);
    setActionError("");
    setDisplayModeRequest(mode).catch((error) => {
      setActionError(String(error));
      console.error("set_display_mode failed", error);
    });
  }, []);

  const resetView = useCallback(() => {
    setActionError("");
    resetCamera().catch((error) => {
      setActionError(String(error));
      console.error("reset_camera failed", error);
    });
  }, []);

  const applyHistory = useCallback((request: Promise<{ can_undo: boolean; can_redo: boolean; features: ViewportStatus["history"]["features"] }>) => {
    setActionError("");
    request
      .then((history) => {
        setStatus((current) => ({ ...current, history }));
      })
      .catch((error) => {
        setActionError(String(error));
      });
  }, []);

  const handleUndo = useCallback(() => {
    applyHistory(undoDocument());
  }, [applyHistory]);

  const handleRedo = useCallback(() => {
    applyHistory(redoDocument());
  }, [applyHistory]);

  const applyWorkspace = useCallback(
    (request: Promise<ViewportStatus["workspace"]>) => {
      setActionError("");
      request
        .then((workspace) => {
          setStatus((current) => ({ ...current, workspace }));
          refreshStatusNow();
        })
        .catch((error) => {
          setActionError(String(error));
        });
    },
    [refreshStatusNow],
  );

  const handleConvertUnit = useCallback(
    (unit: string) => {
      setActionError("");
      convertDocumentUnit(unit)
        .then((response) => {
          setStatus((current) => ({
            ...current,
            history: response.history,
            workspace: response.workspace,
          }));
          refreshStatusNow();
        })
        .catch((error) => {
          setActionError(String(error));
        });
    },
    [refreshStatusNow],
  );

  const handleCreateTab = useCallback(() => {
    applyWorkspace(createDocumentTab());
  }, [applyWorkspace]);

  const handleWorkspaceApplied = useCallback(
    (workspace?: DocumentWorkspace) => {
      if (workspace) {
        setStatus((current) => ({ ...current, workspace }));
      }
      refreshStatusNow();
    },
    [refreshStatusNow],
  );

  const handleNewDocument = useCallback(() => {
    setActionError("");
    setActionNotice("");
    newDocument()
      .then((workspace) => {
        setStatus((current) => ({ ...current, workspace }));
        refreshStatusNow();
        setActionNotice(t("file.newDocumentDone"));
      })
      .catch((error) => {
        setActionError(String(error));
      });
  }, [refreshStatusNow, t]);

  const handleFileSaved = useCallback(() => {
    if (closePending) {
      const id = closePending.id;
      setClosePending(null);
      applyWorkspace(closeDocumentTab(id));
    }
  }, [applyWorkspace, closePending]);

  const handleActivateTab = useCallback(
    (id: number) => {
      if (status.workspace.active_id === id) {
        return;
      }
      applyWorkspace(activateDocumentTab(id));
    },
    [applyWorkspace, status.workspace.active_id],
  );

  const handleCloseTab = useCallback(
    (id: number) => {
      const tab = status.workspace.tabs.find((item) => item.id === id);
      if (tab?.dirty) {
        setClosePending({ id, title: tab.title });
        return;
      }
      applyWorkspace(closeDocumentTab(id));
    },
    [applyWorkspace, status.workspace.tabs],
  );

  const handleDiscardClose = useCallback(() => {
    if (!closePending) {
      return;
    }
    const id = closePending.id;
    setClosePending(null);
    applyWorkspace(closeDocumentTab(id));
  }, [applyWorkspace, closePending]);

  const handleSaveAsFromClose = useCallback(() => {
    setFileDialog({ mode: "save" });
  }, []);

  const handleSubmit = useCallback(
    (event?: FormEvent<HTMLFormElement>) => {
      event?.preventDefault();
      sendPrompt(prompt, true);
    },
    [prompt, sendPrompt],
  );

  const handleComposerKeyDown = useCallback(
    (event: KeyboardEvent<HTMLTextAreaElement>) => {
      if (event.key === "Enter" && !event.shiftKey) {
        event.preventDefault();
        sendPrompt(prompt, true);
      }
    },
    [prompt, sendPrompt],
  );

  const lastUserPrompt = useMemo(() => {
    for (let index = timeline.length - 1; index >= 0; index -= 1) {
      const entry = timeline[index];
      if (entry.kind === "user" && entry.body.trim()) {
        return entry.body;
      }
    }
    return "";
  }, [timeline]);

  const handleClearSelection = useCallback(() => {
    clearViewportSelection()
      .then(() => refreshStatusNow())
      .catch((error) => setActionError(String(error)));
  }, [refreshStatusNow]);

  const handleEditRequest = useCallback(() => {
    if (!lastUserPrompt) {
      return;
    }
    setDockTab("agent");
    setPrompt(lastUserPrompt);
    requestAnimationFrame(() => {
      const input = document.querySelector<HTMLTextAreaElement>(".composer-input");
      if (input) {
        input.focus();
        input.setSelectionRange(input.value.length, input.value.length);
      }
    });
  }, [lastUserPrompt]);

  const cadMode = status.cad.active || status.scene.startsWith("cad");
  const activeScene = SCENES.find((item) => item.id === status.scene);
  const sceneTitle = sceneTitleLabel(status.scene, activeScene?.title ?? status.scene_title, t);
  const toolbarTitle = cadMode
    ? status.cad.title || t("app.titleCad")
    : sceneTitle;
  const toolbarSource = cadMode
    ? status.cad.source || status.scene_source
    : activeScene?.source ?? status.scene_source;
  const errorText = actionError || status.error || status.cad.error || "";
  const providerLabel = provider
    ? provider.mode === "openai"
      ? t("provider.openaiLabel", { model: provider.model })
      : t("provider.localFallback")
    : plannerLabel(harness?.runtime.planner ?? "", t);
  const providerChipLabel = provider
    ? provider.mode === "openai"
      ? t("provider.openaiCompatible")
      : t("provider.localFallback")
    : t("provider.modelProvider");
  const providerModel = provider?.mode === "openai" ? provider.model : "";
  const plannerDisplay = plannerLabel(harness?.runtime.planner ?? providerLabel, t);
  const sessionTitle =
    harness?.title && harness.title !== "New session" ? harness.title : t("app.newSession");
  const pendingApprovals = timeline.filter(
    (entry) => entry.kind === "tool" && entry.status === "pending" && entry.approval_id > 0,
  );
  const awaitingApproval = pendingApprovals.length > 0;
  const activeImport =
    status.import && status.import.active ? status.import : null;
  const importLive = activeImport
    ? t("status.importLive", {
        state: activeImport.state,
        stage: activeImport.stage,
      })
    : "";
  const politeAnnouncement = [
    actionNotice,
    importLive,
    sending ? t("app.statusRunning") : t("app.statusIdle"),
  ]
    .filter(Boolean)
    .join(" / ");
  const agentContent = (
    <AgentDockContent
      sessionTitle={sessionTitle}
      plannerDisplay={plannerDisplay}
      turns={harness?.prompt_count ?? 0}
      mode={harness?.mode ?? "build"}
      sending={sending}
      stopping={stopping}
      pendingPlan={Boolean(harness?.pending_plan)}
      awaitingApproval={awaitingApproval}
      exportBusy={exportBusy}
      chatScrollRef={chatScrollRef}
      timeline={timeline}
      editAvailable={Boolean(lastUserPrompt) && !sending}
      approvalBusyId={approvalBusyId}
      planBusy={planBusy}
      pendingApprovals={pendingApprovals}
      rewindPending={rewindPending}
      prompt={prompt}
      activeCheckpoint={activeCheckpoint}
      selectionTarget={status.selection_target ?? null}
      showFoot={timeline.length <= 1}
      egressManifest={egressManifest}
      onOpenHistory={handleOpenHistory}
      onExportConversation={handleExportConversation}
      onModeChange={handleModeChange}
      onApproval={handleApproval}
      onPlanConfirm={handlePlanConfirm}
      onPlanReject={handlePlanReject}
      onRewindCheckpoint={handleRewindCheckpoint}
      onRetryTurn={handleRetryTurn}
      onEditRequest={handleEditRequest}
      onCancelRewind={cancelRewindConfirm}
      onConfirmRewind={confirmRewind}
      onPromptChange={setPrompt}
      onSubmit={handleSubmit}
      onStop={handleStop}
      onClearSelection={handleClearSelection}
      onKeyDown={handleComposerKeyDown}
    />
  );

  return (
    <I18nProvider locale={activeAppearance.locale}>
    <div className="harness">
      <div className="sr-only" role="status" aria-live="polite" aria-atomic="true">
        {politeAnnouncement}
      </div>
      <div className="sr-only" role="alert" aria-live="assertive" aria-atomic="true">
        {actionError}
      </div>
      <Titlebar subtitle={t("app.subtitle")} onOpenHelp={() => setHelpOpen(true)} />

      <div className={`harness-body ${railCollapsed ? "rail-collapsed" : ""}`}>
        <NavRail
          status={status}
          harness={harness}
          sending={sending}
          provider={provider}
          providerLabel={providerLabel}
          providerModel={providerModel}
          providerChipLabel={providerChipLabel}
          cadMode={cadMode}
          collapsed={railCollapsed}
          onNewSession={handleNewSession}
          onNewDocument={handleNewDocument}
          onActivateTab={handleActivateTab}
          onRewindCheckpoint={handleRewindCheckpoint}
          onSendPrompt={sendPrompt}
          onOpenProvider={() => setProviderOpen(true)}
          onOpenAppearance={() => setAppearanceOpen(true)}
          onCollapse={toggleRail}
        />

        <ViewportPane
          status={status}
          cadMode={cadMode}
          toolbarTitle={toolbarTitle}
          toolbarSource={toolbarSource}
          displayMode={displayMode}
          stageRef={stageRef}
          onActivateTab={handleActivateTab}
          onCloseTab={handleCloseTab}
          onCreateTab={handleCreateTab}
          onNewDocument={handleNewDocument}
          onOpenFile={() => setFileDialog({ mode: "open" })}
          onImportFile={() => setFileDialog({ mode: "import" })}
          onSaveProject={() => setFileDialog({ mode: "save" })}
          onExportFile={() => setFileDialog({ mode: "export" })}
          onUndo={handleUndo}
          onRedo={handleRedo}
          onSelectDisplayMode={selectDisplayMode}
          onResetView={resetView}
          onError={setActionError}
        />

        <InspectorDock
          status={status}
          harness={harness}
          tab={dockTab}
          sending={sending}
          agentContent={agentContent}
          errorText={errorText}
          notice={actionNotice}
          onTab={setDockTab}
          onLoadImport={(path) => setFileDialog({ mode: "import", initialFile: path })}
          onDocumentOpened={refreshStatusNow}
          onConvertUnit={handleConvertUnit}
          onRefresh={refreshStatusNow}
          onNotice={(message) => {
            setActionError("");
            setActionNotice(message);
          }}
          onError={(message) => {
            setActionNotice("");
            setActionError(message);
          }}
        />
      </div>

      <StatusBar
        status={status}
        t={t}
        onCancelImport={() => {
          cancelImport().catch((error) => setActionError(String(error)));
        }}
      />

      {fileDialog ? (
        <FileDialog
          mode={fileDialog.mode}
          initialFile={fileDialog.initialFile}
          status={status}
          onClose={() => setFileDialog(null)}
          onWorkspace={handleWorkspaceApplied}
          onSaved={handleFileSaved}
          onNotice={(message) => {
            setActionError("");
            setActionNotice(message);
          }}
          onError={(message) => {
            setActionNotice("");
            setActionError(message);
          }}
        />
      ) : null}

      {closePending && !fileDialog ? (
        <UnsavedCloseDialog
          title={closePending.title}
          onCancel={() => setClosePending(null)}
          onDiscard={handleDiscardClose}
          onSaveAs={handleSaveAsFromClose}
        />
      ) : null}

      <AppDialogs
        providerOpen={providerOpen}
        provider={provider}
        onCloseProvider={() => setProviderOpen(false)}
        onProviderSaved={handleProviderSaved}
        appearanceOpen={appearanceOpen}
        appearance={appearance}
        onCloseAppearance={handleAppearanceClose}
        onAppearanceSave={handleAppearanceSave}
        onAppearancePreview={setAppearancePreview}
        helpOpen={helpOpen}
        harness={harness}
        onCloseHelp={() => setHelpOpen(false)}
        historyOpen={historyOpen}
        sessionHistory={sessionHistory}
        historyBusy={historyBusy}
        historySearchQuery={historySearchQuery}
        historySearchResults={historySearchResults}
        historySearchBusy={historySearchBusy}
        onSearchHistory={handleSearchHistory}
        backups={sessionBackups}
        errorText={actionError}
        notice={actionNotice}
        onBackupHistory={handleBackupSessionDatabase}
        onRestoreBackup={handleRestoreSessionBackup}
        onDeleteBackup={handleDeleteSessionBackup}
        sending={sending}
        onCloseHistory={closeHistory}
        onLoadHistory={loadSessionHistory}
        onArchiveHistory={handleArchiveSession}
        onRestoreHistory={handleRestoreArchivedSession}
        onDeleteHistory={handleDeleteArchivedSession}
        onDeleteActiveHistory={handleDeleteActiveSession}
        onClearHistory={handleClearArchivedSessions}
      />
    </div>
    </I18nProvider>
  );
}

export default App;
