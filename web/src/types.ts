export type CadStatus = {
  active: boolean;
  kind: string;
  title: string;
  source: string;
  shape: string;
  volume: number;
  surface_area: number;
  bbox: string;
  topology: string;
  mesh: string;
  deflection: number;
  width: number;
  depth: number;
  height: number;
  radius: number;
  top_radius: number;
  major_radius: number;
  minor_radius: number;
  hole_radius: number;
  error: string | null;
};

export type CadSpecDetail = {
  kind: string;
  width: number;
  depth: number;
  height: number;
  radius: number;
  top_radius: number;
  major_radius: number;
  minor_radius: number;
  hole_radius: number;
  deflection: number;
};

export type BooleanOperandDetail = {
  spec: CadSpecDetail;
  translate: [number, number, number];
  rotate_deg: [number, number, number];
};

export type MirrorPlaneName = "xy" | "yz" | "zx";

export type RevolveAxisName = "x" | "y" | "z";

export type SketchConstraint =
  | {
      kind: "parallel" | "perpendicular" | "tangent";
      edge_a: number;
      edge_b: number;
    }
  | { kind: "length"; edge: number; value: number }
  | {
      kind: "distance";
      vertex_a: number;
      vertex_b: number;
      value: number;
    }
  | { kind: "angle"; edge_a: number; edge_b: number; angle_deg: number };

export type LoftSection = {
  offset: number;
  profile: number[][];
  holes?: number[][][];
};

export type LocalFrame = {
  origin: [number, number, number];
  u_axis: [number, number, number];
  v_axis: [number, number, number];
};

export type SketchEntity =
  | { kind: "line"; start: [number, number]; end: [number, number] }
  | {
      kind: "arc";
      center: [number, number];
      radius: number;
      start_deg: number;
      end_deg: number;
      segments?: number;
    }
  | { kind: "circle"; center: [number, number]; radius: number; segments?: number }
  | {
      kind: "spline";
      points: [number, number][];
      segments?: number;
      closed?: boolean;
    };

export type FeatureDetail =
  | { op: "primitive"; spec: CadSpecDetail }
  | { op: "boolean"; operation: string; operand: BooleanOperandDetail }
  | {
      op: "transform";
      translate: [number, number, number];
      rotate_deg: [number, number, number];
    }
  | { op: "fillet"; radius: number; edges: number[] }
  | { op: "chamfer"; distance: number; edges: number[] }
  | { op: "shell"; thickness: number; opening_faces: number[] }
  | { op: "wedge"; dx: number; dy: number; dz: number; ltx: number }
  | {
      op: "extrude";
      plane: MirrorPlaneName;
      profile: number[][];
      holes?: number[][][];
      constraints?: SketchConstraint[];
      entities?: SketchEntity[];
      hole_entities?: SketchEntity[][];
      frame?: LocalFrame | null;
      operation?: string;
      height: number;
    }
  | {
      op: "revolve";
      plane: MirrorPlaneName;
      profile: number[][];
      holes?: number[][][];
      constraints?: SketchConstraint[];
      entities?: SketchEntity[];
      hole_entities?: SketchEntity[][];
      frame?: LocalFrame | null;
      operation?: string;
      axis: RevolveAxisName;
      angle_deg: number;
    }
  | {
      op: "loft";
      plane: MirrorPlaneName;
      sections: LoftSection[];
      frame?: LocalFrame | null;
      operation?: string;
      ruled?: boolean;
    }
  | {
      op: "path_sweep";
      plane: MirrorPlaneName;
      profile: number[][];
      holes?: number[][][];
      constraints?: SketchConstraint[];
      entities?: SketchEntity[];
      hole_entities?: SketchEntity[][];
      path_entities?: SketchEntity[];
      frame?: LocalFrame | null;
      path: number[][];
      operation?: string;
      ruled?: boolean;
    }
  | {
      op: "pattern";
      count: number;
      translate: [number, number, number];
      rotate_deg: [number, number, number];
    }
  | { op: "mirror"; plane: MirrorPlaneName; keep_original: boolean }
  | {
      op: "sweep";
      steps: number;
      translate: [number, number, number];
      rotate_deg: [number, number, number];
    }
  | {
      op: "import";
      label: string;
      source: string;
      kind: string;
      title: string;
      path?: string | null;
      format?: string | null;
    };

