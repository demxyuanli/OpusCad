import { tr, useI18n, type TranslateFn } from "./i18n";
import { SparkIcon, ToolIcon } from "./Icons";
import { verificationCheckLabel } from "./labels";
import type { TimelineEntry } from "./types";
import { parseToolEnvelope, parseToolVerification } from "./verification";

type TimelineEntryViewProps = {
  entry: TimelineEntry;
  onApproval?: (approvalId: number, approved: boolean) => void;
  approvalBusyId?: number | null;
  onPlanConfirm?: () => void;
  onPlanReject?: () => void;
  onRewindCheckpoint?: (checkpointId: string) => void;
  planBusy?: boolean;
};

function statusLabel(status: string, t: TranslateFn): string {
  switch (status) {
    case "done":
      return t("status.done");
    case "error":
      return t("status.error");
    case "info":
      return t("status.info");
    case "streaming":
      return t("status.streaming");
    case "pending":
      return t("status.pending");
    case "denied":
      return t("status.denied");
    case "running":
      return t("status.running");
    default:
      return tr(t, `status.${status}`, status);
  }
}

function stepStatusLabel(status: string, t: TranslateFn): string {
  switch (status) {
    case "pending":
      return t("plan.stepPending");
    case "running":
      return t("plan.stepRunning");
    case "done":
      return t("plan.stepDone");
    case "error":
      return t("plan.stepError");
    default:
      return status;
  }
}

function riskLabel(risk: string, t: TranslateFn): string {
  if (risk === "confirm") {
    return t("risk.confirm");
  }
  if (!risk || risk === "auto") {
    return t("risk.auto");
  }
  return risk;
}

function entryTitle(raw: string, fallback: string, t: TranslateFn): string {
  const trimmed = raw.trim();
  if (!trimmed) {
    return fallback;
  }
  if (trimmed === "You") {
    return t("timeline.you");
  }
  if (trimmed === "Agent") {
    return t("timeline.agent");
  }
  if (trimmed === "Reasoning") {
    return t("timeline.reasoning");
  }
  if (trimmed === "Preparing tool call") {
    return t("timeline.preparingToolCall");
  }
  if (trimmed === "Execution plan") {
    return t("timeline.executionPlan");
  }
  if (trimmed === "Checkpoint restored") {
    return t("timeline.rewoundTitle");
  }
  return trimmed;
}

function stepLabel(label: string, t: TranslateFn): string {
  switch (label) {
    case "Complete turn":
      return t("plan.completeTurn");
    case "Stream model response":
      return t("plan.streamFirst");
    case "Reason over tool results and stream response":
      return t("plan.streamNext");
    case "Stop at max iterations":
      return t("plan.stopMaxIterations");
    case "Stop after 2 self-correction retries":
      return t("plan.stopSelfCorrection");
    case "Plan confirmed by user":
      return t("plan.confirmedByUser");
    default:
      break;
  }
  const patterns: { regex: RegExp; key: "plan.routePrompt" | "plan.runTool" | "plan.awaitingApproval" | "plan.denied" | "plan.awaitStep" | "plan.blockedMode"; groups: string[] }[] = [
    { regex: /^Route prompt to (.+)$/, key: "plan.routePrompt", groups: ["provider"] },
    { regex: /^Run (.+)$/, key: "plan.runTool", groups: ["tool"] },
    { regex: /^Awaiting approval for (.+)$/, key: "plan.awaitingApproval", groups: ["tool"] },
    { regex: /^Denied (.+)$/, key: "plan.denied", groups: ["tool"] },
    { regex: /^Awaiting confirmation: (.+)$/, key: "plan.awaitStep", groups: ["tool"] },
    { regex: /^Blocked (.+) in (.+) mode$/, key: "plan.blockedMode", groups: ["tool", "mode"] },
  ];
  for (const pattern of patterns) {
    const match = pattern.regex.exec(label);
    if (match) {
      const params: Record<string, string> = {};
      pattern.groups.forEach((group, index) => {
        params[group] = match[index + 1] ?? "";
      });
      params.tool = params.tool ?? params.mode ?? "";
      return t(pattern.key, params);
    }
  }
  return label;
}

