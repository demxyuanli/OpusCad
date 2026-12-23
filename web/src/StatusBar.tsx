import { displayModeLabel } from "./labels";
import type { TranslateFn } from "./i18n";
import type { ViewportStatus } from "./types";

type StatusBarProps = {
  status: ViewportStatus;
  t: TranslateFn;
  onCancelImport?: () => void;
};

export default function StatusBar({ status, t, onCancelImport }: StatusBarProps) {
  const importState = status.import;
  const showImport =
    importState !== undefined &&
    importState.state !== "" &&
    importState.state !== "idle";
  const evidence = status.evidence ?? null;
  const measurement = (name: string) =>
    evidence?.measurements.find((item) => item.name === name)?.value;
  const volume = evidence ? measurement("volume") : undefined;
  const area = evidence ? measurement("surface_area") : undefined;
  const statusVolume = status.cad.active
    ? status.cad.volume.toFixed(3)
    : volume !== undefined
      ? volume.toFixed(3)
      : "";
  const statusArea = status.cad.active
    ? status.cad.surface_area.toFixed(3)
    : area !== undefined
      ? area.toFixed(3)
      : "";
  const checks = evidence?.geometry.checks ?? [];
  const totalChecks = checks.length;
  const passedChecks = checks.filter((check) => check.passed).length;
  const sealClass = evidence ? (evidence.geometry.passed ? "is-pass" : "is-fail") : "is-none";
  const sourceLabel = evidence
    ? t(evidence.source === "stored" ? "status.evidenceStored" : "status.evidenceRecomputed")
    : "";
  const sealText = evidence
    ? evidence.geometry.passed
      ? `${t("status.verificationPass", { pass: passedChecks, total: totalChecks })} - ${sourceLabel}`
      : `${t("status.verificationFail", { fail: totalChecks - passedChecks, total: totalChecks })} - ${sourceLabel}`
    : t("status.verificationNone");

  return (
    <footer className="statusbar">
      <div className="status-left">
        <span className={`dot ${status.running ? "live" : "warn"}`} />
        <span>{status.running ? t("status.rendererRunning") : t("status.rendererStarting")}</span>
        <span className="sep" />
        <span className="status-metric">
          {t("status.frames", { count: status.frame_count })}
        </span>
        <span className="sep" />
        <span className="status-metric">
          {t("status.surface", { width: status.width, height: status.height })}
        </span>
        <span className="sep" />
        <span className="status-metric">
          {t("status.triangles", { count: status.triangles })}
        </span>
        <span className="sep" />
        <span className="status-adapter">
          {status.adapter || t("status.adapterInitializing")}
        </span>
        {showImport && importState ? (
          <>
            <span className="sep" />
            <span
              className="status-metric"
              title={importState.error ?? importState.message}
            >
              {t("status.importProgress", {
                state: importState.state,
                stage: importState.stage,
                percent: Math.round(importState.progress * 100),
              })}
            </span>
            {importState.active && onCancelImport ? (
              <button
                type="button"
                className="status-stop-button"
                onClick={onCancelImport}
              >
                {t("status.cancelImport")}
              </button>
            ) : null}
          </>
        ) : null}
      </div>
      <div className="status-right">
        <span className="status-metric">
          {t("status.units", { unit: t("status.unitValue") })}
        </span>
        {statusVolume ? (
          <>
            <span className="sep" />
            <span className="status-metric">
              {t("status.volumeShort", { value: statusVolume })}
            </span>
          </>
        ) : null}
        {statusArea ? (
          <>
            <span className="sep" />
            <span className="status-metric">
              {t("status.areaShort", { value: statusArea })}
            </span>
          </>
        ) : null}
        <span className="sep" />
        <span
          className={`status-seal ${sealClass}`}
          title={
            evidence
              ? `${evidence.document_id}@${evidence.revision_id} (${evidence.source})`
              : undefined
          }
        >
          {sealText}
        </span>
        <span className="sep" />
        <span>
          {status.selection
            ? t("status.selection", { value: status.selection })
            : t("status.noSelection")}
        </span>
        <span className="sep" />
        <span>{displayModeLabel(status.display_mode, t)}</span>
      </div>
    </footer>
  );
}
