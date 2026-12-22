import type { LoopFigureText } from "../types";

const NODE_POSITIONS = [
  { x: 245, y: 67 },
  { x: 347, y: 121 },
  { x: 347, y: 229 },
  { x: 245, y: 283 },
  { x: 143, y: 229 },
  { x: 143, y: 121 },
];

const ARROWS = [
  { x: 304, y: 83, rotate: 27 },
  { x: 363, y: 175, rotate: 90 },
  { x: 304, y: 267, rotate: 153 },
  { x: 186, y: 267, rotate: 207 },
  { x: 127, y: 175, rotate: 270 },
  { x: 186, y: 83, rotate: 333 },
];

const NODE_STYLES = [
  "dd-node",
  "dd-node-accent",
  "dd-node-accent",
  "dd-node-green",
  "dd-node-amber",
  "dd-node",
];

const TEXT_STYLES = [
  "dd-node-text",
  "dd-node-text dd-node-text-accent",
  "dd-node-text dd-node-text-accent",
  "dd-node-text dd-green-text",
  "dd-node-text dd-amber-text",
  "dd-node-text",
];

const NODE_WIDTH = 88;
const NODE_HEIGHT = 28;

export default function LoopFigure({ text }: { text: LoopFigureText }) {
  return (
    <svg className="dd-svg" viewBox="0 0 680 330" role="img" aria-label={text.center}>
      <defs>
        <marker
          id="dd-loop-arrow"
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

      <ellipse
        cx="245"
        cy="175"
        rx="118"
        ry="106"
        fill="none"
        className="dd-ring"
        strokeDasharray="4 6"
      />

      {ARROWS.map((arrow) => (
        <g key={`${arrow.x}-${arrow.y}`} transform={`translate(${arrow.x} ${arrow.y}) rotate(${arrow.rotate})`}>
          <path d="M-2 -4 L8 0 L-2 4 Z" className="dd-arrow-head" />
        </g>
      ))}

      {text.nodes.map((label, index) => {
        const pos = NODE_POSITIONS[index];
        return (
          <g key={label}>
            <rect
              x={pos.x - NODE_WIDTH / 2}
              y={pos.y - NODE_HEIGHT / 2}
              width={NODE_WIDTH}
              height={NODE_HEIGHT}
              rx="14"
              className={NODE_STYLES[index]}
            />
            <text x={pos.x} y={pos.y + 3.8} textAnchor="middle" className={TEXT_STYLES[index]}>
              {label}
            </text>
          </g>
        );
      })}

      <circle cx="245" cy="175" r="46" className="dd-center-ring" />
      <text x="245" y="171" textAnchor="middle" className="dd-center-title">
        {text.center}
      </text>
      <text x="245" y="186" textAnchor="middle" className="dd-center-sub">
        {text.centerSub}
      </text>

      <rect x="424" y="42" width="242" height="126" rx="10" className="dd-card-bg" />
      <text x="438" y="62" className="dd-card-title">
        {text.contextTitle}
      </text>
      {text.contextItems.map((item, index) => (
        <g key={item}>
          <circle cx="442" cy={82 + index * 16} r="2.4" className="dd-dot-accent" />
          <text x="451" y={85.5 + index * 16} className="dd-body-text">
            {item}
          </text>
        </g>
      ))}

      <rect x="424" y="184" width="242" height="96" rx="10" className="dd-card-bg" />
      <text x="438" y="204" className="dd-card-title">
        {text.gatesTitle}
      </text>
      {text.gates.map((item, index) => (
        <g key={item}>
          <circle
            cx="442"
            cy={224 + index * 17}
            r="2.6"
            className={index === 0 ? "dd-dot-green" : index === 1 ? "dd-dot-amber" : "dd-dot-red"}
          />
          <text x="451" y={227.5 + index * 17} className="dd-body-text">
            {item}
          </text>
        </g>
      ))}
    </svg>
  );
}