function TimelineEntryView({
  entry,
  onApproval,
  approvalBusyId,
  onPlanConfirm,
  onPlanReject,
  onRewindCheckpoint,
  planBusy,
}: TimelineEntryViewProps) {
  const { t } = useI18n();
  if (entry.kind === "user") {
    return (
      <div className="entry entry-user">
        <div className="user-bubble">{entry.body}</div>
        <div className="entry-caption">
          {entry.meta
            ? t("timeline.userCaption", { turn: entry.meta.replace("#", "") })
            : t("timeline.you")}
        </div>
      </div>
    );
  }

  if (entry.kind === "checkpoint") {
    const checkpointId = entry.meta || entry.checkpoint;
    return (
      <div className="entry entry-checkpoint">
        <div className="checkpoint-marker">
          <span className="checkpoint-node" />
          <span className="checkpoint-label">{t("timeline.checkpoint")}</span>
          <code className="checkpoint-code">{checkpointId}</code>
          <span className="checkpoint-turn">{t("timeline.checkpointTurn")}</span>
          {onRewindCheckpoint && checkpointId ? (
            <button
              type="button"
              className="checkpoint-rewind"
              onClick={() => onRewindCheckpoint(checkpointId)}
              title={t("checkpoint.rewindTitle", { id: checkpointId })}
            >
              {t("checkpoint.rewind")}
            </button>
          ) : null}
          <span className="checkpoint-rule" />
        </div>
      </div>
    );
  }

  if (entry.kind === "plan") {
    const doneSteps = entry.steps.filter((step) => step.status === "done").length;
    const totalSteps = entry.steps.length;
    return (
      <div className={`entry entry-plan status-${entry.status}`}>
        <div className="plan-header">
          <div className="plan-title-row">
            <div className="plan-title">{t("timeline.executionPlan")}</div>
            {entry.checkpoint ? <span className="cp-chip">{entry.checkpoint}</span> : null}
            {totalSteps > 0 ? (
              <span className="plan-progress">
                {doneSteps}/{totalSteps}
              </span>
            ) : null}
          </div>
          <span className={`status-badge status-${entry.status}`}>
            {statusLabel(entry.status, t)}
          </span>
        </div>
        {entry.status === "pending" ? (
          <div className="plan-pending-note">
            {entry.body || t("plan.awaitingConfirmation")}
          </div>
        ) : null}
        <div className="plan-rail">
          {entry.steps.map((step) => (
            <div key={step.id} className={`plan-step step-${step.status}`}>
              <span className="step-index">{step.id}</span>
              <span className="step-label">{stepLabel(step.label, t)}</span>
              <span className="step-state">{stepStatusLabel(step.status, t)}</span>
            </div>
          ))}
        </div>
        {entry.status === "pending" ? (
          <div className="plan-actions">
            <button
              type="button"
              className="plan-confirm"
              disabled={planBusy}
              onClick={() => onPlanConfirm?.()}
            >
              {planBusy ? t("plan.confirming") : t("plan.confirm")}
            </button>
            <button
              type="button"
              className="plan-reject"
              disabled={planBusy}
              onClick={() => onPlanReject?.()}
            >
              {t("plan.reject")}
            </button>
          </div>
        ) : null}
      </div>
    );
  }

  if (entry.kind === "thought") {
    return (
      <details className={`entry thought-card status-${entry.status}`} open={entry.status === "streaming"}>
        <summary className="thought-summary">
          <span className="thought-glyph">~</span>
          <span className="thought-title">
            {entry.title ? entryTitle(entry.title, t("timeline.reasoning"), t) : t("timeline.reasoning")}
          </span>
          <span className={`status-badge status-${entry.status}`}>
            {statusLabel(entry.status, t)}
          </span>
        </summary>
        <div className="thought-body">
          {entry.body}
          {entry.status === "streaming" ? <span className="stream-caret" /> : null}
        </div>
      </details>
    );
  }

  if (entry.kind === "tool") {
    const awaitingApproval = entry.status === "pending" && entry.approval_id > 0;
    const busy = approvalBusyId === entry.approval_id;
    const verification = parseToolVerification(entry.output);
    const envelope = parseToolEnvelope(entry.output);
    const outputText = envelope ? envelope.message : entry.output;
    const failedChecks = verification ? verification.total - verification.passedCount : 0;
    const toolState =
      entry.status === "running" || entry.status === "pending"
        ? statusLabel(entry.meta || entry.status, t)
        : `${entry.duration_ms} ms`;
    const metrics: { key: string; value: string }[] = [];
    if (verification) {
      if (verification.volume) {
        metrics.push({ key: t("metric.volume"), value: verification.volume });
      }
      if (verification.area) {
        metrics.push({ key: t("metric.area"), value: verification.area });
      }
      if (verification.bbox) {
        metrics.push({ key: t("metric.bbox"), value: verification.bbox });
      }
      if (verification.topology) {
        metrics.push({ key: t("metric.topology"), value: verification.topology });
      }
      if (verification.mesh) {
        metrics.push({ key: t("metric.mesh"), value: verification.mesh });
      }
    }
    return (
      <details className={`entry tool-card status-${entry.status}`} open>
        <summary className="tool-summary">
          <span className="tool-glyph">
            <ToolIcon size={13} />
          </span>
          <span className="tool-name">
            {entry.tool || entry.title || t("timeline.toolFallback")}
          </span>
          <span className={`status-badge status-${entry.status}`}>
            {statusLabel(entry.status, t)}
          </span>
          <span className="tool-duration">{toolState}</span>
        </summary>
        <div className="tool-body">
          {awaitingApproval ? (
            <div className="approval-card">
              <div className="approval-head">
                <span className="approval-title">{t("approval.required")}</span>
                <span className="approval-risk">{riskLabel(entry.risk, t)}</span>
              </div>
              <div className="approval-note">{t("approval.note")}</div>
              <div className="approval-actions">
                <button
                  type="button"
                  className="approval-approve"
                  disabled={busy}
                  onClick={() => onApproval?.(entry.approval_id, true)}
                >
                  {busy ? t("approval.sending") : t("approval.approve")}
                </button>
                <button
                  type="button"
                  className="approval-reject"
                  disabled={busy}
                  onClick={() => onApproval?.(entry.approval_id, false)}
                >
                  {t("approval.reject")}
                </button>
              </div>
            </div>
          ) : null}
          {verification ? (
            <div className={`verification-strip ${verification.passed ? "is-pass" : "is-fail"}`}>
              <div className="verification-head">
                <span
                  className={`verification-seal ${verification.passed ? "is-pass" : "is-fail"}`}
                >
                  <span className="seal-mark" />
                  {verification.passed ? t("verification.pass") : t("verification.fail")}
                  <span className="seal-count">
                    {verification.passed
                      ? `${verification.passedCount}/${verification.total}`
                      : `${failedChecks}/${verification.total}`}
                  </span>
                </span>
                {entry.checkpoint ? <span className="cp-chip">{entry.checkpoint}</span> : null}
                {verification.editedFeature ? (
                  <span className="metric-chip">
                    {t("verification.editedFeature", { index: verification.editedFeature })}
                  </span>
                ) : null}
              </div>
              <div className="verification-checks">
                {verification.checks.map((check) => (
                  <span
                    key={check.name}
                    className={`check-chip ${check.passed ? "is-pass" : "is-fail"}`}
                    title={check.detail || check.name}
                  >
                    {verificationCheckLabel(check.name, t)}
                  </span>
                ))}
              </div>
              {metrics.length > 0 ? (
                <div className="verification-metrics">
                  {metrics.map((metric) => (
                    <span key={metric.key} className="metric-chip">
                      <span className="metric-key">{metric.key}</span> {metric.value}
                    </span>
                  ))}
                </div>
              ) : null}
            </div>
          ) : null}
          <div className="tool-section">
            <div className="tool-section-label">{t("timeline.arguments")}</div>
            <pre className="tool-code">{entry.args || "{}"}</pre>
          </div>
          {envelope && envelope.hints.length > 0 ? (
            <div className="tool-hints">
              <div className="tool-section-label">{t("tool.hints")}</div>
              <ul>
                {envelope.hints.map((hint, index) => (
                  <li key={index}>{hint}</li>
                ))}
              </ul>
            </div>
          ) : null}
          {envelope && envelope.docs.length > 0 ? (
            <div className="tool-docs">
              <span className="tool-section-label">{t("tool.docs")}</span>
              {envelope.docs.map((doc) => (
                <span key={doc} className="metric-chip">
                  {doc}
                </span>
              ))}
            </div>
          ) : null}
          <div className="tool-section">
            <div className="tool-section-label">{t("timeline.output")}</div>
            <pre
              className={`tool-code ${
                entry.status === "error" || entry.status === "denied" ? "is-error" : ""
              }`}
            >
              {outputText}
            </pre>
          </div>
        </div>
      </details>
    );
  }

  return (
    <div className={`entry entry-assistant status-${entry.status}`}>
      <div className="assistant-avatar">
        <SparkIcon size={14} />
      </div>
      <div className="assistant-content">
        <div className="assistant-head">
          <span className="assistant-name">
            {entry.title ? entryTitle(entry.title, t("timeline.agent"), t) : t("timeline.agent")}
          </span>
          {entry.meta ? <span className="assistant-meta">{entry.meta}</span> : null}
        </div>
        <div className="assistant-body">
          {entry.body}
          {entry.status === "streaming" ? <span className="stream-caret" /> : null}
        </div>
      </div>
    </div>
  );
}

export default TimelineEntryView;
