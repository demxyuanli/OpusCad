export type DesignFigureId =
  | "hero"
  | "layout"
  | "loop"
  | "turn"
  | "capability"
  | "architecture"
  | "trust"
  | "roadmap";

export type DesignTone = "accent" | "green" | "amber" | "muted";

export interface DesignPillar {
  glyph: string;
  tag: string;
  title: string;
  body: string;
}

export interface DesignCard {
  tag?: string;
  title: string;
  body: string;
  tone?: DesignTone;
}

export interface DesignStep {
  index: string;
  title: string;
  body: string;
  tag?: string;
}

export interface DesignDecision {
  id: string;
  question: string;
  recommendation: string;
  alternatives: string;
}

export type DesignBlock =
  | { kind: "lead"; text: string }
  | { kind: "paragraph"; text: string }
  | { kind: "bullets"; items: string[] }
  | { kind: "pillars"; items: DesignPillar[] }
  | { kind: "cards"; columns?: 2 | 3; items: DesignCard[] }
  | { kind: "steps"; items: DesignStep[] }
  | { kind: "figure"; figure: DesignFigureId; caption: string; legend?: string[] }
  | { kind: "table"; headers: string[]; rows: string[][]; caption?: string }
  | { kind: "callout"; tone: DesignTone; title: string; text: string }
  | { kind: "decisions"; items: DesignDecision[] };

export interface DesignSection {
  id: string;
  kicker: string;
  title: string;
  summary: string;
  blocks: DesignBlock[];
}

export interface HeroFigureText {
  prompt: string;
  plan: string;
  act: string;
  verify: string;
  kernel: string;
  verified: string;
}

export interface LayoutFigureText {
  windowTitle: string;
  rail: string;
  agent: string;
  viewport: string;
  dock: string;
  tabs: string[];
}

export interface LoopFigureText {
  center: string;
  centerSub: string;
  nodes: string[];
  contextTitle: string;
  contextItems: string[];
  gatesTitle: string;
  gates: string[];
}

export interface TurnFigureText {
  userPrompt: string;
  planTitle: string;
  stepStateDone: string;
  stepStateRunning: string;
  stepStateQueued: string;
  steps: string[];
  checkpoint: string;
  thought: string;
  toolName: string;
  toolArgs: string;
  metrics: string[];
  verification: string;
  reply: string;
  chips: string[];
  callouts: string[];
}

export interface CapabilityFigureText {
  phases: string[];
  stages: { title: string; caption: string }[];
}

export interface ArchitectureFigureText {
  layers: string[];
  current: string;
  planned: string;
}

export interface TrustFigureText {
  stages: string[];
  failureTitle: string;
  failureText: string;
  feedback: string;
  evalTitle: string;
  evalSteps: string[];
}

export interface RoadmapFigureText {
  phases: { code: string; title: string; tag: string }[];
  axisStart: string;
  axisEnd: string;
}

export interface DesignFigureText {
  hero: HeroFigureText;
  layout: LayoutFigureText;
  loop: LoopFigureText;
  turn: TurnFigureText;
  capability: CapabilityFigureText;
  architecture: ArchitectureFigureText;
  trust: TrustFigureText;
  roadmap: RoadmapFigureText;
}

export interface DesignDocumentContent {
  badge: string;
  title: string;
  subtitle: string;
  meta: { label: string; value: string }[];
  tocLabel: string;
  figureLabel: string;
  tableLabel: string;
  recommendationLabel: string;
  alternativesLabel: string;
  footerTitle: string;
  footerText: string;
  topLabel: string;
  sections: DesignSection[];
  figures: DesignFigureText;
}
