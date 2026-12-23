import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { FormEvent, KeyboardEvent } from "react";
import { listen } from "@tauri-apps/api/event";

import {
  activateDocumentTab,
  closeDocumentTab,
  confirmPlan,
  confirmToolCall,
  createDocumentTab,
  exportConversationMarkdown,
  getHarnessState,
  getProviderConfig,
  getViewportStatus,
  newSession,
  redoDocument,
  rejectPlan,
  resetCamera,
  rewindCheckpoint,
  setAgentMode as setAgentModeRequest,
  setDisplayMode as setDisplayModeRequest,
  submitPrompt,
  undoDocument,
} from "./api";
import AgentComposer from "./AgentComposer";
import AgentHeader from "./AgentHeader";
import AppDialogs from "./AppDialogs";
import { applyAppearance, loadAppearance, saveAppearance, type AppearanceSettings as AppearanceState } from "./appearance";
import ApprovalInbox from "./ApprovalInbox";
import ChatTimeline from "./ChatTimeline";
import DocumentTabBar from "./DocumentTabBar";
import { createTranslator, I18nProvider } from "./i18n";
import InspectorDock, { type DockTab } from "./InspectorDock";
import { plannerLabel, sceneTitleLabel } from "./labels";
import NavRail, { loadRailCollapsed, saveRailCollapsed } from "./NavRail";
import StatusBar from "./StatusBar";
import Titlebar from "./Titlebar";
import { useSessionHistory } from "./useSessionHistory";
import { useViewportRect } from "./useViewportRect";
import { findLatestVerification } from "./verification";
import ViewportToolbar from "./ViewportToolbar";
import {
  EMPTY_STATUS,
  SCENES,
  type HarnessEventPayload,
  type HarnessSnapshot,
  type PublicProviderConfig,
  type ViewportStatus,
} from "./types";

