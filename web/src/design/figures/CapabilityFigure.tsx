import type { CapabilityFigureText } from "../types";
import { wrapLabel } from "./helpers";

const COLUMN_CENTERS = [92, 257, 422, 587];
const PHASE_STYLES = ["dd-phase-green", "dd-phase-accent", "dd-phase-amber", "dd-phase-muted"];

function FoundationSolid({ cx }: { cx: number }) {
  return (
    <g>
      <path d={`M${cx - 32} 96 L${cx} 114 L${cx} 144 L${cx - 32} 126 Z`} className="dd-solid-left" />
      <path d={`M${cx + 32} 96 L${cx} 114 L${cx} 144 L${cx + 32} 126 Z`} className="dd-solid-right" />
      <path d={`M${cx} 78 L${cx + 32} 96 L${cx} 114 L${cx - 32} 96 Z`} className="dd-solid-top" />
      <ellipse cx={cx} cy="96" rx="13" ry="7.5" className="dd-face-hole" />
      <ellipse cx={cx} cy="101" rx="11.5" ry="6" className="dd-face-hole-ghost" />
    </g>
  );
}

function FeatureSolid({ cx }: { cx: number }) {
  return (
    <g>
      <path d={`M${cx - 32} 96 L${cx} 114 L${cx} 144 L${cx - 32} 126 Z`} className="dd-solid-left" />
      <path d={`M${cx + 32} 96 L${cx} 114 L${cx} 144 L${cx + 32} 126 Z`} className="dd-solid-right" />
      <path d={`M${cx} 78 L${cx + 32} 96 L${cx} 114 L${cx - 32} 96 Z`} className="dd-solid-top" />
      <path d={`M${cx - 19} 96 L${cx} 107 L${cx} 117 L${cx - 19} 106 Z`} className="dd-solid-inner" />
      <path d={`M${cx + 19} 96 L${cx} 107 L${cx} 117 L${cx + 19} 106 Z`} className="dd-solid-inner" />
      <path d={`M${cx} 89 L${cx + 18} 96.5 L${cx} 104 L${cx - 18} 96.5 Z`} className="dd-face-ghost" />
      <path d={`M${cx - 32} 126 L${cx} 144 L${cx + 32} 126`} className="dd-edge-soft" />
    </g>
  );
}

function InspectSolid({ cx }: { cx: number }) {
  return (
    <g>
      <path d={`M${cx - 32} 88 L${cx} 106 L${cx} 136 L${cx - 32} 118 Z`} className="dd-solid-left" />
      <path d={`M${cx + 32} 88 L${cx} 106 L${cx} 136 L${cx + 32} 118 Z`} className="dd-face-select" />
      <path d={`M${cx} 70 L${cx + 32} 88 L${cx} 106 L${cx - 32} 88 Z`} className="dd-solid-top" />
      <circle cx={cx - 10} cy="88" r="10" className="dd-measure-ring" />
      <line x1={cx - 18} y1="88" x2={cx - 2} y2="88" className="dd-measure-ring" />
      <line x1={cx - 10} y1="80" x2={cx - 10} y2="96" className="dd-measure-ring" />
      <line x1={cx - 32} y1="150" x2={cx + 32} y2="150" className="dd-dim" />
      <line x1={cx - 32} y1="145" x2={cx - 32} y2="155" className="dd-dim" />
      <line x1={cx + 32} y1="145" x2={cx + 32} y2="155" className="dd-dim" />
      <text x={cx} y="166" textAnchor="middle" className="dd-mono dd-dim-text">
        12.0 mm
      </text>
    </g>
  );
}

