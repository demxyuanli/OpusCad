import { CAD_MODELS, CAD_PROMPTS } from "./cad";
import { tr, useI18n, type MessageKey } from "./i18n";
import { CubeIcon, LayersIcon, PanelLeftIcon, PlusIcon, SlidersIcon } from "./Icons";
import {
  SCENES,
  type HarnessSnapshot,
  type PublicProviderConfig,
  type ViewportStatus,
} from "./types";

export const RAIL_STORAGE_KEY = "opuscad.rail.collapsed.v1";
const LEGACY_RAIL_STORAGE_KEY = "3dexplorer.rail.collapsed.v1";

export function loadRailCollapsed(): boolean {
  try {
    const value =
      window.localStorage.getItem(RAIL_STORAGE_KEY) ??
      window.localStorage.getItem(LEGACY_RAIL_STORAGE_KEY);
    return value === "1";
  } catch {
    return false;
  }
}

export function saveRailCollapsed(collapsed: boolean): void {
  try {
    window.localStorage.setItem(RAIL_STORAGE_KEY, collapsed ? "1" : "0");
  } catch {
    // Storage may be unavailable; the toggle still applies for this session.
  }
}

const QUICK_PROMPTS: { labelKey: MessageKey; prompt: string }[] = [
  { labelKey: "quick.box", prompt: CAD_PROMPTS.box },
  { labelKey: "quick.cylinder", prompt: CAD_PROMPTS.cylinder },
  { labelKey: "quick.plateHole", prompt: CAD_PROMPTS.plate_hole },
  { labelKey: "quick.torus", prompt: CAD_PROMPTS.torus },
  { labelKey: "quick.cutCylinder", prompt: "Cut a cylinder radius 0.8 height 4 offset 2 1.5 0" },
  { labelKey: "quick.filletEdge", prompt: "Fillet edge 0 radius 0.2" },
  { labelKey: "quick.exportStep", prompt: "Export STEP as model" },
  { labelKey: "quick.showHistory", prompt: "Show history" },
  { labelKey: "quick.wireframe", prompt: "Switch to wireframe" },
  { labelKey: "quick.resetCamera", prompt: "Reset camera" },
];

type NavRailProps = {
  status: ViewportStatus;
  harness: HarnessSnapshot | null;
  sending: boolean;
  provider: PublicProviderConfig | null;
  providerLabel: string;
  providerModel: string;
  providerChipLabel: string;
  cadMode: boolean;
  collapsed: boolean;
  onNewSession: () => void;
  onNewDocument: () => void;
  onActivateTab: (id: number) => void;
  onRewindCheckpoint: (id: string) => void;
  onSendPrompt: (prompt: string) => void;
  onOpenProvider: () => void;
  onOpenAppearance: () => void;
  onCollapse: () => void;
};