function App() {
  const chatScrollRef = useRef<HTMLDivElement | null>(null);
  const sendingRef = useRef(false);
  const [status, setStatus] = useState<ViewportStatus>(EMPTY_STATUS);
  const [harness, setHarness] = useState<HarnessSnapshot | null>(null);
  const [displayMode, setDisplayMode] = useState("shaded_with_edges");
  const [dockTab, setDockTab] = useState<DockTab>("inspector");
  const [actionError, setActionError] = useState("");
  const [actionNotice, setActionNotice] = useState("");
  const [exportBusy, setExportBusy] = useState(false);
  const [prompt, setPrompt] = useState("");
  const [sending, setSending] = useState(false);
  const [provider, setProvider] = useState<PublicProviderConfig | null>(null);
  const [providerOpen, setProviderOpen] = useState(false);
  const [appearance, setAppearance] = useState<AppearanceState>(() => loadAppearance());
  const [appearancePreview, setAppearancePreview] = useState<AppearanceState | null>(null);
  const [appearanceOpen, setAppearanceOpen] = useState(false);
  const [helpOpen, setHelpOpen] = useState(false);
  const [approvalBusyId, setApprovalBusyId] = useState<number | null>(null);
  const [planBusy, setPlanBusy] = useState(false);
  const [railCollapsed, setRailCollapsed] = useState<boolean>(() => loadRailCollapsed());
  const activeAppearance = appearancePreview ?? appearance;
  const t = useMemo(() => createTranslator(activeAppearance.locale), [activeAppearance.locale]);
  const applySnapshot = useCallback((next: HarnessSnapshot) => {
    setHarness(next);
    sendingRef.current = next.busy;
    setSending(next.busy);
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
  const overlayOpen = providerOpen || appearanceOpen || helpOpen || historyOpen;
  const { stageRef } = useViewportRect(overlayOpen);
  const timeline = useMemo(() => harness?.timeline ?? [], [harness]);
  const latestSeal = useMemo(() => findLatestVerification(timeline), [timeline]);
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
      const snapshot = event.payload.snapshot;
      setHarness(snapshot);
      sendingRef.current = snapshot.busy;
      setSending(snapshot.busy);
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
  }, []);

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
    if (element) {
      element.scrollTop = element.scrollHeight;
    }
  }, [harness?.timeline]);

  const sendPrompt = useCallback((text: string, clearComposer = false) => {
    const trimmed = text.trim();
    if (!trimmed || sendingRef.current) {
      return;
    }
    sendingRef.current = true;
    setSending(true);
    setActionError("");
    setActionNotice("");
    submitPrompt(trimmed)
      .then(() => {
        if (clearComposer) {
          setPrompt("");
        }
      })
      .catch((error) => {
        sendingRef.current = false;
        setSending(false);
        setActionError(String(error));
        console.error("submit_prompt failed", error);
      });
  }, []);

  const handleExportConversation = useCallback(() => {
    if (exportBusy) {
      return;
    }
    setExportBusy(true);
    setActionError("");
    setActionNotice("");
    exportConversationMarkdown()
      .then((result) => {
        setActionNotice(
          t("app.exportDone", {
            path: result.relative_path,
            bytes: result.bytes,
          }),
        );
      })
      .catch((error) => {
        setActionError(String(error));
        console.error("export_conversation_markdown failed", error);
      })
      .finally(() => setExportBusy(false));
  }, [exportBusy, t]);

  const handleNewSession = useCallback(() => {
    if (sendingRef.current) {
      return;
    }
    setActionError("");
    setActionNotice("");
    newSession()
      .then((next) => {
        setHarness(next);
        sendingRef.current = next.busy;
        setSending(next.busy);
        refreshAfterNewSession();
      })
      .catch((error) => {
        setActionError(String(error));
        console.error("new_session failed", error);
      });
  }, [refreshAfterNewSession]);

  const handleApproval = useCallback(
    (approvalId: number, approved: boolean) => {
      setApprovalBusyId(approvalId);
      setActionError("");
      confirmToolCall(approvalId, approved)
        .then((resolved) => {
          if (!resolved) {
            setActionError(t("app.approvalStale"));
          }
        })
        .catch((error) => {
          setActionError(String(error));
          console.error("confirm_tool_call failed", error);
        })
        .finally(() => {
          setApprovalBusyId((current) => (current === approvalId ? null : current));
        });
    },
    [t],
  );

  const handleModeChange = useCallback(
    (mode: string) => {
      if (sendingRef.current) {
        return;
      }
      setActionError("");
      setAgentModeRequest(mode)
        .then((next) => {
          setHarness(next);
        })
        .catch((error) => {
          setActionError(String(error));
          console.error("set_agent_mode failed", error);
        });
    },
    [],
  );

  const handlePlanConfirm = useCallback(() => {
    if (sendingRef.current) {
      return;
    }
    setPlanBusy(true);
    setActionError("");
    sendingRef.current = true;
    setSending(true);
    confirmPlan()
      .then((next) => {
        setHarness(next);
      })
      .catch((error) => {
        sendingRef.current = false;
        setSending(false);
        setActionError(String(error));
        console.error("confirm_plan failed", error);
      })
      .finally(() => setPlanBusy(false));
  }, []);

  const handlePlanReject = useCallback(() => {
    if (sendingRef.current) {
      return;
    }
    setPlanBusy(true);
    setActionError("");
    rejectPlan()
      .then((next) => applySnapshot(next))
      .catch((error) => {
        setActionError(String(error));
        console.error("reject_plan failed", error);
      })
      .finally(() => setPlanBusy(false));
  }, [applySnapshot]);

  const handleRewindCheckpoint = useCallback(
    (checkpointId: string) => {
      if (sendingRef.current) {
        return;
      }
      setActionError("");
      rewindCheckpoint(checkpointId)
        .then((next) => {
          applySnapshot(next);
          getViewportStatus()
            .then((statusNext) => setStatus(statusNext))
            .catch((error) => console.error("get_viewport_status failed", error));
        })
        .catch((error) => {
          setActionError(String(error));
          console.error("rewind_checkpoint failed", error);
        });
    },
    [applySnapshot],
  );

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
    if (sendingRef.current) {
      return;
    }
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
      if (sendingRef.current) {
        return;
      }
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

  const handleCreateTab = useCallback(() => {
    applyWorkspace(createDocumentTab());
  }, [applyWorkspace]);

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
      applyWorkspace(closeDocumentTab(id));
    },
    [applyWorkspace],
  );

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

  return (
    <I18nProvider locale={activeAppearance.locale}>
    <div className="harness">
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
          onSendPrompt={sendPrompt}
          onOpenProvider={() => setProviderOpen(true)}
          onOpenAppearance={() => setAppearanceOpen(true)}
          onCollapse={toggleRail}
        />

        <section className="agent-pane">
          <AgentHeader
            sessionTitle={sessionTitle}
            plannerDisplay={plannerDisplay}
            turns={harness?.prompt_count ?? 0}
            mode={harness?.mode ?? "build"}
            sending={sending}
            pendingPlan={Boolean(harness?.pending_plan)}
            awaitingApproval={awaitingApproval}
            exportBusy={exportBusy}
            onOpenHistory={handleOpenHistory}
            onExportConversation={handleExportConversation}
            onModeChange={handleModeChange}
          />

          <ChatTimeline
            scrollRef={chatScrollRef}
            timeline={timeline}
            sending={sending}
            approvalBusyId={approvalBusyId}
            planBusy={planBusy}
            onApproval={handleApproval}
            onPlanConfirm={handlePlanConfirm}
            onPlanReject={handlePlanReject}
            onRewindCheckpoint={handleRewindCheckpoint}
          />

          {errorText ? <div className="agent-error">{errorText}</div> : null}
          {actionNotice ? <div className="agent-notice">{actionNotice}</div> : null}

          <ApprovalInbox
            entries={pendingApprovals}
            approvalBusyId={approvalBusyId}
            onApproval={handleApproval}
          />

          <AgentComposer
            prompt={prompt}
            sending={sending}
            activeCheckpoint={activeCheckpoint}
            showFoot={timeline.length <= 1}
            onPromptChange={setPrompt}
            onSubmit={handleSubmit}
            onKeyDown={handleComposerKeyDown}
          />
        </section>

        <main className="viewport-pane">
          <DocumentTabBar
            workspace={status.workspace}
            disabled={sending || status.workspace.tabs.length === 0}
            onActivate={handleActivateTab}
            onCreate={handleCreateTab}
            onClose={handleCloseTab}
          />
          <ViewportToolbar
            cadMode={cadMode}
            cadActive={status.cad.active}
            title={toolbarTitle}
            source={toolbarSource}
            displayMode={displayMode}
            canUndo={status.history.can_undo}
            canRedo={status.history.can_redo}
            sending={sending}
            onUndo={handleUndo}
            onRedo={handleRedo}
            onSelectDisplayMode={selectDisplayMode}
            onResetView={resetView}
          />

          <div className="viewport-stage">
            <div ref={stageRef} className="stage-surface" />
          </div>

          <InspectorDock
            status={status}
            harness={harness}
            tab={dockTab}
            sending={sending}
            onTab={setDockTab}
            onSendPrompt={sendPrompt}
            onError={setActionError}
          />
        </main>
      </div>

      <StatusBar status={status} latestSeal={latestSeal} t={t} />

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
