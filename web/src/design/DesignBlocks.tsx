import type { DesignBlock, DesignDocumentContent } from "./types";
import { DesignFigure } from "./figures";

type DesignBlockViewProps = {
  block: DesignBlock;
  doc: DesignDocumentContent;
  figureNumber?: number;
  tableNumber?: number;
};

function pad(value: number): string {
  return String(value).padStart(2, "0");
}

export default function DesignBlockView({
  block,
  doc,
  figureNumber,
  tableNumber,
}: DesignBlockViewProps) {
  switch (block.kind) {
    case "lead":
      return <p className="design-lead">{block.text}</p>;
    case "paragraph":
      return <p className="design-para">{block.text}</p>;
    case "bullets":
      return (
        <ul className="design-bullets">
          {block.items.map((item, index) => (
            <li key={index}>{item}</li>
          ))}
        </ul>
      );
    case "pillars":
      return (
        <div className="design-pillars">
          {block.items.map((pillar) => (
            <article className="design-pillar" key={pillar.glyph}>
              <div className="design-pillar-top">
                <span className="design-pillar-glyph">{pillar.glyph}</span>
                <span className="design-pillar-tag">{pillar.tag}</span>
              </div>
              <h3>{pillar.title}</h3>
              <p>{pillar.body}</p>
            </article>
          ))}
        </div>
      );
    case "cards":
      return (
        <div className={`design-cards cols-${block.columns ?? 2}`}>
          {block.items.map((card, index) => (
            <article
              className={`design-card tone-${card.tone ?? "default"}`}
              key={`${card.title}-${index}`}
            >
              {card.tag ? <span className="design-card-tag">{card.tag}</span> : null}
              <h3>{card.title}</h3>
              <p>{card.body}</p>
            </article>
          ))}
        </div>
      );
    case "steps":
      return (
        <div className="design-steps">
          {block.items.map((step) => (
            <article className="design-step" key={step.index}>
              <div className="design-step-index">{step.index}</div>
              <div className="design-step-body">
                <div className="design-step-head">
                  <h3>{step.title}</h3>
                  {step.tag ? <span className="design-step-tag">{step.tag}</span> : null}
                </div>
                <p>{step.body}</p>
              </div>
            </article>
          ))}
        </div>
      );
    case "figure":
      return (
        <figure className="design-figure">
          <figcaption className="design-figure-head">
            <span className="design-figure-no">
              {doc.figureLabel} {pad(figureNumber ?? 1)}
            </span>
            <span className="design-figure-caption">{block.caption}</span>
          </figcaption>
          <div className={`design-figure-frame figure-${block.figure}`}>
            <DesignFigure id={block.figure} text={doc.figures} />
          </div>
          {block.legend?.length ? (
            <ol className="design-legend">
              {block.legend.map((item, index) => (
                <li key={index}>
                  <span className="design-legend-no">{index + 1}</span>
                  <span>{item}</span>
                </li>
              ))}
            </ol>
          ) : null}
        </figure>
      );
    case "table":
      return (
        <div className="design-table-block">
          <div className="design-table-caption">
            <span className="design-table-no">
              {doc.tableLabel} {pad(tableNumber ?? 1)}
            </span>
            {block.caption ? <span>{block.caption}</span> : null}
          </div>
          <div className="design-table-wrap">
            <table className="design-table">
              <thead>
                <tr>
                  {block.headers.map((header) => (
                    <th key={header} scope="col">
                      {header}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {block.rows.map((row, rowIndex) => (
                  <tr key={rowIndex}>
                    {row.map((cell, cellIndex) => (
                      <td key={cellIndex} className={cellIndex === 0 ? "is-key" : ""}>
                        {cell}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      );
    case "callout":
      return (
        <aside className={`design-callout tone-${block.tone}`}>
          <div className="design-callout-title">{block.title}</div>
          <p>{block.text}</p>
        </aside>
      );
    case "decisions":
      return (
        <div className="design-decisions">
          {block.items.map((decision) => (
            <article className="design-decision" key={decision.id}>
              <div className="design-decision-head">
                <span className="design-decision-id">{decision.id}</span>
                <h3>{decision.question}</h3>
              </div>
              <div className="design-decision-row">
                <span className="design-pill design-pill-accent">{doc.recommendationLabel}</span>
                <p>{decision.recommendation}</p>
              </div>
              <div className="design-decision-row">
                <span className="design-pill">{doc.alternativesLabel}</span>
                <p>{decision.alternatives}</p>
              </div>
            </article>
          ))}
        </div>
      );
    default:
      return null;
  }
}
