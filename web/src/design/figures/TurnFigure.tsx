import type { TurnFigureText } from "../types";

export default function TurnFigure({ text }: { text: TurnFigureText }) {
  const stateClasses = ["done", "running", "queued", "queued"];
  const stateLabels = [text.stepStateDone, text.stepStateRunning, text.stepStateQueued, text.stepStateQueued];

  return (
    <div className="dd-turn">
      <div className="dd-turn-user">
        <span className="dd-turn-avatar">U</span>
        <div className="dd-turn-bubble">{text.userPrompt}</div>
      </div>

      <div className="dd-turn-plan">
        <div className="dd-turn-row">
          <span className="dd-pin-inline">1</span>
          <span className="dd-turn-plan-title">{text.planTitle}</span>
          <span className="dd-turn-checkpoint">
            <span className="dd-pin-inline">4</span>
            {text.checkpoint}
          </span>
        </div>
        <ol className="dd-turn-steps">
          {text.steps.map((step, index) => (
            <li key={step} className={`dd-turn-step is-${stateClasses[index]}`}>
              <span className="dd-turn-step-dot" />
              <span className="dd-turn-step-label">{step}</span>
              <span className="dd-turn-step-state">{stateLabels[index]}</span>
            </li>
          ))}
        </ol>
      </div>

      <div className="dd-turn-thought">
        <span className="dd-pin-inline">5</span>
        <span className="dd-turn-chevron">›</span>
        <span>{text.thought}</span>
      </div>

      <div className="dd-turn-tool">
        <div className="dd-turn-row">
          <span className="dd-pin-inline">2</span>
          <code className="dd-turn-tool-name">{text.toolName}</code>
          <span className="dd-turn-seal">
            <span className="dd-pin-inline">3</span>
            <span className="dd-turn-seal-check">✓</span>
            {text.verification}
          </span>
        </div>
        <pre className="dd-turn-args">{text.toolArgs}</pre>
        <div className="dd-turn-metrics">
          {text.metrics.map((metric) => (
            <span key={metric} className="dd-turn-metric">
              {metric}
            </span>
          ))}
        </div>
      </div>

      <div className="dd-turn-assistant">
        <span className="dd-turn-avatar dd-turn-avatar-ai">AI</span>
        <div className="dd-turn-reply">
          <p>{text.reply}</p>
          <div className="dd-turn-chips">
            {text.chips.map((chip) => (
              <span key={chip} className="dd-turn-chip">
                {chip}
              </span>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