function IntentSolid({ cx }: { cx: number }) {
  const left = cx - 52;
  const right = cx - 6;
  return (
    <g>
      <rect x={cx - 30} y="54" width="60" height="22" rx="6" className="dd-node-accent" />
      <text x={cx} y="68.5" textAnchor="middle" className="dd-node-text dd-node-text-accent">
        Params
      </text>
      <path d={`M${cx - 12} 76 C ${cx - 12} 88, ${left + 26} 88, ${left + 26} 100`} className="dd-arrow" fill="none" />
      <path d={`M${cx + 12} 76 C ${cx + 12} 88, ${right + 24} 88, ${right + 24} 100`} className="dd-arrow" fill="none" />
      <rect x={left} y="100" width="56" height="22" rx="6" className="dd-node" />
      <text x={left + 28} y="114.5" textAnchor="middle" className="dd-node-text dd-micro-label">
        Extrude
      </text>
      <rect x={right} y="100" width="56" height="22" rx="6" className="dd-node" />
      <text x={right + 28} y="114.5" textAnchor="middle" className="dd-node-text dd-micro-label">
        Pattern
      </text>
      <rect x={cx - 26} y="132" width="52" height="18" rx="9" className="dd-green-fill" />
      <path d={`M${cx - 14} 141.5 l2.6 2.6 l4.8 -4.8`} className="dd-check-sm" />
      <text x={cx - 1} y="144.5" className="dd-green-text dd-green-text-xs">
        verify
      </text>
      <path d={`M${left + 28} 122 L${left + 28} 131`} className="dd-arrow" markerEnd="url(#dd-cap-arrow)" />
      <path d={`M${right + 28} 122 L${right + 28} 131`} className="dd-arrow" markerEnd="url(#dd-cap-arrow)" />
    </g>
  );
}

export default function CapabilityFigure({ text }: { text: CapabilityFigureText }) {
  return (
    <svg className="dd-svg" viewBox="0 0 680 256" role="img" aria-label={text.stages[0]?.title ?? ""}>
      <defs>
        <marker
          id="dd-cap-arrow"
          viewBox="0 0 8 8"
          refX="6.5"
          refY="4"
          markerWidth="6"
          markerHeight="6"
          orient="auto-start-reverse"
        >
          <path d="M0 0.8 7 4 0 7.2 Z" className="dd-arrow-head" />
        </marker>
      </defs>

      {text.phases.map((phase, index) => {
        const cx = COLUMN_CENTERS[index];
        return (
          <g key={phase}>
            <rect
              x={cx - 32}
              y="12"
              width="64"
              height="20"
              rx="10"
              className={PHASE_STYLES[index] ?? "dd-phase-muted"}
            />
            <text x={cx} y="25.5" textAnchor="middle" className="dd-phase-text">
              {phase}
            </text>
          </g>
        );
      })}

      <g>
        <FoundationSolid cx={COLUMN_CENTERS[0]} />
        <FeatureSolid cx={COLUMN_CENTERS[1]} />
        <InspectSolid cx={COLUMN_CENTERS[2]} />
        <IntentSolid cx={COLUMN_CENTERS[3]} />
      </g>

      {[0, 1, 2].map((index) => {
        const from = COLUMN_CENTERS[index] + 48;
        const to = COLUMN_CENTERS[index] + 112;
        return (
          <line
            key={index}
            x1={from}
            y1="104"
            x2={to}
            y2="104"
            className="dd-arrow"
            strokeDasharray="3 4"
            markerEnd="url(#dd-cap-arrow)"
          />
        );
      })}

      {text.stages.map((stage, index) => {
        const cx = COLUMN_CENTERS[index];
        const lines = wrapLabel(stage.caption, 24, 4);
        return (
          <g key={stage.title}>
            <text x={cx} y="190" textAnchor="middle" className="dd-stage-title">
              {stage.title}
            </text>
            {lines.map((line, lineIndex) => (
              <text
                key={`${stage.title}-${lineIndex}`}
                x={cx}
                y={207 + lineIndex * 12}
                textAnchor="middle"
                className="dd-stage-caption"
              >
                {line}
              </text>
            ))}
          </g>
        );
      })}
    </svg>
  );
}
