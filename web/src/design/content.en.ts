import type { DesignDocumentContent } from "./types";

const content: DesignDocumentContent = {
  badge: "DESIGN BLUEPRINT / v2.0 / D1–D4 CONFIRMED",
  title: "3DExplorer · AI CAD Agent Harness",
  subtitle:
    "A clean, recognizable workbench where a language model plans, a B-Rep kernel verifies, and every modeling turn is replayable.",
  meta: [
    { label: "Positioning", value: "AI CAD Agent Harness" },
    { label: "Status", value: "R1–R4 implemented and verified" },
    { label: "Read time", value: "About 8 minutes" },
    { label: "Scope", value: "UX / Agent / Features / Architecture / Eval" },
  ],
  tocLabel: "Contents",
  figureLabel: "Figure",
  tableLabel: "Table",
  recommendationLabel: "Recommended",
  alternativesLabel: "Alternatives",
  footerTitle: "Next horizon",
  footerText:
    "D1–D4 are confirmed; R1–R4 plus named parameter expressions, feature bindings (scalar/vector/integer/axis/constraint dimensions), sketch-driven extrude/revolve/loft/path_sweep, sketch constraint solving, and multi-wire holes/cut/common booleans are implemented and verified by cargo check, the frontend build, the release build, and the 97-scenario eval baseline. Future work can add direct 3D edit handles, arc/circle constraints, and NURBS surface modeling.",
  topLabel: "Back to top",
  sections: [
    {
      id: "positioning",
      kicker: "01 / POSITIONING",
      title: "Why an AI CAD Agent Harness",
      summary: "From a working prototype to a product with a clear point of view.",
      blocks: [
        {
          kind: "lead",
          text: "The system already closes the loop from natural language to tool calls, the dogs B-Rep kernel, five-gate verification, and the native rustcoin3d viewport. What it still feels like is a developer console with a 3D window attached. The next step is not more buttons; it is a coherent harness in which the agent is observable, the geometry is trustworthy, and the application is instantly recognizable as a CAD instrument.",
        },
        {
          kind: "pillars",
          items: [
            {
              glyph: "01",
              tag: "VERIFY FIRST",
              title: "Evidence before presentation",
              body: "The model may propose any geometric intent, but only a shape that passes all five checks reaches the viewport or the document. Trust comes from inspectable evidence, not model confidence.",
            },
            {
              glyph: "02",
              tag: "PARAMETRIC TRUTH",
              title: "The feature program is the source of truth",
              body: "A document is a replayable feature history, not a mesh snapshot. Every step is editable, replayable, undoable, and portable as a project file.",
            },
            {
              glyph: "03",
              tag: "HARNESS, NOT CHAT",
              title: "A constrained execution base",
              body: "Provider, tools, sandbox, approval, and evaluation are swappable parts. The agent acts inside explicit permissions; the human keeps the decisive approvals.",
            },
          ],
        },
        {
          kind: "cards",
          columns: 2,
          items: [
            {
              tag: "TODAY",
              tone: "muted",
              title: "Prototype traits",
              body: "Debug-console feel with 19 basic tools. Fixed three-column layout with a small bottom dock. Linear single-pass chat with little sense of plan, checkpoints, or recovery. No distinct CAD identity in the interface.",
            },
            {
              tag: "TARGET",
              tone: "accent",
              title: "Harness traits",
              body: "Instrument-grade workbench with tiered tools (query, model, view, IO, document, eval). A titlebar help icon opens the Help dialog, where the design document is one item; the right dock hosts inspection, parameters, workspace, evaluation, and runtime. Agent has modes, plans, checkpoints, and verification seals. One coherent Precision Blueprint visual language.",
            },
          ],
        },
        {
          kind: "callout",
          tone: "accent",
          title: "Thesis",
          text: "A CAD agent earns trust when every action is visible, every geometric claim is verified, and every turn can be undone.",
        },
      ],
    },
    {
      id: "workbench",
      kicker: "02 / IDENTITY & WORKBENCH",
      title: "A clean, recognizable workspace",
      summary: "Design is not a repaint; it is how the workflow becomes legible at a glance.",
      blocks: [
        {
          kind: "lead",
          text: "Clean and recognizable means a user can tell within one second where the task lives, what the agent is doing, and what the model looks like. The workspace stays three-zone: a collapsible navigation rail, an agent task stream with a visible plan, and the right-side viewport plus a dock; help does not occupy the dock permanently and instead lives behind a ? icon in the titlebar, with this design document as one help item.",
        },
        {
          kind: "figure",
          figure: "layout",
          caption:
            "Target workspace anatomy. A ? help icon sits in the titlebar before the window controls; clicking it opens Help as a dialog, showing this design document as the Design blueprint topic without taking dock or viewport space.",
          legend: [
            "Navigation rail: sessions, starters, kernel primitives, scenes, provider and settings; collapses to reclaim canvas.",
            "Agent task stream: one rail per turn with flat rows, tool rows carrying the verification result inline, checkpoint dividers, and a fixed approval inbox above the composer.",
            "Native viewport: the primary canvas; document tabs, standard views, display modes, and undo/redo sit on its edge.",
            "Right dock: Inspector, Parameters, Workspace, Evaluation, Runtime; the ? icon in the titlebar opens the Help dialog with Quick start, Tool reference, and Design blueprint.",
          ],
        },
        {
          kind: "cards",
          columns: 2,
          items: [
            {
              tag: "PRINCIPLE",
              title: "Canvas first",
              body: "The viewport is the hero. The rail collapses, the dock expands only while reading, and chrome recedes whenever the model changes.",
            },
            {
              tag: "PRINCIPLE",
              title: "Evidence in flow",
              body: "Tool rows carry the verification result, volume, bounding box, and duration inline, and collapse to one summary line until expanded. Users do not hunt through another panel to learn whether a step worked.",
            },
            {
              tag: "PRINCIPLE",
              title: "Progressive disclosure",
              body: "Reasoning, raw parameters, and history stay collapsible. The first screen shows only what the current task needs.",
            },
            {
              tag: "PRINCIPLE",
              title: "CAD-specific language",
              body: "Monospace metrics, blueprint grids only in empty canvas and figures, technical dimension lines, and a strict semantic palette: green verified, amber awaiting approval, red failed.",
            },
          ],
        },
        {
          kind: "table",
          caption: "Zone responsibilities and current implementation",
          headers: ["Zone", "Responsibility", "Current implementation"],
          rows: [
            [
              "Left rail",
              "Sessions, starters, primitives, scenes, settings",
              "Collapsible 54px icon rail; provider and settings entries stay available",
            ],
            [
              "Agent stream",
              "Conversation, plan, tool rows, approvals",
              "Work-mode selector, plan confirmation and steps, checkpoint dividers and rewind, inline verification results, structured hints",
            ],
            [
              "Viewport",
              "Native B-Rep rendering",
              "Document tabs, undo/redo, display modes, standard views, camera reset, and viewport capture",
            ],
            [
              "Right dock",
              "Inspection and supporting tools",
              "Inspector, Parameters feature-tree form, Workspace, Evaluation, Runtime; help is a titlebar icon dialog",
            ],
            [
              "Status bar",
              "Renderer health, frames, selection",
              "Units, volume/area, latest verification summary, display mode, selected entity",
            ],
          ],
        },
        {
          kind: "callout",
          tone: "accent",
          title: "Visual direction: Precision Blueprint",
          text: "Keep the existing dark, midnight, and light theme system. Anchor identity with one cobalt accent, semantic amber for approvals and green for verification, blueprint grids reserved for empty canvas and diagrams, and monospace numbers everywhere a CAD measurement appears.",
        },
      ],
    },
    {
      id: "agent",
      kicker: "03 / AGENT MODEL",
      title: "Agent collaboration 2.0",
      summary:
        "From a chat box that guesses commands to a collaborator that plans, verifies, and can be rewound.",
      blocks: [
        {
          kind: "lead",
          text: "Every iteration reads a live snapshot of the workspace: active document, shape metrics, feature history with 1-based indices, viewport mode and selection, and sandbox files. The agent should first form a plan, then execute one verified action at a time, reflect on failures with structured hints, and hand control back to the user at explicit gates.",
        },
        {
          kind: "figure",
          figure: "loop",
          caption:
            "The CAD agent loop. Verification and human approval are gates inside the loop, not steps after it.",
        },
        {
          kind: "cards",
          columns: 2,
          items: [
            {
              tag: "ASK",
              title: "Read-only answers",
              body: "Query the model, history, or verification report without mutating the document. Safe for explanation and audit.",
            },
            {
              tag: "PLAN",
              title: "Plan before action",
              body: "Produce an explicit step plan with expected tool calls. Nothing is executed until the user confirms.",
            },
            {
              tag: "BUILD",
              title: "Execute with approvals",
              body: "Run modeling and editing tools directly; file IO, project saves, and destructive actions still pause for approval.",
            },
            {
              tag: "INSPECT",
              title: "Measure and examine",
              body: "Measure distances, angles, and radii; query faces, edges, and topology; prepare a verification or section report.",
            },
          ],
        },
        {
          kind: "figure",
          figure: "turn",
          caption:
            "Anatomy of an upgraded agent turn: plan rail, checkpoint, one action card, verification seal, and a concise synthesis with next actions.",
          legend: [
            "Plan first: the turn opens with a visible, checkable sequence of steps.",
            "One action, one card: arguments, metrics, and errors stay attached to the tool call.",
            "Verification seal: every mutating tool shows the five-gate result before it is accepted.",
            "Checkpoint marker: each turn is a named restore point that can be rewound as a unit.",
            "Collapsed reasoning: thinking is available on demand and never crowds the result.",
          ],
        },
        {
          kind: "bullets",
          items: [
            "Context protocol: system prompt plus live workspace snapshot, selected entity, recent timeline, and optional viewport capture for vision models.",
            "Plan and approval gates: Plan mode never writes to the document; risky IO and destructive calls block in a fixed approval inbox above the composer.",
            "Checkpoints: each agent turn creates a named checkpoint; users can rewind a whole turn or undo a single feature.",
            "Self-correction: tool errors and failed verification return a structured envelope (what failed, which feature, what to try next) with a bounded retry budget.",
            "Vision loop (R4): a viewport.capture tool feeds the current frame to multimodal models so the agent can look at the result before revising it.",
          ],
        },
      ],
    },
    {
      id: "features",
      kicker: "04 / CAD CAPABILITY",
      title: "From primitives to parametric features",
      summary:
        "Expand depth where dogs already provides real kernel backing, gated by verification and replay.",
      blocks: [
        {
          kind: "lead",
          text: "Primitives, booleans, transforms, and fillets prove the verification-first pipeline. R3 adds wedge, chamfer, shell, pattern, mirror, and sweep on real dogs kernels, introduces stable FeatureId/name identity and query tools, and upgrades the project format to v3; named parameter expressions (arithmetic, pi, math functions, dependency graph with cycle detection) and feature parameter bindings introduced project format v4; the latest step adds sketch-driven extrude and revolve, sketch constraint solving, loft, and path sweep via dogs planar prism/revolve and BRepOffsetAPI_ThruSections, with profile validation, constraints, inner holes, loft sections, path polylines, fusion into active models, editable plane/profile/constraints/holes/sections/path/height/axis/angle/ruled, angle_deg and constraint_<index>_value binding, and project format v5 (compatible with v1/v2/v3/v4); parameter bindings now also cover vector components (translate/rotate), integers (pattern count / sweep steps), and the revolve axis selector for 21 static bindable parameters plus dynamic constraint dimension bindings. Every feature follows validate parameters, replay, five-gate verification, and atomic rollback on failure.",
        },
        {
          kind: "figure",
          figure: "capability",
          caption:
            "Capability ladder backed by dogs: each step adds real kernels, not UI placeholders.",
        },
        {
          kind: "table",
          caption: "Tool domains and shipped tools",
          headers: ["Tool domain", "Purpose", "Shipped tools", "Approval"],
          rows: [
            [
              "Query",
              "Measure and inspect geometry",
              "query.measure, query.topology, query.section",
              "auto",
            ],
            [
              "Model",
              "Create and modify B-Rep features",
              "geometry.chamfer, geometry.shell, geometry.build_wedge, geometry.pattern, geometry.mirror, geometry.sweep, geometry.extrude, geometry.revolve",
              "auto",
            ],
            ["Transform", "Move and orient solids", "geometry.transform", "auto"],
            [
              "Parameters",
              "Named expressions and feature bindings (scalar/vector/integer/axis)",
              "parameter.set, parameter.list, parameter.delete, feature.bind, feature.unbind (list allowed in read-only modes)",
              "auto",
            ],
            [
              "View",
              "Control what the user sees",
              "viewport.set_standard_view, viewport.capture (plus display modes and camera reset)",
              "auto",
            ],
            [
              "Document",
              "History, editing, checkpoint rewind",
              "feature.edit (index / id / name), document.history, document.undo/redo; checkpoint rewind is a host command",
              "auto",
            ],
            [
              "IO",
              "Files and projects",
              "file.import, file.export, project.save, project.load (project v5 with sketch features, parameters, and bindings; compatible with v1/v2/v3/v4)",
              "confirm",
            ],
            ["Eval", "Benchmarks and reports", "harness-eval with 97 scenarios (including sketch constraints, loft, and path sweep), baseline comparison, and drift report; plugin and external MCP stdio tools are schema-registered", "auto / manifest / MCP confirm"],
          ],
        },
        {
          kind: "cards",
          columns: 3,
          items: [
            {
              tag: "DATA MODEL",
              title: "Stable feature identity",
              body: "FeatureId plus name, kind, and parameter schema. Editing and replay stop depending only on positional 1-based indices.",
            },
            {
              tag: "KERNEL",
              title: "More feature kinds",
              body: "Chamfer, shell, pattern, mirror, sweep, extrude, and revolve follow one pipeline: validate parameters, replay, five-gate verify, atomic rollback on failure.",
            },
            {
              tag: "PROJECT",
              title: "Project format v5",
              body: "Named features, version migration, named parameter expressions, feature parameter bindings (21 static parameters plus constraint_<index>_value constraint dimensions), and sketch extrude/revolve/loft/path sweep features. Existing v1, v2, v3, and v4 projects still load and upgrade on save.",
            },
          ],
        },
        {
          kind: "callout",
          tone: "amber",
          title: "Definition of done",
          text: "A new feature ships only when it has a real dogs kernel path, verification coverage, feature-edit replay, a project migration, and at least two harness-eval scenarios. No fake success UI.",
        },
      ],
    },
    {
      id: "trust",
      kicker: "05 / TRUST HARNESS",
      title: "Trust and evaluation loop",
      summary:
        "The moat is not tool count; it is making an unreliable model operate inside reliable constraints.",
      blocks: [
        {
          kind: "lead",
          text: "Every tool call passes policy and approval; every geometry result is verified before it is presented; every failure rolls back atomically and returns a structured error to the model. Offline evaluation guards each tool chain against regressions with a deterministic baseline and a drift report.",
        },
        {
          kind: "figure",
          figure: "trust",
          caption:
            "Trust harness: policy gates, kernel verification, atomic rollback, and the offline evaluation loop.",
        },
        {
          kind: "table",
          caption: "Unified tool result envelope",
          headers: ["Field", "Meaning"],
          rows: [
            ["ok", "Whether the call succeeded; drives the card state and timeline"],
            ["metrics", "Volume, surface area, bounding box, topology counts, mesh stats"],
            ["verification", "Five-gate summary: topology, boundary, mesh, volume, surface area"],
            ["history", "Current feature chain and undo/redo availability"],
            ["hints", "Structured next actions and corrective advice for the model"],
            ["docs", "Affected document tab, checkpoint, and dirty state"],
          ],
        },
        {
          kind: "bullets",
          items: [
            "Evaluation grows with every capability: external-model compatibility (text tool calls, reasoning replay, truncation diagnostics), multi-turn state context, checkpoints and rewind, new features and queries, and the vision capture path.",
            "Each new tool needs at least two positive scenarios and one fault-recovery scenario before it enters the baseline.",
            "Baseline drift is a release signal: any change to run_turn or the tool catalog updates benchmarks/baseline.json together with a generated drift report.",
          ],
        },
      ],
    },
    {
      id: "architecture",
      kicker: "06 / ARCHITECTURE",
      title: "Architecture evolution",
      summary: "Add depth at the right seams; no big-bang rewrite.",
      blocks: [
        {
          kind: "lead",
          text: "The current layering stays intact: model protocol, agent orchestration, CAD bridge, render bridge, evaluation, and desktop host remain decoupled. New capability is added as modules with explicit contracts so the harness can grow without turning the agent loop into a switch statement.",
        },
        {
          kind: "figure",
          figure: "architecture",
          caption:
            "Layered architecture. Every module is implemented; R2–R4 capabilities landed at existing seams or in focused plugin modules.",
        },
        {
          kind: "table",
          headers: ["Module", "Implemented scope"],
          rows: [
            [
              "harness-cad",
              "Feature and CadDocument with stable FeatureId/names, wedge/chamfer/shell/pattern/mirror/sweep, sketch constraint solving, sketch extrude/revolve/loft/path sweep with constraints, profile validation, holes, sections, paths, and fusion, expression evaluator and parameter dependency graph with cycle detection, feature parameter bindings (21 static parameters plus constraint_<index>_value constraint dimensions) with atomic replay, query measurement and topology/section APIs, project v5.",
            ],
            [
              "harness-agent",
              "Ask/Plan/Build/Inspect work modes, plan confirmation, CP-nn checkpoints and rewind, unified result envelope, context assembler (including live parameters and bindings), structured hints with bounded self-correction, session persistence, parameter tools and sketch constraint/extrude/revolve/loft/path_sweep tools (40 built-in tools).",
            ],
            [
              "harness-ai",
              "Vision content parts (ChatMessage::UserImage), provider profiles, and DeepSeek streaming support.",
            ],
            [
              "harness-viz",
              "Offscreen PNG viewport capture, standard view presets, and selected-entity feedback into workspace state.",
            ],
            [
              "harness-eval",
              "97 scenarios (including sketch constraint solving/editing/binding/guard/recovery, tangent constraints, loft/loft edit/loft holes/loft recovery, path sweep/bent path edit/path sweep constraint binding, constraint and loft project roundtrip, parameter expression replay, cycle and binding guards, parameter bind recovery, v5 project roundtrip, vector component bindings with vector edit guards, integer pattern count binding with fractional rejection, revolve axis selector binding with invalid/off-plane rollback, sweep steps integer binding recovery, sketch extrude/revolve base, edit, fuse, multi-wire holes, hole editing/clearing, cut/common booleans, hole recovery, revolve with hole, recovery, project roundtrip, and parameter binding, session archive, checkpoint restore rollback, search index + backup, backup restore lifecycle, and MCP stdio tools/denial/error recovery), baseline JSON, drift report, plugin tooling, and recovery-path coverage.",
            ],
            [
              "apps/desktop",
              "Commands for checkpoints, modes, plan confirmation, views, capture, and document parameters/bindings; session and checkpoint persistence on disk; platform abstraction preserved.",
            ],
            [
              "web",
              "Precision Blueprint tokens, titlebar help dialog, mode selector, plan confirmation, plan rail, verification seals, checkpoint chips and rewind, in-app design blueprint, and document parameter/binding editors in the Parameters dock.",
            ],
            [
              "New modules",
              "harness-plugin (schema-driven tool and plugin registry, MCP manifest conversion, external MCP stdio client with initialize/tools/list/tools/call, approval and cleanup); query lives in harness-cad::query and session persistence in harness-agent::persistence.",
            ],
          ],
        },
        {
          kind: "callout",
          tone: "accent",
          title: "Maintainability guardrails",
          text: "Keep Rust source files at or below 800 lines and split anything over 1000. Split frontend components by responsibility the same way. Every new tool is registered through schema-driven definitions, not hard-coded branches.",
        },
      ],
    },
    {
      id: "roadmap",
      kicker: "07 / ROADMAP",
      title: "Phased roadmap",
      summary: "Four independently shippable phases, each with an exit gate.",
      blocks: [
        {
          kind: "figure",
          figure: "roadmap",
          caption:
            "Phase sequence. R1–R4 are all implemented and verified by the builds and the 97-scenario eval baseline.",
        },
        {
          kind: "steps",
          items: [
            {
              index: "R1",
              tag: "Implemented",
              title: "Identity and workbench shell",
              body: "Precision Blueprint tokens; icon-rail collapse; plan rail, verification seals, and checkpoint markers; status bar units and latest verification summary; titlebar help icon and help dialog; this design document lives as the Design blueprint topic in app help.",
            },
            {
              index: "R2",
              tag: "Implemented",
              title: "Agent collaboration 2.0",
              body: "Ask / Plan / Build / Inspect modes with write-tool boundaries, plan confirmation and rejection, CP-nn named checkpoints with full-turn rewind, unified tool result envelope, context assembler with selection and plan state, and structured self-correction hints.",
            },
            {
              index: "R3",
              tag: "Implemented",
              title: "Parametric feature expansion",
              body: "Stable feature ids and names, wedge, chamfer, shell, pattern, mirror, sweep, sketch extrude/revolve, measurement/topology/section queries, 7 standard view presets, and project v3/v4/v5 migrations; every new feature has edit replay, recovery, and verification coverage.",
            },
            {
              index: "R4",
              tag: "Implemented",
              title: "Ecosystem and trust",
              body: "Sessions, messages, timelines, workspaces, CP-nn checkpoints, and archives persisted in a SQLite session database (sandbox/sessions/sessions.db) with automatic legacy JSON migration, schema v2 upgrades, relational checkpoint metadata index, FTS5 session search, and online VACUUM INTO backup to sandbox/exports with validated backup listing, pre-restore safety copies, restore with in-app state and viewport reload, and backup deletion; viewport.capture offscreen PNG with multimodal context injection, schema-driven plugin SDK (sandbox/plugins), external MCP stdio client (confirm approval and process cleanup), and a 97-scenario eval baseline with a structured drift report. Named parameter expressions, feature parameter bindings (scalar/vector/integer/axis/constraint dimensions), sketch constraint solving, and sketch extrude/revolve/loft/path_sweep with multi-wire holes and cut/common operations extend the same pipeline with project format v5.",
            },
          ],
        },
        {
          kind: "callout",
          tone: "accent",
          title: "Current status",
          text: "R1–R4, parameter expressions/bindings (scalar/vector/integer/axis/constraint dimensions), sketch constraint solving, and sketch extrude/revolve/loft/path_sweep with multi-wire holes and cut/common operations are complete: cargo check --workspace, the frontend build, and the desktop release build pass; harness-eval is 97/97 with baseline match and zero drift; 40 built-in tools are registered.",
        },
      ],
    },
    {
      id: "decisions",
      kicker: "08 / CONFIRMED DECISIONS",
      title: "Confirmed decisions",
      summary:
        "D1–D4 are confirmed as recommended and serve as the baseline for current work and later phases.",
      blocks: [
        {
          kind: "lead",
          text: "The options below are confirmed; point at any decision if you want to adjust it.",
        },
        {
          kind: "decisions",
          items: [
            {
              id: "D1",
              question: "Visual direction: which identity should we commit to?",
              recommendation:
                "Precision Blueprint: keep the existing theme system and strengthen CAD semantic colors and blueprint motifs instead of rebuilding the UI framework.",
              alternatives: "Minimal paper (light-first studio look) or industrial high-contrast dark.",
            },
            {
              id: "D2",
              question: "Priority: which track goes first?",
              recommendation:
                "R1 then R2 then R3 then R4: make the agent workbench clean, observable, and controllable before expanding feature depth.",
              alternatives: "Feature depth first (R3), or ecosystem and plugins first (R4).",
            },
            {
              id: "D3",
              question: "Work modes: add Ask / Plan / Build / Inspect?",
              recommendation:
                "Yes. Default to Build; Plan runs nothing until confirmed; Ask and Inspect are read-only.",
              alternatives: "Keep a single Build mode to minimize UI complexity.",
            },
            {
              id: "D4",
              question: "Help entry: move help into a titlebar ? icon that opens a help dialog on demand, with this design document as its Design blueprint item?",
              recommendation:
                "Yes. Help no longer occupies the dock or sidebar permanently; the titlebar icon opens the dialog and the design document stays as Help > Design blueprint, with room to move to a dedicated docs center later.",
              alternatives: "Permanent dock Help tab, full-screen docs page, or keep the design only in docs markdown files.",
            },
          ],
        },
        {
          kind: "callout",
          tone: "accent",
          title: "Implementation status",
          text: "R1–R4 corresponding to D1–D4 plus named parameter expressions, feature bindings (scalar/vector/integer/axis/constraint dimensions), sketch constraint solving, and sketch extrude/revolve/loft/path_sweep with multi-wire holes and cut/common operations are implemented and verified by the builds, the release build, and the 97-scenario eval baseline; future work preserves the verified collaboration protocol and verification gates.",
        },
      ],
    },
  ],
  figures: {
    hero: {
      prompt: "Prompt",
      plan: "Plan",
      act: "Tools",
      verify: "Verify",
      kernel: "dogs B-Rep",
      verified: "5/5 verified",
    },
    layout: {
      windowTitle: "3DExplorer / AI CAD Agent Harness",
      rail: "Navigation",
      agent: "Agent task stream",
      viewport: "Viewport",
      dock: "Right dock",
      tabs: ["Inspector", "Params", "Files", "Eval", "Runtime"],
    },
    loop: {
      center: "CAD Agent",
      centerSub: "iteration loop",
      nodes: ["Understand", "Plan", "Act", "Verify", "Reflect", "Report"],
      contextTitle: "Context every iteration",
      contextItems: [
        "Workspace state snapshot",
        "Feature history and indices",
        "Viewport mode and selection",
        "Sandbox files",
        "Optional viewport capture",
      ],
      gatesTitle: "Gates and guarantees",
      gates: ["Five-gate verification", "Human approval for risky IO", "Atomic rollback on failure"],
    },
    turn: {
      userPrompt: "Add a through hole to the mounting plate, then fillet the outer edges.",
      planTitle: "Plan / 4 steps",
      stepStateDone: "done",
      stepStateRunning: "running",
      stepStateQueued: "queued",
      steps: [
        "Build base plate with hole",
        "Cut through hole at the boss",
        "Fillet outer edges r 0.4",
        "Verify and summarize changes",
      ],
      checkpoint: "Checkpoint C1 / turn start",
      thought: "Reasoning collapsed / 142 tokens",
      toolName: "geometry.boolean",
      toolArgs: '{"operation":"cut","tool":"cylinder","radius":0.6}',
      metrics: ["Volume 24.000", "BBox 4 x 3 x 2", "Topology solid / 7 faces"],
      verification: "Verified 5 / 5",
      reply:
        "The through hole is cut and verified. Volume is 24.000; outer edges are ready for a fillet.",
      chips: ["Fillet outer edges", "Export STEP", "Measure wall thickness"],
      callouts: [
        "Plan rail: visible, checkable steps before any geometry changes.",
        "One action, one card: arguments, metrics, and errors stay attached to the call.",
        "Verification seal: five gates summarized before a change is accepted.",
        "Checkpoint marker: rewind the whole turn or undo a single feature.",
        "Collapsed reasoning: available on demand, never crowding the result.",
      ],
    },
    capability: {
      phases: ["BASE", "FEATURES", "QUERY", "ECOSYSTEM"],
      stages: [
        {
          title: "Foundation",
          caption: "Box, cylinder, sphere, cone, torus, plate with hole, boolean, transform, fillet, STEP/BREP IO.",
        },
        {
          title: "Feature modeling",
          caption: "Chamfer, shell and thick solid, wedge, linear and circular patterns, mirror, named features.",
        },
        {
          title: "Query and inspect",
          caption: "Measure distance, angle, radius; query faces, edges, vertices; sections, standard views, selection sync.",
        },
        {
          title: "Intent and ecosystem",
          caption: "Parameter expressions and feature bindings (scalar/vector/integer/axis/constraint dimensions), sketch constraint solving, sketch-driven extrude/revolve/loft/path sweep, tool and plugin SDK, external MCP stdio bridge; next horizon: direct 3D edit handles, arc/circle constraints, and NURBS surfaces.",
        },
      ],
    },
    architecture: {
      layers: [
        "WebView2 workbench / React + TypeScript",
        "Tauri v2 desktop host / Rust",
        "Harness crates / pure Rust",
        "Kernels, renderer, model endpoint",
      ],
      current: "Shipped",
      planned: "Shipped (R2–R4)",
    },
    trust: {
      stages: ["Intent", "Tool call", "Policy & approval", "dogs kernel", "Verify 5 checks", "Commit & present"],
      failureTitle: "Atomic rollback",
      failureText: "State unchanged; error names the feature and a hint",
      feedback: "Reflect and retry",
      evalTitle: "Offline evaluation harness",
      evalSteps: ["Deterministic scenarios", "Baseline JSON", "Drift report"],
    },
    roadmap: {
      phases: [
        { code: "R1", title: "Identity & Workbench", tag: "UX foundation" },
        { code: "R2", title: "Agent Copilot 2.0", tag: "Loop & control" },
        { code: "R3", title: "Feature Depth", tag: "CAD kernels" },
        { code: "R4", title: "Ecosystem & Trust", tag: "Extensibility" },
      ],
      axisStart: "Completed",
      axisEnd: "Future horizon",
    },
  },
};

export default content;
