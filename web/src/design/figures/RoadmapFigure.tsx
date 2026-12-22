import type { RoadmapFigureText } from "../types";

const ROW_BASES = [22, 72, 122, 172];
const BAR_WIDTHS = [100, 200, 310, 396];
const BAR_OPACITY = [0.88, 0.72, 0.56, 0.4];

export default function RoadmapFigure({ text }: { text: RoadmapFigureText }) {
  return (
    <svg className="dd-svg" viewBox="0 0 680 240" role="img" aria-label={text.phases[0]?.title ?? ""}>
      <defs>
        <marker
          id="dd-road-arrow"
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

      {[250, 349, 448, 547, 646].map((x) => (
        <line key={x} x1={x} y1="10" x2={x} y2="202" className="dd-road-tick" />
      ))}

      {text.phases.map((phase, index) => {
        const base = ROW_BASES[index];
        const width = BAR_WIDTHS[index] ?? 120;
        const endX = 250 + width;
        return (
          <g key={phase.code}>
            <rect x="14" y={base} width="42" height="24" rx="6" className="dd-phase-accent" />
            <text x="35" y={base + 15.5} textAnchor="middle" className="dd-phase-text dd-mono">
              {phase.code}
            </text>
            <text x="68" y={base + 12} className="dd-road-title">
              {phase.title}
            </text>
            <text x="68" y={base + 26} className="dd-road-tag">
              {phase.tag}
            </text>

            <rect x="250" y={base + 2} width="396" height="12" rx="6" className="dd-road-track" />
            <rect
              x="250"
              y={base + 2}
              width={width}
              height="12"
              rx="6"
              className="dd-road-bar"
              fillOpacity={BAR_OPACITY[index]}
            />
            <rect
              x={endX - 4.5}
              y={base + 3.5}
              width="9"
              height="9"
              transform={`rotate(45 ${endX} ${base + 8})`}
              className="dd-road-diamond"
            />
            {index > 0 ? (
              <line
                x1={250 + (BAR_WIDTHS[index - 1] ?? 0) + 10}
                y1={base - 4}
                x2={endX - 10}
                y2={base - 4}
                className="dd-arrow"
                strokeDasharray="2 4"
              />
            ) : null}
          </g>
        );
      })}

      <line x1="250" y1="208" x2="646" y2="208" className="dd-arrow" markerEnd="url(#dd-road-arrow)" />
      <text x="250" y="228" className="dd-text-muted dd-road-axis">
        {text.axisStart}
      </text>
      <text x="646" y="228" textAnchor="end" className="dd-text-muted dd-road-axis">
        {text.axisEnd}
      </text>
    </svg>
  );
}
