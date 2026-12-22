import type { ArchitectureFigureText } from "../types";

type Chip = { label: string; x: number; w: number; style?: string };

const UI_CHIPS: Chip[] = [
  { label: "NavRail", x: 26, w: 70 },
  { label: "Agent pane", x: 102, w: 82 },
  { label: "Viewport pane", x: 190, w: 94 },
  { label: "Dock + Help", x: 290, w: 102, style: "dd-chip dd-chip-accent" },
];

const HOST_CHIPS: Chip[] = [
  { label: "Commands", x: 26, w: 76 },
  { label: "Agent host", x: 108, w: 84 },
  { label: "Viewport tools", x: 198, w: 104 },
  { label: "Documents", x: 308, w: 80 },
  { label: "Sandbox", x: 394, w: 68 },
  { label: "Eval host", x: 468, w: 74 },
];

const CRATE_CHIPS: Chip[] = [
  { label: "harness-ai", x: 26, w: 88 },
  { label: "harness-agent", x: 120, w: 110 },
  { label: "harness-cad", x: 236, w: 98 },
  { label: "harness-viz", x: 340, w: 96 },
  { label: "harness-eval", x: 442, w: 102 },
];

const PLANNED_CHIPS: Chip[] = [
  { label: "harness-query", x: 26, w: 112, style: "dd-chip dd-chip-planned" },
  { label: "harness-session", x: 144, w: 126, style: "dd-chip dd-chip-planned" },
  { label: "harness-vision", x: 276, w: 114, style: "dd-chip dd-chip-planned" },
  { label: "harness-plugin", x: 396, w: 114, style: "dd-chip dd-chip-planned" },
];

const NATIVE_CHIPS: Chip[] = [
  { label: "dogs / OCCT B-Rep", x: 26, w: 138, style: "dd-chip dd-chip-kernel" },
  { label: "rustcoin3d / wgpu", x: 174, w: 142, style: "dd-chip dd-chip-kernel" },
  { label: "OpenAI-compatible LLM", x: 326, w: 166, style: "dd-chip dd-chip-kernel" },
];

function ChipRow({ chips, y, height = 20 }: { chips: Chip[]; y: number; height?: number }) {
  return (
    <>
      {chips.map((chip) => (
        <g key={chip.label}>
          <rect x={chip.x} y={y} width={chip.w} height={height} rx="6" className={chip.style ?? "dd-chip"} />
          <text
            x={chip.x + chip.w / 2}
            y={y + height / 2 + 3.4}
            textAnchor="middle"
            className="dd-chip-text"
          >
            {chip.label}
          </text>
        </g>
      ))}
    </>
  );
}

export default function ArchitectureFigure({ text }: { text: ArchitectureFigureText }) {
  return (
    <svg className="dd-svg" viewBox="0 0 680 326" role="img" aria-label={text.layers[0]}>
      <defs>
        <marker
          id="dd-arch-arrow"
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

      <text x="24" y="17" className="dd-band-title">
        {text.layers[0]}
      </text>
      <rect x="14" y="24" width="652" height="44" rx="10" className="dd-band" />
      <ChipRow chips={UI_CHIPS} y={36} />

      <text x="24" y="86" className="dd-band-title">
        {text.layers[1]}
      </text>
      <rect x="14" y="93" width="652" height="44" rx="10" className="dd-band" />
      <ChipRow chips={HOST_CHIPS} y={105} />

      <text x="24" y="155" className="dd-band-title">
        {text.layers[2]}
      </text>
      <g>
        <line x1="520" y1="151.5" x2="536" y2="151.5" className="dd-legend-solid" />
        <text x="540" y="154.5" className="dd-legend-text">
          {text.current}
        </text>
        <line x1="586" y1="151.5" x2="602" y2="151.5" className="dd-legend-dashed" />
        <text x="606" y="154.5" className="dd-legend-text">
          {text.planned}
        </text>
      </g>
      <rect x="14" y="162" width="652" height="66" rx="10" className="dd-band" />
      <ChipRow chips={CRATE_CHIPS} y={170} />
      <ChipRow chips={PLANNED_CHIPS} y={198} />

      <text x="24" y="246" className="dd-band-title">
        {text.layers[3]}
      </text>
      <rect x="14" y="253" width="652" height="58" rx="10" className="dd-band" />
      <ChipRow chips={NATIVE_CHIPS} y={271} height={22} />

      {[
        { y1: 68, y2: 91 },
        { y1: 137, y2: 160 },
        { y1: 228, y2: 251 },
      ].map((arrow) => (
        <line
          key={arrow.y1}
          x1="340"
          y1={arrow.y1}
          x2="340"
          y2={arrow.y2}
          className="dd-arrow"
          markerEnd="url(#dd-arch-arrow)"
        />
      ))}
    </svg>
  );
}
