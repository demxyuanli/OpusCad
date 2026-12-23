import { useState, type ReactNode } from "react";

import {
  configureDocumentIntent,
  evaluateDocumentIntent,
  exportEvidenceReport,
} from "./api";
import EvalPanel from "./EvalPanel";
import { useI18n } from "./i18n";
import {
  FolderIcon,
  LayersIcon,
  SlidersIcon,
  SparkIcon,
  TerminalIcon,
} from "./Icons";
import {
  displayModeLabel,
  plannerLabel,
  runtimeValueLabel,
  sceneTitleLabel,
  toolApprovalLabel,
  toolDescriptionLabel,
} from "./labels";
import ParametersPanel from "./ParametersPanel";
import SandboxPanel from "./SandboxPanel";
import { SCENES, type HarnessSnapshot, type ViewportStatus } from "./types";

export type DockTab =
  | "agent"
  | "inspector"
  | "verify"
  | "files"
  | "eval"
  | "runtime";

type InspectorDockProps = {
  status: ViewportStatus;
  harness: HarnessSnapshot | null;
  tab: DockTab;
  sending: boolean;
  agentContent: ReactNode;
  errorText?: string;
  notice?: string;
  onTab: (tab: DockTab) => void;
  onLoadImport: (path: string) => void;
  onDocumentOpened: () => void;
  onConvertUnit: (unit: string) => void;
  onRefresh?: () => void;
  onNotice?: (message: string) => void;
  onError: (message: string) => void;
};

function Property({ label, value, wide }: { label: string; value: string; wide?: boolean }) {
  return (
    <div className={`prop ${wide ? "prop-wide" : ""}`}>
      <span className="prop-label">{label}</span>
      <span className="prop-value">{value}</span>
    </div>
  );
}