export type HistoryFeature = {
  index: number;
  id: string;
  name?: string | null;
  kind: string;
  label: string;
  editable: boolean;
  detail?: FeatureDetail | null;
};

export type ParameterInfo = {
  name: string;
  expression: string;
  value: number;
};

export type ParameterBinding = {
  feature: string;
  parameter: string;
  expression: string;
};

export type DocumentHistory = {
  can_undo: boolean;
  can_redo: boolean;
  features: HistoryFeature[];
  parameters?: ParameterInfo[];
  bindings?: ParameterBinding[];
};

export type ParameterUpdateResponse = {
  shape: string;
  volume: number;
  surface_area: number;
  verification: VerificationReport;
  history: DocumentHistory;
  workspace: DocumentWorkspace;
};

export type FeatureCheck = {
  name: string;
  passed: boolean;
  detail: string;
};

export type VerificationReport = {
  passed: boolean;
  checks: FeatureCheck[];
};

export type AssertionResult = {
  kind: string;
  name?: string | null;
  expected: string;
  actual: string;
  passed: boolean;
  detail: string;
  expected_value?: number | null;
  actual_value?: number | null;
  unit?: string;
  tolerance?: number | null;
};

export type IntentReport = {
  configured: boolean;
  passed: boolean;
  task?: string | null;
  assertions: AssertionResult[];
};

export type EvidenceMeasurement = {
  name: string;
  value: number;
  unit: string;
  expected?: number | null;
  tolerance?: number | null;
  method: string;
};

export type EvidenceTarget = {
  kind: string;
  selection_id?: string;
  node_id?: string;
  face_id: number;
  feature_id?: string;
  point?: [number, number, number] | null;
  normal?: [number, number, number] | null;
  document_id?: string;
  revision_id: number;
};

export type EvidenceBundle = {
  format_version: number;
  id: string;
  session_id: string;
  tab_id: string;
  document_id: string;
  revision_id: number;
  unit: string;
  source: "stored" | "recomputed" | string;
  geometry: VerificationReport;
  intent?: IntentReport | null;
  measurements: EvidenceMeasurement[];
  target?: EvidenceTarget | null;
  model_version: string;
  tool_versions: string[];
  kernel_version: string;
  created_at: number;
};

export type FeatureEditInput = {
  name?: string;
  operation?: string;
  operand_kind?: string;
  width?: number;
  depth?: number;
  height?: number;
  radius?: number;
  top_radius?: number;
  major_radius?: number;
  minor_radius?: number;
  hole_radius?: number;
  translate?: [number, number, number];
  rotate_deg?: [number, number, number];
  edges?: number[];
  distance?: number;
  thickness?: number;
  opening_faces?: number[];
  count?: number;
  steps?: number;
  ltx?: number;
  keep_original?: boolean;
  plane?: MirrorPlaneName;
  profile?: [number, number][];
  holes?: [number, number][][];
  axis?: RevolveAxisName;
  angle_deg?: number;
  constraints?: SketchConstraint[];
  sections?: LoftSection[];
  path?: [number, number][];
  ruled?: boolean;
  entities?: SketchEntity[];
  hole_entities?: SketchEntity[][];
  path_entities?: SketchEntity[];
  frame?: LocalFrame;
};

export type FeatureEditResponse = {
  edited_feature: number;
  shape: string;
  volume: number;
  surface_area: number;
  verification: VerificationReport;
  history: DocumentHistory;
  workspace: DocumentWorkspace;
};

export type DocumentTabInfo = {
  id: number;
  title: string;
  active: boolean;
  has_document: boolean;
  feature_count: number;
  can_undo: boolean;
  can_redo: boolean;
  dirty: boolean;
};

export type DocumentWorkspace = {
  active_id: number;
  tabs: DocumentTabInfo[];
};

export type ImportModelResponse = {
  workspace: DocumentWorkspace;
  history: DocumentHistory;
  import: ImportTaskState;
};

export type ExportFileResult = {
  format: string;
  file: string;
  relative_path: string;
  bytes: number;
};

export type ImportTaskState = {
  active: boolean;
  state: string;
  stage: string;
  progress: number;
  message: string;
  source: string;
  started_at_ms: number;
  updated_at_ms: number;
  deadline_ms: number;
  error?: string | null;
};

export type SelectionTarget = {
  kind: string;
  selection_id: string;
  node_id: string;
  face_id: number;
  point: [number, number, number];
  normal: [number, number, number];
  feature_id?: string | null;
  document_id: string;
  revision_id: number;
};

