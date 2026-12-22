import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import DesignBlockView from "./design/DesignBlocks";
import { getDesignDocument } from "./design";
import { DesignFigure } from "./design/figures";
import { useI18n } from "./i18n";

export default function DesignDocPanel() {
  const { locale } = useI18n();
  const doc = useMemo(() => getDesignDocument(locale), [locale]);
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const sectionRefs = useRef<Record<string, HTMLElement | null>>({});
  const [activeId, setActiveId] = useState(doc.sections[0]?.id ?? "");

  const blockNumbers = useMemo(() => {
    let figure = 0;
    let table = 0;
    const map: Record<string, { figure?: number; table?: number }> = {};
    for (const section of doc.sections) {
      section.blocks.forEach((block, index) => {
        const key = `${section.id}:${index}`;
        if (block.kind === "figure") {
          figure += 1;
          map[key] = { figure };
        } else if (block.kind === "table") {
          table += 1;
          map[key] = { table };
        }
      });
    }
    return map;
  }, [doc]);

  useEffect(() => {
    setActiveId(doc.sections[0]?.id ?? "");
    if (scrollRef.current) {
      scrollRef.current.scrollTop = 0;
    }
  }, [doc]);

  const jumpTo = useCallback((id: string) => {
    const container = scrollRef.current;
    const node = sectionRefs.current[id];
    if (!container || !node) {
      return;
    }
    const offset =
      node.getBoundingClientRect().top -
      container.getBoundingClientRect().top +
      container.scrollTop -
      54;
    container.scrollTo({ top: Math.max(0, offset), behavior: "smooth" });
  }, []);

  const handleScroll = useCallback(() => {
    const container = scrollRef.current;
    if (!container) {
      return;
    }
    const top = container.getBoundingClientRect().top;
    let current = doc.sections[0]?.id ?? "";
    for (const section of doc.sections) {
      const node = sectionRefs.current[section.id];
      if (node && node.getBoundingClientRect().top - top <= 96) {
        current = section.id;
      }
    }
    setActiveId((previous) => (previous === current ? previous : current));
  }, [doc]);

  const backToTop = useCallback(() => {
    scrollRef.current?.scrollTo({ top: 0, behavior: "smooth" });
  }, []);

  return (
    <div className="design-doc" ref={scrollRef} onScroll={handleScroll}>
      <header className="design-hero">
        <div className="design-hero-copy">
          <span className="design-badge">
            <span className="design-badge-dot" />
            {doc.badge}
          </span>
          <h1>{doc.title}</h1>
          <p className="design-subtitle">{doc.subtitle}</p>
          <div className="design-meta">
            {doc.meta.map((item) => (
              <div className="design-meta-item" key={item.label}>
                <span>{item.label}</span>
                <strong>{item.value}</strong>
              </div>
            ))}
          </div>
        </div>
        <div className="design-hero-art">
          <DesignFigure id="hero" text={doc.figures} />
        </div>
      </header>

      <nav className="design-toc" aria-label={doc.tocLabel}>
        <span className="design-toc-label">{doc.tocLabel}</span>
        <div className="design-toc-pills">
          {doc.sections.map((section) => (
            <button
              key={section.id}
              type="button"
              className={`design-toc-pill ${activeId === section.id ? "active" : ""}`}
              onClick={() => jumpTo(section.id)}
            >
              {section.kicker.split("/")[0].trim()} · {section.title}
            </button>
          ))}
        </div>
        <button
          type="button"
          className="design-top-btn"
          onClick={backToTop}
          title={doc.topLabel}
          aria-label={doc.topLabel}
        >
          ↑
        </button>
      </nav>

      <div className="design-sections">
        {doc.sections.map((section) => (
          <article
            className="design-section"
            key={section.id}
            id={`design-section-${section.id}`}
            ref={(node) => {
              sectionRefs.current[section.id] = node;
            }}
          >
            <div className="design-section-head">
              <span className="design-kicker">{section.kicker}</span>
              <h2>{section.title}</h2>
              <p className="design-summary">{section.summary}</p>
            </div>
            {section.blocks.map((block, index) => {
              const numbers = blockNumbers[`${section.id}:${index}`] ?? {};
              return (
                <DesignBlockView
                  key={`${section.id}-${index}`}
                  block={block}
                  doc={doc}
                  figureNumber={numbers.figure}
                  tableNumber={numbers.table}
                />
              );
            })}
          </article>
        ))}
      </div>

      <footer className="design-footer">
        <span className="design-footer-kicker">{doc.footerTitle}</span>
        <p>{doc.footerText}</p>
      </footer>
    </div>
  );
}