function InspectorTab({
  status,
  onConvertUnit,
}: {
  status: ViewportStatus;
  onConvertUnit: (unit: string) => void;
}) {
  const { t } = useI18n();
  const cad = status.cad;
  const cadMode = cad.active || status.scene.startsWith("cad");
  const activeScene = SCENES.find((item) => item.id === status.scene);
  const sceneTitle = cadMode
    ? cad.title || t("inspector.cadBody")
    : sceneTitleLabel(status.scene, activeScene?.title ?? status.scene_title, t);
  const sceneSource = cadMode ? cad.source : activeScene?.source ?? status.scene_source;
  const evidence = status.evidence ?? null;
  const checks = evidence?.geometry.checks ?? [];
  const passedChecks = checks.filter((check) => check.passed).length;
  const intent = evidence?.intent ?? null;
  const intentText = intent
    ? intent.configured
      ? intent.passed
        ? t("evidence.intentPass")
        : t("evidence.intentFail")
      : t("evidence.intentNotConfigured")
    : t("evidence.intentNotConfigured");

  return (
    <div className="inspector-grid">
      <div className="inspector-card">
        <div className="mini-title">{t("inspector.modelTree")}</div>
        <div className="tree">
          <div className="tree-row depth-0">
            <span className="tree-glyph">[]</span>
            <span>{t("inspector.scene")}</span>
            <span className="tree-dim">{status.scene || "example"}</span>
          </div>
          <div className="tree-row depth-1">
            <span className="tree-glyph">-&gt;</span>
            <span>{t("inspector.world")}</span>
          </div>
          {cad.active ? (
            <>
              <div className="tree-row depth-2 is-active">
                <span className="tree-glyph">#</span>
                <span>{t("inspector.cadBody")}</span>
                <span className="tree-tag">dogs / OCCT</span>
              </div>
              <div className="tree-row depth-3">
                <span className="tree-glyph">*</span>
                <span>{cad.shape}</span>
              </div>
              <div className="tree-row depth-3">
                <span className="tree-glyph">*</span>
                <span>{cad.source}</span>
              </div>
              <div className="tree-row depth-3">
                <span className="tree-glyph">*</span>
                <span>{t("inspector.mesh", { value: cad.mesh })}</span>
              </div>
              {status.history.features.map((feature) => (
                <div className="tree-row depth-3" key={feature.index}>
                  <span className="tree-glyph">{feature.index}</span>
                  <span>{feature.label}</span>
                  <span className="tree-tag">{feature.kind}</span>
                </div>
              ))}
            </>
          ) : (
            <div className="tree-row depth-2">
              <span className="tree-glyph">#</span>
              <span>{sceneTitle}</span>
              <span className="tree-tag">{sceneSource}</span>
            </div>
          )}
          <div className="tree-row depth-2">
            <span className="tree-glyph">+</span>
            <span>{t("inspector.cameraLights")}</span>
          </div>
        </div>
      </div>
      <div className="inspector-card">
        <div className="mini-title">{t("inspector.brepProps")}</div>
        {cad.active ? (
          <div className="prop-grid">
            <Property label={t("inspector.shape")} value={cad.shape} wide />
            <Property label={t("inspector.volume")} value={cad.volume.toFixed(3)} />
            <Property label={t("inspector.meshArea")} value={cad.surface_area.toFixed(3)} />
            <Property label={t("inspector.bbox")} value={cad.bbox} />
            <Property label={t("inspector.topology")} value={cad.topology} />
            <Property label={t("inspector.cadMesh")} value={cad.mesh} />
            <Property label={t("inspector.deflection")} value={cad.deflection.toFixed(3)} />
          </div>
        ) : (
          <div className="empty-state">{t("inspector.noCad")}</div>
        )}
        {cad.error ? <div className="inline-error">{cad.error}</div> : null}
      </div>
      <div className="inspector-card">
        <div className="mini-title">{t("evidence.title")}</div>
        {evidence ? (
          <div className="prop-grid">
            <Property
              label={t("evidence.revision")}
              value={`${evidence.document_id}@${evidence.revision_id}`}
              wide
            />
            <Property
              label={t("evidence.source")}
              value={
                evidence.source === "stored"
                  ? t("evidence.sourceStored")
                  : t("evidence.sourceRecomputed")
              }
            />
            <div className="prop prop-wide">
              <span className="prop-label">{t("evidence.convertUnit")}</span>
              <select
                className="prop-select"
                value={evidence.unit}
                title={t("evidence.convertUnitHint")}
                onChange={(event) => onConvertUnit(event.target.value)}
              >
                <option value="mm">mm</option>
                <option value="inch">inch</option>
              </select>
            </div>
            <Property
              label={t("evidence.geometry")}
              value={
                evidence.geometry.passed
                  ? t("evidence.geometryPass", {
                      pass: passedChecks,
                      total: checks.length,
                    })
                  : t("evidence.geometryFail", {
                      fail: checks.length - passedChecks,
                      total: checks.length,
                    })
              }
              wide
            />
            <Property label={t("evidence.intent")} value={intentText} />
            <Property label={t("evidence.kernel")} value={evidence.kernel_version} />
            <Property
              label={t("evidence.createdAt")}
              value={new Date(evidence.created_at).toLocaleString()}
              wide
            />
          </div>
        ) : (
          <div className="empty-state">{t("status.verificationNone")}</div>
        )}
      </div>
    </div>
  );
}

