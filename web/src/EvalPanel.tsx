import { useCallback, useState } from "react";

import { runEvaluation, saveEvaluationReport } from "./api";
import { useI18n } from "./i18n";
import { SparkIcon } from "./Icons";
import type { BenchmarkReport } from "./types";

type EvalPanelProps = {
  onError: (message: string) => void;
};

function percent(value: number): string {
  return `${(value * 100).toFixed(1)}%`;
}

function EvalPanel({ onError }: EvalPanelProps) {
  const { t } = useI18n();
  const [report, setReport] = useState<BenchmarkReport | null>(null);
  const [running, setRunning] = useState(false);
  const [reportName, setReportName] = useState("eval-report");
  const [saving, setSaving] = useState(false);
  const [savedPath, setSavedPath] = useState("");

  const handleRun = useCallback(() => {
    setRunning(true);
    setSavedPath("");
    onError("");
    runEvaluation()
      .then((next) => setReport(next))
      .catch((error) => onError(String(error)))
      .finally(() => setRunning(false));
  }, [onError]);

  const handleSave = useCallback(() => {
    if (!report) {
      return;
    }
    const trimmed = reportName.trim();
    if (!trimmed) {
      return;
    }
    setSaving(true);
    onError("");
    saveEvaluationReport(trimmed, report)
      .then((path) => setSavedPath(path))
      .catch((error) => onError(String(error)))
      .finally(() => setSaving(false));
  }, [onError, report, reportName]);

  return (
    <div className="eval-panel">
      <div className="eval-header">
        <div className="eval-hint">{t("eval.hint")}</div>
        <button
          type="button"
          className="sandbox-button primary"
          onClick={handleRun}
          disabled={running}
        >
          <SparkIcon size={12} />{" "}
          {running
            ? t("eval.running")
            : report
              ? t("eval.runAgain")
              : t("eval.run")}
        </button>
      </div>
      {report ? (
        <>
          <div className="eval-summary">
            <div className="eval-card">
              <span className="eval-card-label">{t("eval.passed")}</span>
              <span className="eval-card-value">
                {report.passed} / {report.total}
              </span>
            </div>
            <div className="eval-card">
              <span className="eval-card-label">{t("eval.verificationRate")}</span>
              <span className="eval-card-value">{percent(report.verification_pass_rate)}</span>
            </div>
            <div className="eval-card">
              <span className="eval-card-label">{t("eval.recoveryRate")}</span>
              <span className="eval-card-value">
                {percent(report.recovery_rate)}
                <span className="eval-card-dim">
                  {" "}
                  ({report.recovery_passed}/{report.recovery_total})
                </span>
              </span>
            </div>
            <div className="eval-card">
              <span className="eval-card-label">{t("eval.avgToolCalls")}</span>
              <span className="eval-card-value">{report.avg_tool_calls.toFixed(2)}</span>
            </div>
            <div className="eval-card">
              <span className="eval-card-label">{t("eval.toolFailures")}</span>
              <span className="eval-card-value">{report.total_tool_failures}</span>
            </div>
          </div>
          <div className="eval-list">
            {report.scenarios.map((scenario) => (
              <div className="eval-row" key={scenario.id}>
                <div className="eval-row-head">
                  <span className={`eval-badge ${scenario.passed ? "pass" : "fail"}`}>
                    {scenario.passed ? t("eval.pass") : t("eval.fail")}
                  </span>
                  <code className="eval-row-id">{scenario.id}</code>
                  <span className="eval-row-title">{scenario.title}</span>
                </div>
                <div className="eval-row-meta">
                  <span className="eval-chip">
                    {t("eval.verify", {
                      result: scenario.verification_passed ? t("eval.pass") : t("eval.fail"),
                    })}
                  </span>
                  <span className="eval-chip">{t("eval.calls", { count: scenario.tool_calls })}</span>
                  <span className="eval-chip">
                    {t("eval.failures", { count: scenario.tool_failures })}
                  </span>
                  <span className="eval-chip">
                    {t("eval.features", { count: scenario.feature_count })}
                  </span>
                  <span className="eval-chip">
                    {t("eval.volume", { value: scenario.final_volume.toFixed(3) })}
                  </span>
                  {scenario.recovery ? (
                    <span className={`eval-chip ${scenario.recovered ? "is-good" : "is-bad"}`}>
                      {t("eval.recovery", {
                        result: scenario.recovered
                          ? t("eval.recoveryOk")
                          : t("eval.recoveryMissed"),
                      })}
                    </span>
                  ) : null}
                  {scenario.visual ? (
                    <span
                      className={`eval-chip ${
                        scenario.visual.render_mode === "real"
                          ? "is-visual-real"
                          : "is-visual-simulated"
                      }`}
                      title={scenario.visual.reason}
                    >
                      {scenario.visual.render_mode === "real"
                        ? t("eval.visualReal")
                        : t("eval.visualSimulated")}{" "}
                      {scenario.visual.width}x{scenario.visual.height}
                    </span>
                  ) : null}
                </div>
                {scenario.final_shape ? (
                  <div className="eval-row-shape">{scenario.final_shape}</div>
                ) : null}
                {scenario.error ? <div className="eval-error">{scenario.error}</div> : null}
              </div>
            ))}
          </div>
          <div className="eval-save">
            <input
              className="sandbox-input"
              value={reportName}
              onChange={(event) => setReportName(event.target.value)}
              placeholder={t("eval.reportNamePlaceholder")}
              aria-label={t("eval.reportNameAria")}
            />
            <button
              type="button"
              className="sandbox-button"
              onClick={handleSave}
              disabled={saving || !reportName.trim()}
            >
              {saving ? t("eval.saving") : t("eval.save")}
            </button>
            {savedPath ? (
              <span className="eval-saved">{t("eval.savedTo", { path: savedPath })}</span>
            ) : null}
          </div>
        </>
      ) : (
        <div className="sandbox-empty">{t("eval.empty")}</div>
      )}
    </div>
  );
}

export default EvalPanel;
