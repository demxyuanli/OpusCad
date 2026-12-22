import { useMemo, useState } from "react";

import DesignDocPanel from "./DesignDocPanel";
import DesignBlockView from "./design/DesignBlocks";
import { getDesignDocument } from "./design";
import { getHelpGuide } from "./help/content";
import { useI18n } from "./i18n";
import { BlueprintIcon, HelpIcon, ToolIcon } from "./Icons";
import { toolApprovalLabel, toolDescriptionLabel } from "./labels";
import type { HarnessSnapshot } from "./types";

type HelpTopic = "guide" | "tools" | "design";

type HelpPanelProps = {
  harness: HarnessSnapshot | null;
};

export default function HelpPanel({ harness }: HelpPanelProps) {
  const { t, locale } = useI18n();
  const [topic, setTopic] = useState<HelpTopic>("guide");
  const guide = useMemo(() => getHelpGuide(locale), [locale]);
  const designDoc = useMemo(() => getDesignDocument(locale), [locale]);
  const tools = harness?.tools ?? [];

  return (
    <div className="help-shell">
      <nav className="help-nav" aria-label={t("help.navTitle")}>
        <div className="help-nav-title">{t("help.navTitle")}</div>
        <button
          type="button"
          className={`help-nav-item ${topic === "guide" ? "active" : ""}`}
          onClick={() => setTopic("guide")}
          aria-current={topic === "guide" ? "page" : undefined}
        >
          <span className="help-nav-icon">
            <HelpIcon size={14} />
          </span>
          <span className="help-nav-copy">
            <strong>{t("help.topicGuide")}</strong>
            <small>{t("help.topicGuideDesc")}</small>
          </span>
        </button>
        <button
          type="button"
          className={`help-nav-item ${topic === "tools" ? "active" : ""}`}
          onClick={() => setTopic("tools")}
          aria-current={topic === "tools" ? "page" : undefined}
        >
          <span className="help-nav-icon">
            <ToolIcon size={14} />
          </span>
          <span className="help-nav-copy">
            <strong>{t("help.topicTools")}</strong>
            <small>{t("help.topicToolsDesc")}</small>
          </span>
        </button>
        <button
          type="button"
          className={`help-nav-item ${topic === "design" ? "active" : ""}`}
          onClick={() => setTopic("design")}
          aria-current={topic === "design" ? "page" : undefined}
        >
          <span className="help-nav-icon">
            <BlueprintIcon size={14} />
          </span>
          <span className="help-nav-copy">
            <strong>
              {t("help.topicDesign")}
              <span className="help-nav-tag">v2.0</span>
            </strong>
            <small>{t("help.topicDesignDesc")}</small>
          </span>
        </button>
      </nav>
      <div className="help-main">
        {topic === "guide" ? (
          <div className="help-scroll">
            <header className="help-head">
              <span className="design-kicker">{guide.kicker}</span>
              <h1>{guide.title}</h1>
              <p className="help-summary">{guide.summary}</p>
            </header>
            {guide.sections.map((section) => (
              <section className="help-section" key={section.id}>
                <div className="design-section-head">
                  <span className="design-kicker">{section.kicker}</span>
                  <h2>{section.title}</h2>
                  <p className="design-summary">{section.summary}</p>
                </div>
                {section.blocks.map((block, index) => (
                  <DesignBlockView
                    key={`${section.id}-${index}`}
                    block={block}
                    doc={designDoc}
                  />
                ))}
              </section>
            ))}
          </div>
        ) : null}
        {topic === "tools" ? (
          <div className="help-scroll">
            <header className="help-head">
              <span className="design-kicker">HELP / TOOLS</span>
              <h1>{t("help.toolsTitle")}</h1>
              <p className="help-summary">{t("help.toolsSummary")}</p>
              <div className="help-head-meta">
                <span className="help-count-pill">
                  {t("help.toolsCount", { count: tools.length })}
                </span>
              </div>
            </header>
            {tools.length ? (
              <div className="help-tool-grid">
                {tools.map((tool) => (
                  <div className="tool-row" key={tool.name}>
                    <div className="tool-row-main">
                      <code>{tool.name}</code>
                      <span className="approval-pill">
                        {toolApprovalLabel(tool.approval, t)}
                      </span>
                    </div>
                    <div className="tool-row-desc">
                      {toolDescriptionLabel(tool.name, tool.description, t)}
                    </div>
                  </div>
                ))}
              </div>
            ) : (
              <div className="empty-state">{t("help.toolsEmpty")}</div>
            )}
          </div>
        ) : null}
        {topic === "design" ? <DesignDocPanel /> : null}
      </div>
    </div>
  );
}