function NavRail({
  status,
  harness,
  sending,
  provider,
  providerLabel,
  providerModel,
  providerChipLabel,
  cadMode,
  collapsed,
  onNewSession,
  onNewDocument,
  onActivateTab,
  onRewindCheckpoint,
  onSendPrompt,
  onOpenProvider,
  onOpenAppearance,
  onCollapse,
}: NavRailProps) {
  const { t } = useI18n();
  if (collapsed) {
    return (
      <aside
        className="nav-rail nav-rail-compact"
        aria-label={t("nav.compactRail")}
      >
        <div className="rail-compact-top">
          <button
            type="button"
            className="rail-icon-button rail-icon-primary"
            onClick={onNewSession}
            disabled={sending}
            title={t("app.newSession")}
            aria-label={t("app.newSession")}
          >
            <PlusIcon size={15} />
          </button>
          <button
            type="button"
            className="rail-icon-button"
            onClick={onCollapse}
            title={t("app.showSidebar")}
            aria-label={t("app.showSidebar")}
          >
            <PanelLeftIcon size={15} />
          </button>
        </div>
        <div className="rail-compact-divider" />
        <div className="rail-compact-group" role="group" aria-label={t("nav.primitives")}>
          {CAD_MODELS.map((model) => {
            const label = tr(t, `cad.model.${model.id}`, model.title);
            const active = cadMode && status.cad.kind === model.id;
            return (
              <button
                key={model.id}
                type="button"
                className={`rail-icon-button ${active ? "active" : ""}`}
                onClick={() => onSendPrompt(CAD_PROMPTS[model.id])}
                title={label}
                aria-label={label}
                aria-pressed={active}
              >
                <CubeIcon size={14} />
              </button>
            );
          })}
        </div>
        <div className="rail-compact-divider" />
        <div className="rail-compact-group" role="group" aria-label={t("nav.scenes")}>
          {SCENES.map((scene) => {
            const label = tr(t, `scene.${scene.id}.title`, scene.title);
            const active = status.scene === scene.id;
            return (
              <button
                key={scene.id}
                type="button"
                className={`rail-icon-button ${active ? "active" : ""}`}
                onClick={() => onSendPrompt(scene.prompt)}
                title={label}
                aria-label={label}
                aria-pressed={active}
              >
                <LayersIcon size={14} />
              </button>
            );
          })}
        </div>
        <div className="rail-compact-spacer" />
        <div className="rail-compact-divider" />
        <div className="rail-compact-group">
          <button
            type="button"
            className="rail-icon-button rail-icon-provider"
            onClick={onOpenProvider}
            title={t("nav.providerTitle")}
            aria-label={t("nav.provider")}
          >
            <span className={`dot ${provider?.mode === "openai" ? "live" : "warn"}`} />
          </button>
          <button
            type="button"
            className="rail-icon-button"
            onClick={onOpenAppearance}
            title={t("nav.settingsTitle")}
            aria-label={t("nav.settings")}
          >
            <SlidersIcon size={14} />
          </button>
        </div>
      </aside>
    );
  }
  return (
    <aside className="nav-rail">
      <div className="rail-top">
        <button type="button" className="new-session" onClick={onNewSession} disabled={sending}>
          <PlusIcon size={14} /> {t("app.newSession")}
        </button>
        <button
          type="button"
          className="rail-collapse"
          onClick={onCollapse}
          title={t("sidebar.hide")}
          aria-label={t("sidebar.hide")}
        >
          <PanelLeftIcon size={14} />
        </button>
      </div>

      <div className="rail-section">
        <div className="rail-title-row">
          <span className="rail-title">{t("rail.documents")}</span>
          <button
            type="button"
            className="rail-mini-button"
            onClick={onNewDocument}
            title={t("file.newDocumentTitle")}
          >
            {t("rail.newDocument")}
          </button>
        </div>
        <div className="rail-doc-list">
          {status.workspace.tabs.map((tab) => (
            <button
              key={tab.id}
              type="button"
              className={`rail-doc-row ${tab.active ? "active" : ""}`}
              onClick={() => onActivateTab(tab.id)}
              title={t("tabs.tooltip", {
                title: tab.title,
                features: t("tabs.featureCount", { count: tab.feature_count }),
              })}
            >
              <span className={`document-tab-dot ${tab.has_document ? "filled" : ""}`} />
              <span className="rail-doc-title">{tab.title}</span>
              {tab.dirty ? (
                <span className="rail-doc-dirty" title={t("tabs.unsaved")}>
                  *
                </span>
              ) : null}
            </button>
          ))}
        </div>
      </div>

      <div className="rail-section">
        <div className="rail-title">{t("rail.features")}</div>
        <div className="rail-tree">
          {status.history.features.length > 0 ? (
            status.history.features.map((feature) => (
              <div className="rail-feature-row" key={feature.index}>
                <span className="rail-feature-index">{feature.index}</span>
                <span className="rail-feature-label">{feature.label}</span>
                <span className="rail-feature-kind">{feature.kind}</span>
              </div>
            ))
          ) : (
            <div className="rail-empty">{t("rail.noFeatures")}</div>
          )}
        </div>
      </div>

      <div className="rail-section">
        <div className="rail-title">{t("rail.checkpoints")}</div>
        <div className="rail-checkpoint-list">
          {harness?.checkpoints && harness.checkpoints.length > 0 ? (
            harness.checkpoints.map((checkpoint) => (
              <button
                key={checkpoint.id}
                type="button"
                className="rail-checkpoint-row"
                onClick={() => onRewindCheckpoint(checkpoint.id)}
                disabled={sending}
                title={`${checkpoint.label} (${checkpoint.id})`}
              >
                <span className="rail-checkpoint-label">{checkpoint.label}</span>
                <span className="rail-checkpoint-meta">
                  {t("rail.checkpointMeta", { turn: checkpoint.turn })}
                </span>
              </button>
            ))
          ) : (
            <div className="rail-empty">{t("rail.noCheckpoints")}</div>
          )}
        </div>
      </div>

      <div className="rail-section">
        <div className="rail-title">{t("nav.promptStarters")}</div>
        <div className="quick-list">
          {QUICK_PROMPTS.map((item) => (
            <button
              key={item.labelKey}
              type="button"
              className="quick-prompt"
              onClick={() => onSendPrompt(item.prompt)}
            >
              <span className="quick-dot" />
              <span>{t(item.labelKey)}</span>
            </button>
          ))}
        </div>
      </div>

      <div className="rail-section">
        <div className="rail-title">{t("nav.primitives")}</div>
        <div className="rail-models">
          {CAD_MODELS.map((model) => (
            <button
              key={model.id}
              type="button"
              className={`rail-model ${
                cadMode && status.cad.kind === model.id ? "active" : ""
              }`}
              onClick={() => onSendPrompt(CAD_PROMPTS[model.id])}
              title={model.source}
            >
              {tr(t, `cad.model.${model.id}`, model.title)}
            </button>
          ))}
        </div>
      </div>

      <div className="rail-section">
        <div className="rail-title">{t("nav.scenes")}</div>
        <div className="quick-list">
          {SCENES.map((scene) => (
            <button
              key={scene.id}
              type="button"
              className={`quick-prompt ${status.scene === scene.id ? "active" : ""}`}
              onClick={() => onSendPrompt(scene.prompt)}
            >
              <span className="quick-dot" />
              <span>{tr(t, `scene.${scene.id}.title`, scene.title)}</span>
            </button>
          ))}
        </div>
      </div>

      <div className="rail-footer">
        <div className="rail-actions">
          <button
            type="button"
            className="rail-action"
            onClick={onOpenProvider}
            title={t("nav.providerTitle")}
          >
            <span className={`dot ${provider?.mode === "openai" ? "live" : "warn"}`} />
            <span className="rail-action-label">{t("nav.provider")}</span>
            <span className="rail-action-value" title={providerLabel}>
              {providerModel || providerChipLabel}
            </span>
          </button>
          <button
            type="button"
            className="rail-action"
            onClick={onOpenAppearance}
            title={t("nav.settingsTitle")}
          >
            <SlidersIcon size={13} />
            <span className="rail-action-label">{t("nav.settings")}</span>
          </button>
        </div>
        <div className="rail-runtime">
          <span className="chip">dogs / OCCT</span>
          <span className="chip">rustcoin3d</span>
          <span className="chip">wgpu 30</span>
        </div>
        <div className="rail-status-row">
          <span>{t("nav.tools")}</span>
          <span>{t("nav.toolsRegistered", { count: harness?.tools.length ?? 0 })}</span>
        </div>
        <div className="rail-status-row">
          <span>{t("nav.planner")}</span>
          <span className="rail-value" title={providerLabel}>
            {providerLabel}
          </span>
        </div>
        <div className="rail-status-row">
          <span>{t("nav.sandbox")}</span>
          <span title={t("nav.sandboxTitle")}>{t("nav.sandboxValue")}</span>
        </div>
        <div className="rail-status-row">
          <span>{t("nav.renderer")}</span>
          <span className={status.running ? "ok" : "pending"}>
            {status.running ? t("nav.running") : t("nav.starting")}
          </span>
        </div>
      </div>
    </aside>
  );
}

export default NavRail;