export type ViewportStatus = {
  running: boolean;
  frame_count: number;
  width: number;
  height: number;
  triangles: number;
  adapter: string;
  renderer: string;
  scene: string;
  scene_title: string;
  scene_source: string;
  display_mode: string;
  selection: string;
  selection_target?: SelectionTarget | null;
  cad: CadStatus;
  history: DocumentHistory;
  workspace: DocumentWorkspace;
  evidence?: EvidenceBundle | null;
  import?: ImportTaskState;
  error: string | null;
};

export type RectInput = {
  x: number;
  y: number;
  width: number;
  height: number;
  visible: boolean;
  scale: number;
};

export type PlanStep = {
  id: number;
  label: string;
  status: string;
  tool?: string;
  args?: string;
  target?: string;
  impact?: string;
  risk?: string;
};

export type TimelineEntry = {
  id: number;
  kind: string;
  title: string;
  body: string;
  status: string;
  meta: string;
  tool: string;
  args: string;
  output: string;
  duration_ms: number;
  approval_id: number;
  risk: string;
  steps: PlanStep[];
  checkpoint: string;
  document_id?: string;
  revision_id?: number;
  evidence?: EvidenceBundle | null;
};

export type SandboxFile = {
  name: string;
  relative_path: string;
  size: number;
  modified_ms: number;
};

export type SandboxListing = {
  root: string;
  exports: SandboxFile[];
  imports: SandboxFile[];
  projects: SandboxFile[];
};

export type ToolDescriptor = {
  name: string;
  namespace: string;
  description: string;
  approval: string;
};

export type RuntimeInfo = {
  agent: string;
  planner: string;
  kernel: string;
  renderer: string;
  sandbox: string;
  sessions: string;
};

export type AgentMode = "ask" | "plan" | "build" | "inspect";

export type PendingPlan = {
  checkpoint: string;
  plan_id: number;
  content: string;
  reasoning: string;
  calls: { id: string; name: string; arguments: string; index: number }[];
  tab_id?: string;
  document_id?: string;
  expected_revision?: number;
};

export type CheckpointInfo = {
  id: string;
  turn: number;
  label: string;
  timeline_len: number;
  history_len: number;
  tab_id?: string;
  document_id?: string;
  revision_id?: number;
  status?: string;
};

export type HarnessSnapshot = {
  session_id: string;
  title: string;
  prompt_count: number;
  mode: AgentMode;
  timeline: TimelineEntry[];
  tools: ToolDescriptor[];
  runtime: RuntimeInfo;
  busy: boolean;
  task_state?: string;
  pending_plan: PendingPlan | null;
  checkpoints: CheckpointInfo[];
  last_capture: string | null;
};

export type EgressPolicy = {
  include_document_summary: boolean;
  include_feature_list: boolean;
  include_parameters: boolean;
  include_file_list: boolean;
  include_screenshots: boolean;
  include_selection: boolean;
  redact_paths: boolean;
  redact_emails: boolean;
};

export type EgressSection = {
  id: string;
  label: string;
  included: boolean;
  item_count: number;
  items: string[];
};

export type EgressManifest = {
  format_version: number;
  generated_at: number;
  provider_mode: string;
  endpoint: string;
  network: boolean;
  policy: EgressPolicy;
  redaction_rules: string[];
  sections: EgressSection[];
  total_items: number;
};

export type PublicProviderConfig = {
  mode: string;
  base_url: string;
  model: string;
  temperature: number;
  max_tokens: number;
  timeout_secs: number;
  max_iterations: number;
  confirm_risky_tools: boolean;
  egress: EgressPolicy;
  api_key_set: boolean;
  api_key_hint: string;
  endpoint: string;
  label: string;
};

export type ProviderConfigInput = {
  mode: string;
  base_url: string;
  model: string;
  api_key: string | null;
  clear_api_key: boolean;
  temperature: number;
  max_tokens: number;
  timeout_secs: number;
  max_iterations: number;
  confirm_risky_tools: boolean;
  egress: EgressPolicy;
};

export type ProviderProbe = {
  ok: boolean;
  endpoint: string;
  model: string;
  latency_ms: number;
  message: string;
};

export type HarnessEventPayload = {
  seq: number;
  snapshot: HarnessSnapshot;
};

