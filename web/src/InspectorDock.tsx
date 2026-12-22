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

export type DockTab = "inspector" | "parameters" | "workspace" | "eval" | "runtime";

type InspectorDockProps = {
  status: ViewportStatus;
  harness: HarnessSnapshot | null;
  tab: DockTab;
  sending: boolean;
  onTab: (tab: DockTab) => void;
  onSendPrompt: (prompt: string) => void;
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

function InspectorTab({ status }: { status: ViewportStatus }) {
  const { t } = useI18n();
  const cad = status.cad;
  const cadMode = cad.active || status.scene.startsWith("cad");
  const activeScene = SCENES.find((item) => item.id === status.scene);
  const sceneTitle = cadMode
    ? cad.title || t("inspector.cadBody")
    : sceneTitleLabel(status.scene, activeScene?.title ?? status.scene_title, t);
  const sceneSource = cadMode ? cad.source : activeScene?.source ?? status.scene_source;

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

function InspectorDock({
  status,
  harness,
  tab,
  sending,
  onTab,
  onSendPrompt,
  onError,
}: InspectorDockProps) {
  const { t } = useI18n();
  return (
    <section className="dock">
      <div className="dock-tabs">
        <button
          type="button"
          className={`dock-tab ${tab === "inspector" ? "active" : ""}`}
          onClick={() => onTab("inspector")}
        >
          <LayersIcon size={13} /> {t("inspector.tabInspector")}
        </button>
        <button
          type="button"
          className={`dock-tab ${tab === "parameters" ? "active" : ""}`}
          onClick={() => onTab("parameters")}
        >
          <SlidersIcon size={13} /> {t("inspector.tabParameters")}
        </button>
        <button
          type="button"
          className={`dock-tab ${tab === "workspace" ? "active" : ""}`}
          onClick={() => onTab("workspace")}
        >
          <FolderIcon size={13} /> {t("inspector.tabWorkspace")}
        </button>
        <button
          type="button"
          className={`dock-tab ${tab === "eval" ? "active" : ""}`}
          onClick={() => onTab("eval")}
        >
          <SparkIcon size={13} /> {t("inspector.tabEval")}
        </button>
        <button
          type="button"
          className={`dock-tab ${tab === "runtime" ? "active" : ""}`}
          onClick={() => onTab("runtime")}
        >
          <TerminalIcon size={13} /> {t("inspector.tabRuntime")}
        </button>
        <div className="dock-spacer" />
        <div className="dock-hint">{t("inspector.dockHint")}</div>
      </div>
      <div className="dock-body">
        {tab === "inspector" ? <InspectorTab status={status} /> : null}
        {tab === "parameters" ? <ParametersPanel status={status} onError={onError} /> : null}
        {tab === "workspace" ? (
          <SandboxPanel
            sending={sending}
            onSendPrompt={onSendPrompt}
            onError={onError}
          />
        ) : null}
        {tab === "eval" ? <EvalPanel onError={onError} /> : null}
        {tab === "runtime" ? <RuntimeTab status={status} harness={harness} /> : null}
      </div>
    </section>
  );
}

export default InspectorDock;
