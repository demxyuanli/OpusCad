import type { HeroFigureText } from "../types";

export default function HeroFigure({ text }: { text: HeroFigureText }) {
  const stages = [text.prompt, text.plan, text.act, text.verify];
  const centers = [370, 457, 544, 631];
  const nodeWidth = 70;

  return (
    <svg className="dd-svg dd-hero-svg" viewBox="0 0 680 200" role="img" aria-label={text.kernel}>
      <defs>
        <pattern id="dd-hero-grid" width="20" height="20" patternUnits="userSpaceOnUse">
          <path d="M20 0H0V20" className="dd-grid" />
        </pattern>
        <radialGradient id="dd-hero-glow" cx="22%" cy="52%" r="55%">
          <stop offset="0%" stopColor="var(--accent)" stopOpacity="0.2" />
          <stop offset="100%" stopColor="var(--accent)" stopOpacity="0" />
        </radialGradient>
        <marker
          id="dd-hero-arrow"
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

      <rect x="1" y="1" width="678" height="198" rx="16" className="dd-canvas" />
      <rect x="1" y="1" width="678" height="198" rx="16" fill="url(#dd-hero-grid)" />
      <rect x="1" y="1" width="678" height="198" rx="16" fill="url(#dd-hero-glow)" />

      <g className="dd-hero-solid">
        <path d="M86 84 L140 114 L140 170 L86 140 Z" className="dd-solid-left" />
        <path d="M194 84 L140 114 L140 170 L194 140 Z" className="dd-solid-right" />
        <path d="M140 54 L194 84 L140 114 L86 84 Z" className="dd-solid-top" />
        <ellipse cx="140" cy="84" rx="22" ry="12" className="dd-face-hole" />
        <ellipse cx="140" cy="90" rx="20" ry="10" className="dd-face-hole-ghost" />
      </g>

      <g className="dd-dim-group">
        <line x1="86" y1="34" x2="194" y2="34" className="dd-dim" />
        <line x1="86" y1="29" x2="86" y2="39" className="dd-dim" />
        <line x1="194" y1="29" x2="194" y2="39" className="dd-dim" />
        <text x="140" y="26" textAnchor="middle" className="dd-mono dd-dim-text">
          4.00
        </text>
        <text x="204" y="38" className="dd-mono dd-dim-text" fillOpacity="0.75">
          mm
        </text>
      </g>

      <g transform="translate(84 172)">
        <rect width="112" height="24" rx="12" className="dd-green-fill" />
        <path d="M11 12.5 l3.6 3.6 l7.4 -7.4" className="dd-check" />
        <text x="28" y="16" className="dd-green-text">
          {text.verified}
        </text>
      </g>

      {stages.map((label, index) => {
        const cx = centers[index];
        const isVerify = index === stages.length - 1;
        return (
          <g key={label}>
            <text x={cx} y="69" textAnchor="middle" className="dd-mono dd-micro">
              {`0${index + 1}`}
            </text>
            <rect
              x={cx - nodeWidth / 2}
              y="78"
              width={nodeWidth}
              height="30"
              rx="15"
              className={isVerify ? "dd-node-accent" : "dd-node"}
            />
            <text
              x={cx}
              y="97"
              textAnchor="middle"
              className={isVerify ? "dd-node-text dd-node-text-accent" : "dd-node-text"}
            >
              {label}
            </text>
            {index < stages.length - 1 ? (
              <line
                x1={cx + nodeWidth / 2 + 3}
                y1="93"
                x2={centers[index + 1] - nodeWidth / 2 - 5}
                y2="93"
                className="dd-arrow-accent"
                markerEnd="url(#dd-hero-arrow)"
              />
            ) : null}
          </g>
        );
      })}

      <line x1="544" y1="108" x2="544" y2="142" className="dd-arrow" strokeDasharray="3 3" />
      <line x1="631" y1="108" x2="631" y2="142" className="dd-arrow" strokeDasharray="3 3" />

      <g>
        <rect x="466" y="142" width="100" height="24" rx="12" className="dd-node" />
        <circle cx="480" cy="154" r="3" className="dd-dot-accent" />
        <text x="488" y="158" className="dd-node-text">
          {text.kernel}
        </text>
      </g>
      <g>
        <rect x="588" y="142" width="86" height="24" rx="12" className="dd-green-fill" />
        <path d="M598 154.5 l3.2 3.2 l6.6 -6.6" className="dd-check" />
        <text x="612" y="158" className="dd-green-text dd-green-text-sm">
          {text.verify} 5/5
        </text>
      </g>

      <path
        d="M462 158 C 396 176, 282 168, 198 130"
        className="dd-arrow-accent"
        fill="none"
        markerEnd="url(#dd-hero-arrow)"
      />
    </svg>
  );
}