export type ConversationExport = {
  file: string;
  relative_path: string;
  path: string;
  bytes: number;
  listing: SandboxListing;
};

export type SessionSummary = {
  id: string;
  title: string;
  mode: string;
  prompt_count: number;
  timeline_len: number;
  message_count: number;
  checkpoint_count: number;
  updated_ms: number;
};

export type SessionSearchHit = {
  id: string;
  title: string;
  mode: string;
  prompt_count: number;
  timeline_len: number;
  message_count: number;
  updated_ms: number;
  archived: boolean;
  snippet: string;
};

export type SessionBackup = {
  file: string;
  relative_path: string;
  path: string;
  bytes: number;
  sessions: number;
  archived: number;
  checkpoints: number;
  listing: SandboxListing;
};

export type SessionBackupInfo = {
  file: string;
  relative_path: string;
  path: string;
  bytes: number;
  modified_ms: number;
  schema_version: number;
  sessions: number;
  archived: number;
  checkpoints: number;
  valid: boolean;
  error: string | null;
};

export type SessionBackupRestore = {
  snapshot: HarnessSnapshot;
  backup_file: string;
  safety_file: string | null;
  sessions: number;
  archived: number;
  checkpoints: number;
};

export type SessionHistory = {
  active_title: string;
  active_mode: string;
  active_prompt_count: number;
  active_timeline_len: number;
  archived: SessionSummary[];
  directory: string;
};

export type VisualTag = {
  render_mode: string;
  reason: string;
  width: number;
  height: number;
};

export type ScenarioResult = {
  id: string;
  title: string;
  passed: boolean;
  verification_passed: boolean;
  recovery: boolean;
  recovered: boolean;
  tool_calls: number;
  tool_failures: number;
  feature_count: number;
  final_shape: string;
  final_volume: number;
  error: string | null;
  visual?: VisualTag | null;
};

export type BenchmarkReport = {
  format: string;
  version: number;
  total: number;
  passed: number;
  failed: number;
  verification_pass_rate: number;
  recovery_total: number;
  recovery_passed: number;
  recovery_rate: number;
  total_tool_calls: number;
  avg_tool_calls: number;
  total_tool_failures: number;
  scenarios: ScenarioResult[];
};

export type SceneOption = {
  id: string;
  title: string;
  source: string;
  prompt: string;
};

export type DisplayModeOption = {
  id: string;
  label: string;
};

export const SCENES: SceneOption[] = [
  {
    id: "pbr_showcase",
    title: "PBR Sphere Grid",
    source: "examples/pbr_scene.rs",
    prompt: "Show the PBR sphere showcase",
  },
  {
    id: "rotating_cube",
    title: "Rotating Cube",
    source: "examples/rotating_cube.rs",
    prompt: "Show the rotating cube example",
  },
  {
    id: "hello_scene",
    title: "Hello Scene",
    source: "examples/hello_scene.rs",
    prompt: "Show the hello scene example",
  },
];

export const DISPLAY_MODES: DisplayModeOption[] = [
  { id: "shaded_with_edges", label: "Shaded + Edges" },
  { id: "shaded", label: "Shaded" },
  { id: "wireframe", label: "Wireframe" },
  { id: "hidden_line", label: "Hidden Line" },
  { id: "flat", label: "Flat" },
  { id: "flat_with_edge", label: "Flat + Edges" },
];

export const EMPTY_STATUS: ViewportStatus = {
  running: false,
  frame_count: 0,
  width: 0,
  height: 0,
  triangles: 0,
  adapter: "",
  renderer: "rustcoin3d",
  scene: "pbr_showcase",
  scene_title: "PBR Sphere Grid",
  scene_source: "examples/pbr_scene.rs",
  display_mode: "shaded_with_edges",
  selection: "",
  selection_target: null,
  cad: {
    active: false,
    kind: "",
    title: "",
    source: "",
    shape: "",
    volume: 0,
    surface_area: 0,
    bbox: "",
    topology: "",
    mesh: "",
    deflection: 0,
    width: 0,
    depth: 0,
    height: 0,
    radius: 0,
    top_radius: 0,
    major_radius: 0,
    minor_radius: 0,
    hole_radius: 0,
    error: null,
  },
  evidence: null,
  history: {
    can_undo: false,
    can_redo: false,
    features: [],
    parameters: [],
    bindings: [],
  },
  workspace: {
    active_id: 0,
    tabs: [],
  },
  error: null,
};
