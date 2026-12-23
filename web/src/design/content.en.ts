import type { DesignDocumentContent } from "./types";

const content: DesignDocumentContent = {
  badge: "DESIGN BLUEPRINT / v3.0",
  title: "OpusCAD · Trustworthy CAD Agent Workbench",
  subtitle:
    "A viewport-first professional workbench: the model proposes intent, the B-Rep kernel and evidence gates verify it, and every change is traceable through revisions, checkpoints, and audit records.",
  meta: [
    { label: "Positioning", value: "Agent CAD workbench for CAD engineers and operators" },
    { label: "Status", value: "Requirements/design/architecture v3.0; M1-M5 implementation" },
    { label: "Read time", value: "About 6 minutes" },
    { label: "Scope", value: "Contracts / Workbench / Transactions / CAD / Security / Evaluation" },
  ],
  tocLabel: "Contents",
  figureLabel: "Figure",
  tableLabel: "Table",
  recommendationLabel: "Recommended",
  alternativesLabel: "Alternatives",
  footerTitle: "Product v1 boundary",
  footerText:
    "v3.0 focuses on a trustworthy single-body parametric CAD loop: explicit revisions and transactions, persistent sessions/checkpoints/evidence, mm/inch unit contracts, import isolation and cancellation, face-level select-to-act, OS credential storage and egress governance, prompt-injection boundaries, separated evaluation gates, and a viewport-first workbench. Assemblies/Mates/BOM, full GD&T/PMI, NURBS, edge/vertex select-to-act with 3D handles, and non-Windows native viewports are outside product v1; see docs/implementation-plan.md and release gate records for implementation status.",
  topLabel: "Back to top",
  sections: [
    {
      id: "positioning",
      kicker: "01 / POSITIONING",
      title: "Viewport first, evidence first, human control",
      summary:
        "v3.0 does not add more tools; it turns existing capabilities into a consistent, controllable, provable, and recoverable workbench.",
      blocks: [
        {
          kind: "callout",
          tone: "accent",
          title: "v3.0 vocabulary",
          text: "Planning version v3.0, product v1, project format v6, and session schema v4 (audit events use schema v5) are distinct dimensions. Historical R1-R4/A1-A28 records remain archived evidence under docs/archive/ and are not current capability claims.",
        },
        {
          kind: "pillars",
          items: [
            {
              glyph: "01",
              tag: "VIEWPORT FIRST",
              title: "CAD is spatial work",
              body: "The center column keeps a large native 3D viewport. The Agent lives in the right-hand context dock by default, sharing it with Inspector/Parameters, Verify/Measure, and Files. The left rail holds documents, the feature tree, and checkpoints; narrow windows and high zoom enable compact mode.",
            },
            {
              glyph: "02",
              tag: "EVIDENCE FIRST",
              title: "Geometry validity and intent conformance report separately",
              body: "Five geometry checks prove B-Rep validity, volume/topology regression, and mesh coverage; intent assertions compare target dimensions, hole positions, volume, or selection goals against measurements. Five passing geometry checks do not prove hole positions, tolerances, or design intent.",
            },
            {
              glyph: "03",
              tag: "CONSISTENT & RECOVERABLE",
              title: "Every change has revisions and terminal states",
              body: "Documents, viewport, undo stack, workspace, and sessions stay consistent through revisions and the MutationCoordinator. Checkpoints are fail-closed; cancellation tokens span model, approval, tools, viewport ACK, and workers; failures roll back atomically and release locks.",
            },
            {
              glyph: "04",
              tag: "VISIBLE DATA BOUNDARIES",
              title: "Units, credentials, egress, and permissions are product features",
              body: "Document units are explicit mm/inch; API keys live in the OS credential vault; egress categories and path/email redaction are configurable; plugins and MCP default to minimal capabilities; tool output and external descriptions are wrapped as untrusted content, and high-risk actions require secondary confirmation.",
            },
          ],
        },
        {
          kind: "cards",
          columns: 2,
          items: [
            {
              tag: "TRUST MODEL",
              tone: "accent",
              title: "Hybrid dial",
              body: "Build is the default: the agent acts optimistically with checkpoints, undo/redo, stale-revision detection, and atomic rollback as safety nets. Plan shows the full tools, parameters, and targets before any write and waits for confirmation. Ask and Inspect are hard read-only: write tools are rejected before dispatch.",
            },
            {
              tag: "LOCAL AUTHORITY",
              tone: "muted",
              title: "GUI vs Agent paths",
              body: "The approval inbox and Plan gate constrain the agent tool path only. Direct GUI feature edits, Preview/Apply, undo, and file actions are local user authority and skip agent approval, while still protected by revisions, evidence, and destructive confirmation.",
            },
          ],
        },
        {
          kind: "callout",
          tone: "accent",
          title: "Thesis",
          text: "A CAD agent earns engineering trust when every action is observable, every geometric claim has evidence, every change can be undone and recovered, and every data boundary is visible.",
        },
      ],
    },
    {
      id: "workbench",
      kicker: "02 / WORKBENCH",
      title: "Three-column viewport-first workbench",
      summary:
        "Task, agent state, and model shape are legible in one second; advanced tools are disclosed progressively.",
      blocks: [
        {
          kind: "figure",
          figure: "layout",
          caption:
            "Viewport-first workbench: a dominant center viewport, left documents/features/checkpoints, and a right context dock defaulting to Agent, with advanced evaluation and runtime behind the advanced toggle.",
          legend: [
            "Left rail: document tabs, feature tree, and checkpoint entries, with Model provider and Settings at the bottom.",
            "Center viewport: document tabs, standard views/display modes/section/undo-redo toolbar, native viewport, and task status bar.",
            "Right context: Agent (default), Inspector/Parameters, Verify/Measure, and Files as operator tabs; Evaluation/Runtime sit under Advanced.",
            "Titlebar and status bar: the help icon opens the Help dialog; the status bar shows document, revision, unit, selection, verification, and save state.",
          ],
        },
        {
          kind: "cards",
          columns: 2,
          items: [
            {
              tag: "PRIMARY PATH",
              title: "Agent and context collaboration",
              body: "The Agent header shows session, mode, and run state; the timeline flatly renders plans, collapsed reasoning, tool rows, verification seals, and checkpoints. The approval bar and selection chip stay visible above the composer, with stop while running.",
            },
            {
              tag: "FEATURE NAVIGATION",
              title: "First-class feature tree",
              body: "The feature tree lives in the left rail and Inspector dock, never hidden at the bottom; locate features by index, FeatureId, or name. Editing uses explicit Preview/Apply, and replacing existing geometry or feature history asks for local confirmation.",
            },
            {
              tag: "PROGRESSIVE DISCLOSURE",
              title: "Advanced menu and compact mode",
              body: "Evaluation, runtime, plugins, and raw JSON are collapsed or hidden behind the advanced toggle. Narrow windows and high zoom tighten the three columns and padding; dialogs trap and restore focus, close with Esc, and show errors in place.",
            },
            {
              tag: "ACCESSIBILITY",
              title: "Keyboard and announcements",
              body: "Native buttons and forms support Tab navigation; App-root polite/assertive live regions announce notices, import stages, and run state; all three themes keep contrast sufficient, with prefers-reduced-motion support.",
            },
          ],
        },
        {
          kind: "bullets",
          items: [
            "At 1440x880 and 1080x680 the viewport stays visible and the Agent never occupies the center.",
            "The Help dialog hosts Quick start, Tool reference, and the v3.0 design blueprint without consuming dock or viewport space.",
            "Chinese and English message keys stay in parity; new UI copy updates en and zh-CN together.",
          ],
        },
      ],
    },
    {
      id: "transactions",
      kicker: "03 / AGENT & TRANSACTIONS",
      title: "Consistent revisions, lock windows, and recoverable terminal states",
      summary:
        "Model waits hold no document lock; each commit guards concurrent overwrites with expected_revision.",
      blocks: [
        {
          kind: "table",
          headers: ["Mode", "Behavior", "Write boundary"],
          caption: "Four work modes",
          rows: [
            ["Ask", "Read-only questions and explanations; write intent requires an explicit mode switch", "Write tools rejected before dispatch"],
            ["Inspect", "Read-only measurement, topology, sectioning, and view control", "Write tools rejected before dispatch"],
            ["Plan", "Read-only investigation produces a full tool/parameter/target plan; confirmation executes only the approved plan", "No writes before confirmation"],
            ["Build", "Default optimistic execution backed by checkpoints, undo, revision checks, and atomic rollback", "High-risk tools still require two-step approval"],
          ],
        },
        {
          kind: "steps",
          items: [
            {
              index: "01",
              tag: "PREPARE",
              title: "Acquire the operation lock inside the mutation window",
              body: "Model requests, approval waits, and read-only polling hold no operation lock. Write tools acquire it only for prepare through commit and carry expected_revision.",
            },
            {
              index: "02",
              tag: "VERIFY",
              title: "Kernel build and two-layer verification",
              body: "Replay features on a candidate document and compute geometry reports plus intent assertions, producing an EvidenceBundle bound to document, revision, and unit. Failures never touch the live document.",
            },
            {
              index: "03",
              tag: "PRESENT",
              title: "Viewport ACK and revision check",
              body: "Publish SetCadBuild(revision_id) to the render thread and await ACK without holding the document inner lock. ACK failure or staleness compensates and republishes the old revision.",
            },
            {
              index: "04",
              tag: "COMMIT",
              title: "Commit and persist",
              body: "Atomically commit document, undo stack, workspace, evidence, and audit events, then publish UI events. Any failure or cancellation rolls back to the old revision and releases locks before returning.",
            },
          ],
        },
        {
          kind: "bullets",
          items: [
            "Concurrent writes: if a GUI edit advances the revision, the next agent write returns a structured stale_revision recovery action instead of silently overwriting user edits.",
            "Cancellation and budgets: cancellation tokens span model streams, approval waits, tool calls, viewport ACK, and kernel workers; after cancel no further tools run, locks release immediately, and a closing summary is emitted.",
            "Checkpoints: saved fail-closed with tab/document/revision scope; restores validate scope and replace atomically. Startup clears dangling running/approval/plan state.",
            "Imports and long tasks: queued/importing/meshing/ready/failed/cancelled state machines with progress, cancellation, timeouts, and resource budgets; startup reconciliation forbids permanent running states.",
            "Kernel isolation: import, meshing, and replay run in a Kernel Worker process; the host can terminate and recover an unresponsive worker.",
          ],
        },
      ],
    },
    {
      id: "cad",
      kicker: "04 / CAD & VERIFICATION",
      title: "Parametric feature truth and face-level selection",
      summary:
        "Geometry, units, evidence, and feature programs bind to the same document revision.",
      blocks: [
        {
          kind: "table",
          headers: ["Domain", "Implemented scope", "Verification focus"],
          caption: "CAD kernel capabilities",
          rows: [
            [
              "Feature modeling",
              "Primitives, plate with holes, booleans, transforms, fillet, chamfer, shell, wedge, linear/circular pattern, mirror, sweep, extrude/revolve/loft/path sweep",
              "Parameter validation, atomic replay, state preservation on failure",
            ],
            [
              "Sketch & datum",
              "Datum and offset planes, local coordinate frames, polyline/arc/circle/spline sketches, constraint solving, inner holes, and combined booleans",
              "Modeling off origin planes, deterministic constraints, replay, project roundtrip",
            ],
            [
              "Parameters & bindings",
              "Named expressions (dependency graph with cycle detection); scalar/vector component/integer/axis/constraint-dimension bindings",
              "Invalid-value rollback, frozen unbinding, replay consistency",
            ],
            [
              "Query & selection",
              "Volume/area/centroid/bounding box, topology face/edge indices, axis-aligned sectioning, 7 standard views, face-level SelectionTarget face_id",
              "Document/revision binding; fail-closed on missing or stale selection",
            ],
            [
              "Units & persistence",
              "Explicit mm/inch with 1 inch = 25.4 mm tolerance conversion; project v6 (unit/revision_id/import cache); loads v1-v5 with default mm",
              "Unit roundtrip, STEP conversion, invalid unit rejection",
            ],
            [
              "File exchange",
              "STEP/BREP import and STEP/STL/OBJ/BREP export; import preview, target document, unit, overwrite confirmation, progress/cancel/timeout",
              "LFS precondition matrix, full mesh coverage, import cache SHA-256 downgrade",
            ],
          ],
        },
        {
          kind: "callout",
          tone: "amber",
          title: "A verification seal is not proof of intent",
          text: "Geometry checks cover shape validity, volume/topology regression, and mesh integrity; intent assertions verify target dimensions, positions, volume, or selection goals through measurements. The UI separates geometry validity from intent conformance, each passing/failing/unconfigured independently; evidence bundles persist to the session store bound to document revision and unit.",
        },
        {
          kind: "bullets",
          items: [
            "Preview and commit are separate: Preview replays on a cloned document and returns verification with volume/area without acquiring the commit transaction or touching undo; Apply commits and advances the revision.",
            "Replacement protection: replacing active document geometry or feature history requires local confirmation; failure, cancellation, or invalid parameters keep document and viewport unchanged.",
            "Parameter bindings replay with stable FeatureIds; deleting a bound feature follows an explicit unbind or reject policy with no dangling bindings.",
            "Exports show current document verification state, confirm overwrites, and write atomically so failures leave no partial files.",
          ],
        },
      ],
    },
    {
      id: "security",
      kicker: "05 / SECURITY & DATA GOVERNANCE",
      title: "Credentials, egress, paths, plugins, and audit boundaries",
      summary: "Data boundaries are product features, not an appendix.",
      blocks: [
        {
          kind: "cards",
          columns: 2,
          items: [
            {
              tag: "CREDENTIALS",
              title: "OS credential store",
              body: "API keys are stored in the OS credential store (currently a Windows DPAPI-protected credential blob); provider.json keeps only an api_key_ref reference and public settings, migrates legacy plaintext on startup, and clears it. The UI shows only a hint suffix, and plaintext credentials never enter logs, audit, or egress messages.",
            },
            {
              tag: "EGRESS",
              title: "Egress governance",
              body: "Before sending to an online model, an allowlist includes optional categories (document summary, feature list, parameters, selection, file list, screenshots) and automatically redacts passwords/keys/tokens, paths, and emails while preserving untrusted_tool_output boundary tags.",
            },
            {
              tag: "SANDBOX",
              title: "Path and import isolation",
              body: "A unified path_policy canonicalizes imports/projects/exports/captures under the sandbox root and rejects traversal, out-of-root absolute paths, symlink/junction escapes, and Windows device names. The import matrix fails closed on LFS pointers.",
            },
            {
              tag: "PLUGINS",
              title: "Minimal capability allowlist",
              body: "Plugins and external MCP must declare executable/args/env/cwd plus file/network/process/environment capabilities; undeclared capabilities are denied by default, and the host cleans up processes on exit or timeout.",
            },
            {
              tag: "INJECTION",
              title: "Prompt-injection boundaries",
              body: "Tool output is wrapped in untrusted boundaries with inner closing tags and control characters neutralized; plugin descriptions and external metadata carry untrusted prefixes; detected injection patterns are audited; high-risk export/import/project save/load enforce two-step confirmation.",
            },
            {
              tag: "AUDIT",
              title: "Reproducible audit",
              body: "SQLite schema v5 audit_events records session/turn/tool/mutation/revision correlation IDs, approvals, and operator actions with redacted credentials; JSON/Markdown audit reports can be exported for reproduction and gate verification.",
            },
          ],
        },
        {
          kind: "bullets",
          items: [
            "The egress manifest and redaction results are inspectable in provider settings, defaulting to minimal fields.",
            "All path access is bounded by the canonical sandbox root rather than string prefix checks.",
            "The security suite covers path/capability allowlists, injection boundaries and turn policy, high-risk secondary confirmation, and reproducible audit.",
          ],
        },
      ],
    },
    {
      id: "evaluation",
      kicker: "06 / EVALUATION & DELIVERY",
      title: "Separated baselines, real/simulated labels, and release gates",
      summary:
        "Different evidence answers different questions; one 100/100 suite cannot replace all quality judgments.",
      blocks: [
        {
          kind: "table",
          headers: ["Evaluation", "Question answered", "Baseline policy"],
          caption: "Evaluation system",
          rows: [
            [
              "100-scenario tool regression",
              "Does deterministic tool-chain and recovery behavior drift?",
              "benchmarks/baseline.json stays 100/100 with match and zero drift",
            ],
            [
              "scripted-e2e",
              "Can the north-star multi-step task complete with evidence offline?",
              "Independent benchmarks/e2e-baseline.json; mandatory in CI",
            ],
            [
              "live-llm-e2e",
              "How does a real model perform at the reported version and repeats?",
              "Separate report with version/repeats/variance and failure classes; skipped without a key without blocking",
            ],
            [
              "Intent & fault injection",
              "Do intent counterexamples fail and do checkpoint/viewport/cancel/import faults converge and recover?",
              "Separate report pinning stale/missing and lock-release semantics",
            ],
            [
              "Selection & sketch entities",
              "Are face-level select-to-act and datum-plane arc/circle/spline modeling closed loops?",
              "Selection 4/4 and sketch-entities 5/5 independent suites",
            ],
            [
              "Visual & security",
              "Are visual artifacts real renders or explicitly labeled simulated; do security boundaries deny overreach?",
              "Visual reports label real/simulated; security 5/5",
            ],
          ],
        },
        {
          kind: "steps",
          items: [
            {
              index: "M1",
              tag: "FOUNDATION",
              title: "Modes, transactions, checkpoints, evidence, and security base",
              body: "Hard read-only Ask/Inspect, revisions and MutationCoordinator, narrower lock window, cancellation and budgets, scoped checkpoints, persistent evidence, units and project v6, credentials and egress, render queue/terminal states/structured logs.",
            },
            {
              index: "M2",
              tag: "IMPORT & LAYOUT",
              title: "Import loop, worker isolation, and viewport-first skeleton",
              body: "Import matrix and LFS gate, Kernel Worker spike and process isolation, import state machine/cancel/timeout, unified file entry, import cache, and viewport-first three-column skeleton.",
            },
            {
              index: "M3",
              tag: "TASKS & EVAL",
              title: "North-star task, intent verification, dual E2E, and fault injection",
              body: "Intent assertions and counterexamples, scripted E2E, layout and authenticity labels, face-selection groundwork, error convergence, and real/simulated visual evaluation.",
            },
            {
              index: "M4",
              tag: "SELECTION",
              title: "Face-level select-to-act loop",
              body: "Ray to triangle index to CadPartRange to face_id; selection enters agent context and composer chip; face tools fail closed with before/after evidence measurements; selection E2E 4/4.",
            },
            {
              index: "M5",
              tag: "HARDENING",
              title: "Workbench, editor, security, sketch, and release gates",
              body: "Viewport-first layout and accessibility/i18n, complete feature editor with preview/destructive confirmation, security and audit hardening, docs/help/blueprint sync, datum-plane arc/circle/spline sketches, prompt-injection defense and secondary confirmation, and the G5 release candidate gate.",
            },
          ],
        },
        {
          kind: "callout",
          tone: "green",
          title: "Release gates",
          text: "cargo check --workspace --all-targets, npm --prefix web run build, cargo build --release -p desktop, and the 100-scenario baseline match with zero drift, together with scripted E2E, fault injection, selection, security, sketch entities, import matrix, and documentation consistency checks, form G5. Release reports record versions, sample hashes, and known limitations.",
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
      verified: "Geometry + intent evidence",
    },
    layout: {
      windowTitle: "OpusCAD",
      rail: "Documents / Features / Checkpoints",
      agent: "Agent task stream",
      viewport: "Large 3D viewport",
      dock: "Context dock",
      tabs: ["Agent", "Inspector", "Verify", "Files", "Advanced"],
    },
    loop: {
      center: "CAD Agent",
      centerSub: "Bounded tool loop",
      nodes: ["Understand", "Plan", "Act", "Verify", "Audit", "Report"],
      contextTitle: "Versioned context per iteration",
      contextItems: [
        "Document, revision, mode, and checkpoint",
        "Feature tree, parameters, and bindings",
        "Selection target and current measurements",
        "Recent evidence bundles and audit summary",
        "Sandbox files and optional captures",
      ],
      gatesTitle: "Hard boundaries and guarantees",
      gates: [
        "Geometry + intent verification",
        "Two-step high-risk approval",
        "Revision concurrency guard",
        "Atomic rollback on failure/cancel",
      ],
    },
    turn: {
      userPrompt: "Add four diameter-8 through holes and R3 fillets to a 120x80x10 mounting plate.",
      planTitle: "Plan / 4 steps",
      stepStateDone: "done",
      stepStateRunning: "running",
      stepStateQueued: "queued",
      steps: [
        "Create base plate",
        "Cut four through holes at target positions",
        "Fillet outer edges R3",
        "Verify geometry and intent and summarize",
      ],
      checkpoint: "Checkpoint CP-01 / turn start",
      thought: "Reasoning collapsed / expandable",
      toolName: "geometry.boolean",
      toolArgs: '{"operation":"cut","tool":"cylinder","radius":4}',
      metrics: ["Volume from evidence", "BBox 120 x 80 x 10", "Unit mm"],
      verification: "Geometry 5 / 5 + intent assertions",
      reply:
        "Through holes and fillets completed and passed geometry and intent verification; evidence is bound to the revision and unit.",
      chips: ["Measure wall thickness", "Export STEP", "Verify intent"],
      callouts: [
        "Plan rail: tools, parameters, and targets appear before writes; Plan executes only after confirmation.",
        "One action, one card: arguments, measurements, evidence, and errors stay attached to the call.",
        "Two-layer seal: geometry validity and intent conformance report separately.",
        "Checkpoints: saved with label, document, and revision scope and restored atomically.",
        "Cancel and budgets: stopping releases locks immediately and emits a closing summary.",
      ],
    },
    capability: {
      phases: ["MODEL", "SKETCH", "EVIDENCE", "SECURITY"],
      stages: [
        {
          title: "Parametric features",
          caption:
            "Primitives, plate with holes, booleans, transforms, fillet, chamfer, shell, wedge, pattern, mirror, sweep, and sketch-driven features.",
        },
        {
          title: "Datum planes and sketches",
          caption:
            "Datum/offset planes, local coordinate frames, polyline/arc/circle/spline sketches, constraint solving, inner holes, and combined booleans.",
        },
        {
          title: "Query and selection",
          caption:
            "Measurement, topology, sectioning, standard views, face-level face_id selection with composer chips, and before/after evidence measurements.",
        },
        {
          title: "Data and boundaries",
          caption:
            "Explicit mm/inch and project v6, import cache and Kernel Worker, OS credential vault, egress governance, minimal plugin capabilities, untrusted boundaries, and audit.",
        },
      ],
    },
    architecture: {
      layers: [
        "WebView2 / React viewport-first workbench",
        "Tauri desktop host / command boundary / MutationCoordinator",
        "harness-agent / harness-ai / harness-cad / harness-viz / harness-plugin / harness-eval",
        "Kernel Worker / dogs B-Rep / rustcoin3d wgpu / SQLite / online LLM",
      ],
      current: "v3.0 target architecture",
      planned: "Aligned with M1-M5 implementation",
    },
    trust: {
      stages: [
        "Intent",
        "Mode & approval",
        "expected_revision",
        "dogs kernel",
        "Geometry + intent evidence",
        "Viewport ACK",
        "Commit & audit",
      ],
      failureTitle: "Atomic rollback",
      failureText:
        "Failure or cancellation restores the old revision, releases the operation lock, and returns an actionable error",
      feedback: "Structured recovery action and retry",
      evalTitle: "Separated evaluation gates",
      evalSteps: [
        "100 tool regression",
        "Scripted/live E2E",
        "Selection/sketch/fault/security/visual suites",
      ],
    },
    roadmap: {
      phases: [
        { code: "M1", title: "Contracts, transactions, security base", tag: "Foundation" },
        { code: "M2", title: "Import isolation and workbench skeleton", tag: "IO/UI" },
        { code: "M3", title: "North-star task and evaluation gates", tag: "Eval" },
        { code: "M4", title: "Face-level select-to-act", tag: "Interaction" },
        { code: "M5", title: "Editor, accessibility, release hardening", tag: "Delivery" },
      ],
      axisStart: "Implemented",
      axisEnd: "Post-v1 expansion",
    },
  },
};

export default content;