function VerifyTab({
  status,
  onRefresh,
  onNotice,
  onError,
}: {
  status: ViewportStatus;
  onRefresh?: () => void;
  onNotice?: (message: string) => void;
  onError: (message: string) => void;
}) {
  const { t } = useI18n();
  const [busy, setBusy] = useState(false);
  const evidence = status.evidence ?? null;
  const attachTask = () => {
    setBusy(true);
    configureDocumentIntent("north-star")
      .then(async () => {
        await evaluateDocumentIntent();
        onRefresh?.();
      })
      .catch((error) => onError(String(error)))
      .finally(() => setBusy(false));
  };
  const clearTask = () => {
    setBusy(true);
    configureDocumentIntent(null)
      .then(() => onRefresh?.())
      .catch((error) => onError(String(error)))
      .finally(() => setBusy(false));
  };
  const exportReport = () => {
    setBusy(true);
    exportEvidenceReport()
      .then((path) => onNotice?.(t("context.verifyExportDone", { path })))
      .catch((error) => onError(String(error)))
      .finally(() => setBusy(false));
  };
  if (!evidence) {
    return (
      <div className="verify-grid">
        <div className="inspector-card">
          <div className="mini-title">{t("context.tabVerify")}</div>
          <div className="empty-state">{t("context.verifyNoEvidence")}</div>
        </div>
        <div className="inspector-card">
          <div className="mini-title">{t("context.verifyRoadmap")}</div>
          <div className="verify-actions">
            <button type="button" className="prop-select" disabled={busy} onClick={attachTask}>
              {t("context.verifyUseNorthStar")}
            </button>
          </div>
          <div className="empty-state">{t("context.verifyPlaceholder")}</div>
        </div>
      </div>
    );
  }
  const checks = evidence.geometry.checks ?? [];
  const assertions = evidence.intent?.assertions ?? [];
  const measurements = evidence.measurements ?? [];
  return (
    <div className="verify-grid">
      <div className="inspector-card">
        <div className="mini-title">
          {t("inspector.brepProps")} / {t("context.verifyGeometry")}
        </div>
        <div className="prop-grid">
          <Property
            label={t("evidence.revision")}
            value={`${evidence.document_id}@${evidence.revision_id}`}
            wide
          />
          <Property label={t("evidence.unit")} value={evidence.unit} />
          <Property
            label={t("evidence.source")}
            value={
              evidence.source === "stored"
                ? t("evidence.sourceStored")
                : t("evidence.sourceRecomputed")
            }
          />
          <Property
            label={t("evidence.geometry")}
            value={
              evidence.geometry.passed
                ? t("evidence.geometryPass", {
                    pass: checks.filter((check) => check.passed).length,
                    total: checks.length,
                  })
                : t("evidence.geometryFail", {
                    fail: checks.filter((check) => !check.passed).length,
                    total: checks.length,
                  })
            }
            wide
          />
        </div>
        <div className="verify-check-list">
          {checks.map((check) => (
            <div className="verify-check-row" key={`${check.name}-${check.detail}`}>
              <span className={check.passed ? "verify-pass" : "verify-fail"}>
                {check.passed ? "PASS" : "FAIL"}
              </span>
              <span className="verify-check-name">{check.name}</span>
              <span className="verify-check-detail">{check.detail}</span>
            </div>
          ))}
        </div>
      </div>
      <div className="inspector-card">
        <div className="mini-title">{t("context.verifyIntent")}</div>
        <div className="prop-grid">
          <Property
            label={t("context.verifyTask")}
            value={evidence.intent?.task ?? t("context.verifyTaskNone")}
            wide
          />
          <Property
            label={t("evidence.createdAt")}
            value={new Date(evidence.created_at).toLocaleString()}
          />
          <Property label={t("evidence.unit")} value={evidence.unit} />
        </div>
        <div className="verify-actions">
          <button type="button" className="prop-select" disabled={busy} onClick={attachTask}>
            {t("context.verifyUseNorthStar")}
          </button>
          <button type="button" className="prop-select" disabled={busy} onClick={clearTask}>
            {t("context.verifyClearIntent")}
          </button>
          <button type="button" className="prop-select" disabled={busy} onClick={exportReport}>
            {t("context.verifyExport")}
          </button>
        </div>
        {evidence.intent?.configured ? (
          <div className="verify-check-list">
            {assertions.map((item, index) => (
              <div className="verify-assertion" key={`${item.kind}-${index}`}>
                <div className="verify-check-row">
                  <span className={item.passed ? "verify-pass" : "verify-fail"}>
                    {item.passed ? "PASS" : "FAIL"}
                  </span>
                  <span className="verify-check-name">
                    {item.name ?? item.kind}
                    {item.name ? ` (${item.kind})` : ""}
                  </span>
                  <span className="verify-check-detail">
                    {t("context.verifyTolerance")}:{" "}
                    {item.tolerance !== null && item.tolerance !== undefined
                      ? `${item.tolerance} ${item.unit ?? evidence.unit}`
                      : "-"}
                  </span>
                </div>
                <div className="verify-assertion-meta">
                  {t("context.verifyExpected")}: {item.expected} |{" "}
                  {t("context.verifyActual")}: {item.actual}
                </div>
                <div className="verify-assertion-meta">{item.detail}</div>
              </div>
            ))}
          </div>
        ) : (
          <div className="empty-state">{t("context.verifyNone")}</div>
        )}
        <div className="mini-title verify-section-gap">
          {t("context.verifyMeasurements")}
        </div>
        {measurements.length > 0 ? (
          <div className="verify-check-list">
            {measurements.map((item, index) => (
              <div className="verify-measurement" key={`${item.name}-${index}`}>
                <div className="verify-measurement-head">
                  <span className="verify-check-name">{item.name}</span>
                  <span className="verify-check-detail">
                    {item.value} {item.unit}
                  </span>
                </div>
                <div className="verify-assertion-meta">
                  {t("context.verifyMeasureMethod")}: {item.method}
                  {item.expected !== null && item.expected !== undefined
                    ? ` | ${t("context.verifyMeasureExpected")}: ${item.expected}${
                        item.tolerance !== null && item.tolerance !== undefined
                          ? ` +/- ${item.tolerance}`
                          : ""
                      } ${item.unit}`
                    : ""}
                </div>
              </div>
            ))}
          </div>
        ) : (
          <div className="empty-state">{t("context.verifyMeasureEmpty")}</div>
        )}
        <div className="verify-placeholder">{t("context.verifyPlaceholder")}</div>
      </div>
    </div>
  );
}

