import { tr, useI18n, type TranslateFn } from "./i18n";
import { verificationCheckLabel } from "./labels";
import type { TimelineEntry } from "./types";
import { parseToolEnvelope, parseToolVerification, type ToolVerification } from "./verification";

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

function firstLine(text: string): string {
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim();
    if (line) {
      return line;
    }
  }
  return "";
}

function toolDigest(
  entry: TimelineEntry,
  verification: ToolVerification | null,
  outputText: string,
): { text: string; tone: "ok" | "error" } {
  if (entry.status === "error" || entry.status === "denied") {
    return { text: firstLine(outputText), tone: "error" };
  }
  if (entry.status === "pending" || entry.status === "running") {
    return { text: "", tone: "ok" };
  }
  return { text: verification?.shape || firstLine(outputText), tone: "ok" };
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
        <div className="turn-head">
          <span className="turn-who">{t("timeline.you")}</span>
          {entry.meta ? (
            <span className="turn-when">{t("timeline.turn", { turn: entry.meta.replace("#", "") })}</span>
          ) : null}
        </div>
        <p className="turn-prompt">{entry.body}</p>
      </div>
    );
  }

  if (entry.kind === "checkpoint") {
    const checkpointId = entry.meta || entry.checkpoint;
    return (
      <div className="entry entry-checkpoint">
        <span className="checkpoint-code">{checkpointId}</span>
        <span className="checkpoint-rule" />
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
      </div>
    );
  }

  if (entry.kind === "plan") {
    const doneSteps = entry.steps.filter((step) => step.status === "done").length;
    const totalSteps = entry.steps.length;
    const pending = entry.status === "pending";
    const live = pending || entry.status === "running";
    const head = (
      <span className="row-head">
        <span className="row-title">{t("timeline.executionPlan")}</span>
        {totalSteps > 0 ? (
          <span className="row-count">
            {doneSteps}/{totalSteps}
          </span>
        ) : null}
        <span className={`row-state state-${entry.status}`}>{statusLabel(entry.status, t)}</span>
      </span>
    );
    const steps = (
      <ol className="plan-steps">
        {entry.steps.map((step) => (
          <li key={step.id} className={`plan-step step-${step.status}`}>
            <span className="step-mark" />
            <span className="step-label">{stepLabel(step.label, t)}</span>
            <span className="step-state">{stepStatusLabel(step.status, t)}</span>
          </li>
        ))}
      </ol>
    );
    if (!live) {
      return (
        <details className={`entry entry-plan status-${entry.status}`}>
          <summary className="row-summary">{head}</summary>
          {steps}
        </details>
      );
    }
    return (
      <div className={`entry entry-plan status-${entry.status}`}>
        {head}
        {steps}
        {pending ? (
          <>
            <p className="plan-note">{entry.body || t("plan.awaitingConfirmation")}</p>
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
          </>
        ) : null}
      </div>
    );
  }

  if (entry.kind === "thought") {
    return (
      <details
        className={`entry entry-thought status-${entry.status}`}
        open={entry.status === "streaming"}
      >
        <summary className="row-summary">
          <span className="row-head">
            <span className="row-title">
              {entry.title ? entryTitle(entry.title, t("timeline.reasoning"), t) : t("timeline.reasoning")}
            </span>
            <span className={`row-state state-${entry.status}`}>{statusLabel(entry.status, t)}</span>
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
    const failedChecks = verification ? verification.checks.filter((check) => !check.passed) : [];
    const live = entry.status === "running" || entry.status === "pending";
    const failed = entry.status === "error" || entry.status === "denied";
    const digest = toolDigest(entry, verification, outputText);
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
      <details className={`entry entry-tool status-${entry.status}`} open={live}>
        <summary className="row-summary">
          <span className="row-head">
            <span className="row-title tool-name">
              {entry.tool || entry.title || t("timeline.toolFallback")}
            </span>
            {live || failed ? (
              <span className={`row-state state-${entry.status}`}>
                {statusLabel(entry.meta || entry.status, t)}
              </span>
            ) : null}
            {verification ? (
              <span className={`seal ${verification.passed ? "is-pass" : "is-fail"}`}>
                {verification.passed
                  ? t("status.verificationPass", {
                      pass: verification.passedCount,
                      total: verification.total,
                    })
                  : t("status.verificationFail", {
                      fail: failedChecks.length,
                      total: verification.total,
                    })}
              </span>
            ) : null}
            {live ? null : <span className="row-time">{`${entry.duration_ms} ms`}</span>}
          </span>
          {digest.text ? (
            <span className={`row-digest ${digest.tone === "error" ? "tone-error" : ""}`}>
              {digest.text}
            </span>
          ) : null}
        </summary>
        <div className="row-body">
          {awaitingApproval ? (
            <div className="approval-row">
              <div className="approval-copy">
                <div className="approval-head">
                  <span className="approval-title">{t("approval.required")}</span>
                  <span className="approval-risk">{riskLabel(entry.risk, t)}</span>
                </div>
                <p className="approval-note">{t("approval.note")}</p>
              </div>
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
          {failedChecks.length > 0 ? (
            <p className="fail-line">
              {failedChecks.map((check) => (
                <span key={check.name} className="fail-item" title={check.detail || check.name}>
                  {verificationCheckLabel(check.name, t)}
                  {check.detail ? `: ${check.detail}` : ""}
                </span>
              ))}
            </p>
          ) : null}
          {metrics.length > 0 ? (
            <p className="metric-line">
              {metrics.map((metric) => (
                <span key={metric.key} className="metric">
                  <span className="metric-key">{metric.key}</span>
                  {metric.value}
                </span>
              ))}
            </p>
          ) : null}
          {verification?.editedFeature ? (
            <p className="meta-line">
              {t("verification.editedFeature", { index: verification.editedFeature })}
            </p>
          ) : null}
          {envelope && envelope.hints.length > 0 ? (
            <div className="note-line">
              <span className="line-label">{t("tool.hints")}</span>
              <ul className="note-list">
                {envelope.hints.map((hint, index) => (
                  <li key={index}>{hint}</li>
                ))}
              </ul>
            </div>
          ) : null}
          {envelope && envelope.docs.length > 0 ? (
            <p className="note-line">
              <span className="line-label">{t("tool.docs")}</span>
              <span className="note-text">{envelope.docs.join(" · ")}</span>
            </p>
          ) : null}
          <div className="code-block">
            <span className="line-label">{t("timeline.arguments")}</span>
            <pre className="tool-code">{entry.args || "{}"}</pre>
          </div>
          <div className="code-block">
            <span className="line-label">{t("timeline.output")}</span>
            <pre className={`tool-code ${failed ? "is-error" : ""}`}>{outputText}</pre>
          </div>
        </div>
      </details>
    );
  }

  return (
    <div className={`entry entry-assistant status-${entry.status}`}>
      <div className="row-head">
        <span className="row-title">
          {entry.title ? entryTitle(entry.title, t("timeline.agent"), t) : t("timeline.agent")}
        </span>
        {entry.meta ? <span className="row-meta">{entry.meta}</span> : null}
      </div>
      <div className="assistant-body">
        {entry.body}
        {entry.status === "streaming" ? <span className="stream-caret" /> : null}
      </div>
    </div>
  );
}

export default TimelineEntryView;
