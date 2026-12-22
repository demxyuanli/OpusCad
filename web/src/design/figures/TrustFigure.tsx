import type { TrustFigureText } from "../types";
import { wrapLabel } from "./helpers";

const BOX_X = [14, 124, 234, 344, 454, 564];
const BOX_WIDTH = 98;
const BOX_Y = 44;
const BOX_HEIGHT = 46;
const EVAL_BOX_X = [28, 255, 482];
const EVAL_BOX_WIDTH = 170;
const EVAL_BOX_Y = 214;
const EVAL_BOX_HEIGHT = 34;

export default function TrustFigure({ text }: { text: TrustFigureText }) {
  return (
    <svg className="dd-svg" viewBox="0 0 680 300" role="img" aria-label={text.evalTitle}>
      <defs>
        <marker
          id="dd-trust-arrow"
          viewBox="0 0 8 8"
          refX="6.5"
          refY="4"
          markerWidth="6"
          markerHeight="6"
          orient="auto-start-reverse"
        >
          <path d="M0 0.8 7 4 0 7.2 Z" className="dd-arrow-head" />
        </marker>
        <marker
          id="dd-trust-arrow-red"
          viewBox="0 0 8 8"
          refX="6.5"
          refY="4"
          markerWidth="6"
          markerHeight="6"
          orient="auto-start-reverse"
        >
          <path d="M0 0.8 7 4 0 7.2 Z" className="dd-arrow-head-red" />
        </marker>
        <marker
          id="dd-trust-arrow-amber"
          viewBox="0 0 8 8"
          refX="6.5"
          refY="4"
          markerWidth="6"
          markerHeight="6"
          orient="auto-start-reverse"
        >
          <path d="M0 0.8 7 4 0 7.2 Z" className="dd-arrow-head-amber" />
        </marker>
      </defs>

      {text.stages.map((stage, index) => {
        const x = BOX_X[index];
        const isKernel = index === 3;
        const isVerify = index === 4;
        const cls = isVerify ? "dd-box dd-box-green" : isKernel ? "dd-box dd-box-accent" : "dd-box";
        const lines = wrapLabel(stage, 18, 2);
        return (
          <g key={stage}>
            <rect x={x} y={BOX_Y} width={BOX_WIDTH} height={BOX_HEIGHT} rx="8" className={cls} />
            {lines.map((line, lineIndex) => {
              const y = lines.length === 1 ? BOX_Y + 28 : BOX_Y + 21 + lineIndex * 12;
              return (
                <text
                  key={`${stage}-${lineIndex}`}
                  x={x + BOX_WIDTH / 2}
                  y={y}
                  textAnchor="middle"
                  className={isVerify ? "dd-box-text dd-green-text" : "dd-box-text"}
                >
                  {line}
                </text>
              );
            })}
            {index < text.stages.length - 1 ? (
              <line
                x1={x + BOX_WIDTH + 1}
                y1={BOX_Y + BOX_HEIGHT / 2}
                x2={BOX_X[index + 1] - 4}
                y2={BOX_Y + BOX_HEIGHT / 2}
                className="dd-arrow"
                markerEnd="url(#dd-trust-arrow)"
              />
            ) : null}
          </g>
        );
      })}

      <line
        x1={BOX_X[4] + BOX_WIDTH / 2}
        y1={BOX_Y + BOX_HEIGHT}
        x2={BOX_X[4] + BOX_WIDTH / 2}
        y2="98"
        className="dd-arrow-red"
        markerEnd="url(#dd-trust-arrow-red)"
      />

      <rect x="234" y="102" width="320" height="42" rx="8" className="dd-red-fill" />
      <text x="394" y="119" textAnchor="middle" className="dd-red-title">
        {text.failureTitle}
      </text>
      <text x="394" y="134" textAnchor="middle" className="dd-red-text dd-small-copy">
        {text.failureText}
      </text>

      <path
        d="M234 123 C 196 138, 158 126, 166 94"
        className="dd-arrow-amber"
        fill="none"
        strokeDasharray="4 4"
        markerEnd="url(#dd-trust-arrow-amber)"
      />
      <text x="172" y="148" textAnchor="middle" className="dd-amber-text dd-legend-text">
        {text.feedback}
      </text>

      <rect x="14" y="176" width="652" height="108" rx="10" className="dd-eval-band" />
      <text x="28" y="198" className="dd-band-title">
        {text.evalTitle}
      </text>

      {text.evalSteps.map((step, index) => {
        const x = EVAL_BOX_X[index];
        return (
          <g key={step}>
            <rect
              x={x}
              y={EVAL_BOX_Y}
              width={EVAL_BOX_WIDTH}
              height={EVAL_BOX_HEIGHT}
              rx="7"
              className="dd-box"
            />
            <text x={x + EVAL_BOX_WIDTH / 2} y={EVAL_BOX_Y + 20.5} textAnchor="middle" className="dd-box-text">
              {step}
            </text>
            {index < text.evalSteps.length - 1 ? (
              <line
                x1={x + EVAL_BOX_WIDTH + 4}
                y1={EVAL_BOX_Y + EVAL_BOX_HEIGHT / 2}
                x2={EVAL_BOX_X[index + 1] - 8}
                y2={EVAL_BOX_Y + EVAL_BOX_HEIGHT / 2}
                className="dd-arrow"
                markerEnd="url(#dd-trust-arrow)"
              />
            ) : null}
          </g>
        );
      })}

      <path
        d={`M${EVAL_BOX_X[2] + EVAL_BOX_WIDTH / 2} ${EVAL_BOX_Y + EVAL_BOX_HEIGHT} V 260 H ${EVAL_BOX_X[0] + EVAL_BOX_WIDTH / 2} V ${EVAL_BOX_Y + EVAL_BOX_HEIGHT + 4}`}
        className="dd-arrow"
        fill="none"
        markerEnd="url(#dd-trust-arrow)"
      />
    </svg>
  );
}