function RuntimeTab({ status, harness }: { status: ViewportStatus; harness: HarnessSnapshot | null }) {
  const { t } = useI18n();
  const runtime = harness?.runtime;
  const tools = harness?.tools ?? [];
  return (
    <div className="runtime-grid">
      <div className="inspector-card">
        <div className="mini-title">{t("inspector.runtimeTitle")}</div>
        <div className="runtime-props">
          <Property label={t("runtime.agent")} value={runtime?.agent ?? "local-cad-agent"} />
          <Property
            label={t("runtime.planner")}
            value={runtime ? plannerLabel(runtime.planner, t) : t("provider.notConfigured")}
          />
          <Property label={t("runtime.kernel")} value={runtime?.kernel ?? "dogs / OCCT Rust port"} />
          <Property label={t("runtime.renderer")} value={runtime?.renderer ?? "rustcoin3d / wgpu 30"} />
          <Property
            label={t("runtime.sandbox")}
            value={
              runtime
                ? runtimeValueLabel(runtime.sandbox, t)
                : t("runtime.inProcessTools")
            }
          />
          <Property
            label={t("runtime.sessions")}
            value={runtime ? runtimeValueLabel(runtime.sessions, t) : t("runtime.inMemory")}
          />
        </div>
        <div className="runtime-divider" />
        <div className="runtime-props">
          <Property label={t("runtime.surface")} value={`${status.width} x ${status.height}`} />
          <Property label={t("runtime.frames")} value={String(status.frame_count)} />
          <Property
            label={t("runtime.displayMode")}
            value={displayModeLabel(status.display_mode, t)}
          />
          <Property
            label={t("runtime.gpuAdapter")}
            value={status.adapter || t("runtime.initializing")}
          />
          <Property
            label={t("runtime.selection")}
            value={status.selection || t("runtime.none")}
            wide
          />
        </div>
      </div>
      <div className="inspector-card tools-card">
        <div className="mini-title">
          {t("inspector.toolRegistry")} <span className="count-pill">{tools.length}</span>
        </div>
        <div className="tool-list">
          {tools.map((tool) => (
            <div className="tool-row" key={tool.name}>
              <div className="tool-row-main">
                <code>{tool.name}</code>
                <span className="approval-pill">{toolApprovalLabel(tool.approval, t)}</span>
              </div>
              <div className="tool-row-desc">
                {toolDescriptionLabel(tool.name, tool.description, t)}
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

const DOCK_ADVANCED_KEY = "opuscad.dock.advanced.v1";
const LEGACY_DOCK_ADVANCED_KEY = "3dexplorer.dock.advanced.v1";

function InspectorDock({
  status,
  harness,
  tab,
  sending,
  agentContent,
  errorText,
  notice,
  onTab,
  onLoadImport,
  onDocumentOpened,
  onConvertUnit,
  onRefresh,
  onNotice,
  onError,
}: InspectorDockProps) {
  const { t } = useI18n();
  const [developer, setDeveloper] = useState(
    () =>
      typeof localStorage !== "undefined" &&
      (localStorage.getItem(DOCK_ADVANCED_KEY) ??
        localStorage.getItem(LEGACY_DOCK_ADVANCED_KEY)) === "1",
  );
  const advancedTab = tab === "eval" || tab === "runtime";
  const effectiveTab = !developer && advancedTab ? "agent" : tab;

  const toggleDeveloper = () => {
    setDeveloper((prev) => {
      const next = !prev;
      try {
        localStorage.setItem(DOCK_ADVANCED_KEY, next ? "1" : "0");
      } catch {
        // localStorage may be unavailable; the in-memory toggle still applies.
      }
      if (!next && advancedTab) {
        onTab("agent");
      }
      return next;
    });
  };

  return (
    <aside className="dock context-dock" aria-label={t("context.workspace")}>
      <div className="dock-tabs" role="tablist">
        <button
          type="button"
          role="tab"
          aria-selected={effectiveTab === "agent"}
          className={`dock-tab ${effectiveTab === "agent" ? "active" : ""}`}
          onClick={() => onTab("agent")}
        >
          <SparkIcon size={12} /> {t("context.tabAgent")}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={effectiveTab === "inspector"}
          className={`dock-tab ${effectiveTab === "inspector" ? "active" : ""}`}
          onClick={() => onTab("inspector")}
        >
          <LayersIcon size={12} /> {t("context.tabInspector")}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={effectiveTab === "verify"}
          className={`dock-tab ${effectiveTab === "verify" ? "active" : ""}`}
          onClick={() => onTab("verify")}
        >
          <SlidersIcon size={12} /> {t("context.tabVerify")}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={effectiveTab === "files"}
          className={`dock-tab ${effectiveTab === "files" ? "active" : ""}`}
          onClick={() => onTab("files")}
        >
          <FolderIcon size={12} /> {t("context.tabFiles")}
        </button>
        {developer ? (
          <>
            <button
              type="button"
              role="tab"
              aria-selected={effectiveTab === "eval"}
              className={`dock-tab ${effectiveTab === "eval" ? "active" : ""}`}
              onClick={() => onTab("eval")}
            >
              <SparkIcon size={12} /> {t("inspector.tabEval")}
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={effectiveTab === "runtime"}
              className={`dock-tab ${effectiveTab === "runtime" ? "active" : ""}`}
              onClick={() => onTab("runtime")}
            >
              <TerminalIcon size={12} /> {t("inspector.tabRuntime")}
            </button>
          </>
        ) : null}
        <div className="dock-spacer" />
        <button
          type="button"
          className={`dock-tab dock-tab-advanced ${developer ? "active" : ""}`}
          onClick={toggleDeveloper}
          title={t("inspector.developer")}
          aria-pressed={developer}
        >
          <TerminalIcon size={12} /> {t("inspector.developer")}
        </button>
      </div>
      {errorText ? <div className="context-banner error">{errorText}</div> : null}
      {notice ? <div className="context-banner notice">{notice}</div> : null}
      {effectiveTab === "agent" ? (
        <div className="dock-body dock-body-agent">
          <div className="context-agent agent-pane">{agentContent}</div>
        </div>
      ) : (
        <div className="dock-body">
          {effectiveTab === "inspector" ? (
            <div className="inspector-stack">
              <InspectorTab status={status} onConvertUnit={onConvertUnit} />
              <ParametersPanel status={status} onError={onError} />
            </div>
          ) : null}
          {effectiveTab === "verify" ? (
            <VerifyTab
              status={status}
              onRefresh={onRefresh}
              onNotice={onNotice}
              onError={onError}
            />
          ) : null}
          {effectiveTab === "files" ? (
            <SandboxPanel
              sending={sending}
              onLoadImport={onLoadImport}
              onDocumentOpened={onDocumentOpened}
              onError={onError}
            />
          ) : null}
          {developer && effectiveTab === "eval" ? <EvalPanel onError={onError} /> : null}
          {developer && effectiveTab === "runtime" ? (
            <RuntimeTab status={status} harness={harness} />
          ) : null}
        </div>
      )}
    </aside>
  );
}

export default InspectorDock;
