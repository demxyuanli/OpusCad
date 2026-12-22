import { displayModeLabel } from "./labels";
import type { TranslateFn } from "./i18n";
import type { ViewportStatus } from "./types";
import type { LatestVerification } from "./verification";

type StatusBarProps = {
  status: ViewportStatus;
  latestSeal: LatestVerification | null;
  t: TranslateFn;
};

export default function StatusBar({ status, latestSeal, t }: StatusBarProps) {
  const statusVolume = status.cad.active
    ? status.cad.volume.toFixed(3)
    : (latestSeal?.volume ?? "");
  const statusArea = status.cad.active
    ? status.cad.surface_area.toFixed(3)
    : (latestSeal?.area ?? "");
  const sealClass = latestSeal ? (latestSeal.passed ? "is-pass" : "is-fail") : "is-none";
  const sealText = latestSeal
    ? latestSeal.passed
      ? t("status.verificationPass", {
          pass: latestSeal.passedCount,
          total: latestSeal.total,
        })
      : t("status.verificationFail", {
          fail: latestSeal.total - latestSeal.passedCount,
          total: latestSeal.total,
        })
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
        <span className={`status-seal ${sealClass}`}>{sealText}</span>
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
