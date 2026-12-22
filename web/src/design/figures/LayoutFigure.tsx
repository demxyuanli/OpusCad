import type { LayoutFigureText } from "../types";

export default function LayoutFigure({ text }: { text: LayoutFigureText }) {
  const tabStart = 331;
  const tabWidth = 49;
  const tabGap = 1.5;

  return (
    <svg className="dd-svg" viewBox="0 0 680 332" role="img" aria-label={text.windowTitle}>
      <defs>
        <pattern id="dd-layout-grid" width="16" height="16" patternUnits="userSpaceOnUse">
          <path d="M16 0H0V16" className="dd-grid-strong" />
        </pattern>
        <marker
          id="dd-layout-arrow"
          viewBox="0 0 8 8"
          refX="6.5"
          refY="4"
          markerWidth="6"
          markerHeight="6"
          orient="auto-start-reverse"
        >
          <path d="M0 0.8 7 4 0 7.2 Z" className="dd-arrow-head-accent" />
        </marker>
      </defs>

      <rect x="8" y="8" width="664" height="318" rx="14" className="dd-window" />
      <circle cx="24" cy="21" r="3" className="dd-titlebar-dot" />
      <circle cx="36" cy="21" r="3" className="dd-titlebar-dot" />
      <circle cx="48" cy="21" r="3" className="dd-titlebar-dot" />
      <text x="62" y="25" className="dd-mono dd-text-muted">
        {text.windowTitle}
      </text>
      <line x1="8" y1="34" x2="672" y2="34" className="dd-line" />

      {/* Left navigation rail */}
      <rect x="18" y="44" width="70" height="272" rx="8" className="dd-zone" />
      <text x="53" y="62" textAnchor="middle" className="dd-zone-label">
        {text.rail}
      </text>
      <rect x="28" y="72" width="50" height="18" rx="5" className="dd-node-accent" />
      <line x1="36" y1="81" x2="70" y2="81" className="dd-bar-accent" strokeWidth="3" strokeLinecap="round" />
      {[102, 118, 134, 150, 166, 182].map((y) => (
        <rect key={y} x="28" y={y} width="50" height="9" rx="4.5" className="dd-bar" />
      ))}
      <line x1="26" y1="270" x2="80" y2="270" className="dd-line" />
      <circle cx="32" cy="285" r="3" className="dd-dot-green" />
      <rect x="40" y="282" width="38" height="6" rx="3" className="dd-bar" />
      <circle cx="32" cy="300" r="3" className="dd-dot-amber" />
      <rect x="40" y="297" width="30" height="6" rx="3" className="dd-bar" />
      <rect x="28" y="308" width="50" height="5" rx="2.5" className="dd-bar-soft" />

      {/* Agent task stream */}
      <rect x="96" y="44" width="214" height="272" rx="8" className="dd-zone" />
      <text x="110" y="62" className="dd-zone-label">
        {text.agent}
      </text>
      <rect x="110" y="70" width="120" height="24" rx="8" className="dd-bubble-user" />
      <rect x="124" y="77" width="92" height="4" rx="2" className="dd-bar-accent" />
      <rect x="124" y="85" width="64" height="4" rx="2" className="dd-bar-accent" />

      <rect x="108" y="102" width="188" height="58" rx="7" className="dd-panel" />
      <circle cx="120" cy="115" r="2.5" className="dd-dot-accent" />
      <rect x="128" y="112" width="76" height="5" rx="2.5" className="dd-bar" />
      {[0, 1, 2, 3].map((step) => (
        <g key={step}>
          <circle
            cx="121"
            cy={128 + step * 8}
            r="2.2"
            className={step === 0 ? "dd-dot-green" : step === 1 ? "dd-dot-accent" : "dd-dot-faint"}
          />
          <rect
            x="129"
            y={125.5 + step * 8}
            width={[92, 74, 110, 82][step]}
            height="4"
            rx="2"
            className={step === 1 ? "dd-bar-accent" : "dd-bar"}
          />
        </g>
      ))}
      <rect x="268" y="106" width="20" height="10" rx="5" className="dd-green-fill" />

      <line x1="108" y1="170" x2="296" y2="170" className="dd-line" />
      <rect x="108" y="176" width="188" height="46" rx="7" className="dd-panel" />
      <rect x="118" y="185" width="66" height="5" rx="2.5" className="dd-bar-accent" />
      <rect x="118" y="196" width="120" height="4" rx="2" className="dd-bar" />
      <rect x="118" y="205" width="82" height="4" rx="2" className="dd-bar" />
      <rect x="258" y="184" width="30" height="12" rx="6" className="dd-green-fill" />
      <path d="M263 190 l2.4 2.4 l4.4 -4.4" className="dd-check-sm" />

      <rect x="108" y="230" width="154" height="20" rx="6" fill="none" className="dd-line-strong" />
      <rect x="116" y="237" width="86" height="5" rx="2.5" className="dd-bar" />
      <circle cx="272" cy="240" r="8" className="dd-pin" />
      <path d="M272 244 V236 M268.5 239.5 L272 236 L275.5 239.5" className="dd-send-glyph" />

      <rect x="108" y="262" width="188" height="40" rx="7" className="dd-panel" />
      <circle cx="122" cy="276" r="3" className="dd-dot-amber" />
      <rect x="130" y="273" width="102" height="5" rx="2.5" className="dd-bar" />
      <rect x="130" y="284" width="74" height="4" rx="2" className="dd-bar" />
      <rect x="246" y="281" width="38" height="13" rx="6.5" className="dd-node-accent" />

      {/* Right pane */}
      <rect x="318" y="44" width="344" height="272" rx="8" className="dd-zone" />
      <rect x="326" y="51" width="62" height="17" rx="5" className="dd-panel" />
      <rect x="334" y="58" width="30" height="4" rx="2" className="dd-bar-accent" />
      <rect x="394" y="51" width="56" height="17" rx="5" fill="none" className="dd-line" />
      <rect x="402" y="58" width="24" height="4" rx="2" className="dd-bar" />
      <line x1="464" y1="60" x2="474" y2="60" className="dd-arrow-stroke" />
      <line x1="469" y1="55" x2="469" y2="65" className="dd-arrow-stroke" />
      <line x1="318" y1="70" x2="662" y2="70" className="dd-line" />

      {/* Viewport toolbar */}
      <text x="338" y="87" className="dd-zone-label">
        {text.viewport}
      </text>
      <rect x="560" y="79" width="42" height="14" rx="4" className="dd-node" />
      <rect x="606" y="79" width="22" height="14" rx="4" className="dd-node" />
      <rect x="632" y="79" width="22" height="14" rx="4" className="dd-node" />

      {/* Stage */}
      <rect x="326" y="98" width="328" height="106" rx="8" className="dd-stage" />
      <rect x="327" y="99" width="326" height="104" rx="7" fill="url(#dd-layout-grid)" />
      <g transform="translate(472 148)">
        <path d="M-34 4 L0 22 L0 50 L-34 32 Z" className="dd-solid-left" />
        <path d="M34 4 L0 22 L0 50 L34 32 Z" className="dd-solid-right" />
        <path d="M0 -14 L34 4 L0 22 L-34 4 Z" className="dd-solid-top" />
        <ellipse cx="0" cy="4" rx="13" ry="7" className="dd-face-hole" />
        <text x="46" y="4" className="dd-mono dd-text-muted">
          4 x 3 x 2
        </text>
        <text x="46" y="16" className="dd-mono dd-dim-text">
          vol 24.000
        </text>
      </g>
      <g transform="translate(338 112)">
        <rect width="58" height="15" rx="7.5" className="dd-node" />
        <text x="29" y="10.5" textAnchor="middle" className="dd-mono dd-micro">
          dogs
        </text>
      </g>
      <rect x="582" y="108" width="62" height="16" rx="8" className="dd-green-fill" />
      <path d="M591 117 l2.6 2.6 l4.8 -4.8" className="dd-check-sm" />
      <text x="602" y="120" className="dd-green-text dd-green-text-xs">
        verified
      </text>

      {/* Dock */}
      <rect x="326" y="210" width="328" height="98" rx="8" className="dd-panel" />
      <line x1="326" y1="233" x2="654" y2="233" className="dd-line" />
      {text.tabs.map((tab, index) => {
        const x = tabStart + index * (tabWidth + tabGap);
        const active = index === text.tabs.length - 1;
        return (
          <g key={tab}>
            <rect
              x={x}
              y="217"
              width={tabWidth}
              height="13"
              rx="4"
              className={active ? "dd-tab-active" : "dd-tab"}
            />
            <text
              x={x + tabWidth / 2}
              y="226.2"
              textAnchor="middle"
              className={active ? "dd-tab-text-active" : "dd-tab-text"}
            >
              {tab}
            </text>
          </g>
        );
      })}

      {/* Dock body: design document preview */}
      <rect x="334" y="240" width="312" height="60" rx="6" className="dd-doc-preview" />
      <rect x="342" y="248" width="74" height="5" rx="2.5" className="dd-bar-accent" />
      <rect x="342" y="259" width="142" height="4" rx="2" className="dd-bar" />
      <rect x="342" y="268" width="160" height="4" rx="2" className="dd-bar" />
      <rect x="342" y="277" width="96" height="4" rx="2" className="dd-bar" />
      <rect x="342" y="286" width="126" height="4" rx="2" className="dd-bar" />
      <rect x="520" y="246" width="118" height="48" rx="5" className="dd-stage" />
      <path d="M520 282 L558 268 L590 276 L638 258" className="dd-arrow-accent" markerEnd="url(#dd-layout-arrow)" />
      <circle cx="558" cy="268" r="2.5" className="dd-dot-accent" />
      <circle cx="590" cy="276" r="2.5" className="dd-dot-accent" />
      {/* Numbered callout pins */}
      {[
        { n: "1", x: 18, y: 44 },
        { n: "2", x: 96, y: 44 },
        { n: "3", x: 326, y: 98 },
        { n: "4", x: 326, y: 210 },
      ].map((pin) => (
        <g key={pin.n}>
          <circle cx={pin.x} cy={pin.y} r="8.5" className="dd-pin" stroke="var(--panel)" strokeWidth="2" />
          <text x={pin.x} y={pin.y + 3} textAnchor="middle" className="dd-pin-text">
            {pin.n}
          </text>
        </g>
      ))}
    </svg>
  );
}
