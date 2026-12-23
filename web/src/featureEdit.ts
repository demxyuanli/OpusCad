import { CAD_MODELS, defaultParams, type CadField } from "./cad";
import type {
  CadSpecDetail,
  FeatureDetail,
  FeatureEditInput,
  LocalFrame,
  LoftSection,
  MirrorPlaneName,
  RevolveAxisName,
  SketchConstraint,
  SketchEntity,
} from "./types";

export const BOOLEAN_OPERATIONS = [
  { id: "cut", label: "Cut" },
  { id: "fuse", label: "Fuse" },
  { id: "common", label: "Common" },
];

export const OPERAND_KINDS = [
  { id: "box", label: "Box" },
  { id: "cylinder", label: "Cylinder" },
  { id: "sphere", label: "Sphere" },
  { id: "cone", label: "Cone" },
  { id: "torus", label: "Torus" },
];

export type FeatureEditForm = {
  name: string;
  operation: string;
  operandKind: string;
  spec: CadSpecDetail;
  translate: [number, number, number];
  rotateDeg: [number, number, number];
  edgesText: string;
  openingFacesText: string;
  distance: number;
  thickness: number;
  count: number;
  steps: number;
  keepOriginal: boolean;
  plane: MirrorPlaneName;
  profileText: string;
  holesText: string;
  sketchOperation: string;
  extrudeHeight: number;
  revolveAxis: RevolveAxisName;
  angleDeg: number;
  constraintsText: string;
  pathText: string;
  sectionsText: string;
  ruled: boolean;
  frameText: string;
  entitiesText: string;
  holeEntitiesText: string;
  pathEntitiesText: string;
};

export function formatSketchEntities(entities: SketchEntity[] | undefined): string {
  return entities && entities.length > 0 ? JSON.stringify(entities, null, 2) : "";
}

export function parseSketchEntities(text: string, label: string): SketchEntity[] {
  const trimmed = text.trim();
  if (!trimmed) {
    return [];
  }
  let value: unknown;
  try {
    value = JSON.parse(trimmed);
  } catch (error) {
    throw new Error(
      `${label} must be valid JSON: ${error instanceof Error ? error.message : String(error)}`,
    );
  }
  if (!Array.isArray(value)) {
    throw new Error(
      `${label} must be a JSON array, e.g. [{"kind":"circle","center":[0,0],"radius":2}].`,
    );
  }
  return value as SketchEntity[];
}

export function formatHoleEntities(loops: SketchEntity[][] | undefined): string {
  return loops && loops.length > 0 ? JSON.stringify(loops, null, 2) : "";
}

export function parseHoleEntities(text: string): SketchEntity[][] {
  const trimmed = text.trim();
  if (!trimmed) {
    return [];
  }
  let value: unknown;
  try {
    value = JSON.parse(trimmed);
  } catch (error) {
    throw new Error(
      `Hole entities must be valid JSON: ${error instanceof Error ? error.message : String(error)}`,
    );
  }
  if (!Array.isArray(value)) {
    throw new Error(
      'Hole entities must be a JSON array of entity loops, e.g. [[{"kind":"circle","center":[1,1],"radius":0.5}]].',
    );
  }
  return value as SketchEntity[][];
}

export function formatLocalFrame(frame: LocalFrame | null | undefined): string {
  return frame ? JSON.stringify(frame, null, 2) : "";
}

export function parseLocalFrame(text: string): LocalFrame | undefined {
  const trimmed = text.trim();
  if (!trimmed) {
    return undefined;
  }
  let value: unknown;
  try {
    value = JSON.parse(trimmed);
  } catch (error) {
    throw new Error(
      `Local frame must be valid JSON: ${error instanceof Error ? error.message : String(error)}`,
    );
  }
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    throw new Error(
      'Local frame must be an object, e.g. {"origin":[0,0,5],"u_axis":[1,0,0],"v_axis":[0,1,0]}.',
    );
  }
  return value as LocalFrame;
}

export function formatConstraints(constraints: SketchConstraint[] | undefined): string {
  return constraints && constraints.length > 0 ? JSON.stringify(constraints, null, 2) : "";
}

export function parseConstraints(text: string): SketchConstraint[] {
  const trimmed = text.trim();
  if (!trimmed) {
    return [];
  }
  let value: unknown;
  try {
    value = JSON.parse(trimmed);
  } catch (error) {
    throw new Error(
      `Constraints must be valid JSON: ${error instanceof Error ? error.message : String(error)}`,
    );
  }
  if (!Array.isArray(value)) {
    throw new Error('Constraints must be a JSON array, e.g. [{"kind":"length","edge":0,"value":4}].');
  }
  return value as SketchConstraint[];
}

export function formatSections(sections: LoftSection[]): string {
  return JSON.stringify(sections, null, 2);
}

export function parseSections(text: string): LoftSection[] {
  const trimmed = text.trim();
  if (!trimmed) {
    return [];
  }
  let value: unknown;
  try {
    value = JSON.parse(trimmed);
  } catch (error) {
    throw new Error(
      `Sections must be valid JSON: ${error instanceof Error ? error.message : String(error)}`,
    );
  }
  if (!Array.isArray(value)) {
    throw new Error('Sections must be a JSON array, e.g. [{"offset":0,"profile":[[0,0],[2,0],[2,2],[0,2]]}].');
  }
  return value as LoftSection[];
}

export function formatProfile(profile: number[][]): string {
  return profile.map((point) => `${point[0]}, ${point[1]}`).join("; ");
}

export function formatProfiles(profiles: number[][][]): string {
  return profiles.map(formatProfile).join(" | ");
}

export function parseProfiles(text: string): [number, number][][] {
  return text
    .split("|")
    .map((chunk) => parseProfile(chunk))
    .filter((points) => points.length > 0);
}

export function parseProfile(text: string): [number, number][] {
  const points: [number, number][] = [];
  const rows = text
    .split(/[\n;]+/)
    .map((row) => row.trim())
    .filter((row) => row.length > 0);
  for (const row of rows) {
    const parts = row
      .split(/[\s,]+/)
      .map((part) => part.trim())
      .filter((part) => part.length > 0);
    if (parts.length !== 2) {
      continue;
    }
    const u = Number(parts[0]);
    const v = Number(parts[1]);
    if (Number.isFinite(u) && Number.isFinite(v)) {
      points.push([u, v]);
    }
  }
  return points;
}

export function specFields(kind: string): CadField[] {
  const model = CAD_MODELS.find((item) => item.id === kind);
  if (!model) {
    return [];
  }
  return model.fields.filter((field) => field.key !== "deflection");
}

export function defaultSpecDetail(kind: string): CadSpecDetail {
  const params = defaultParams(kind);
  return {
    kind,
    width: params.width,
    depth: params.depth,
    height: params.height,
    radius: params.radius,
    top_radius: params.top_radius,
    major_radius: params.major_radius,
    minor_radius: params.minor_radius,
    hole_radius: params.hole_radius,
    deflection: params.deflection,
  };
}

function tuple3(values: [number, number, number]): [number, number, number] {
  return [values[0], values[1], values[2]];
}

function baseForm(): FeatureEditForm {
  return {
    name: "",
    operation: "cut",
    operandKind: "cylinder",
    spec: defaultSpecDetail("box"),
    translate: [0, 0, 0],
    rotateDeg: [0, 0, 0],
    edgesText: "0",
    openingFacesText: "0",
    distance: 0.2,
    thickness: 0.2,
    count: 2,
    steps: 3,
    keepOriginal: false,
    plane: "xy",
    profileText: "0, 0; 2, 0; 2, 2; 0, 2",
    holesText: "",
    sketchOperation: "fuse",
    extrudeHeight: 2,
    revolveAxis: "y",
    angleDeg: 360,
    constraintsText: "",
    pathText: "0, 0; 4, 0",
    sectionsText: "",
    ruled: false,
    frameText: "",
    entitiesText: "",
    holeEntitiesText: "",
    pathEntitiesText: "",
  };
}

export function initialFeatureForm(detail: FeatureDetail | null): FeatureEditForm {
  const base = baseForm();
  if (!detail) {
    return base;
  }
  switch (detail.op) {
    case "primitive":
      return { ...base, spec: { ...detail.spec } };
    case "boolean":
      return {
        ...base,
        operation: detail.operation,
        operandKind: detail.operand.spec.kind,
        spec: { ...detail.operand.spec },
        translate: tuple3(detail.operand.translate),
        rotateDeg: tuple3(detail.operand.rotate_deg),
      };
    case "transform":
      return {
        ...base,
        translate: tuple3(detail.translate),
        rotateDeg: tuple3(detail.rotate_deg),
      };
    case "fillet":
      return {
        ...base,
        spec: { ...base.spec, radius: detail.radius },
        edgesText: detail.edges.join(", "),
      };
    case "chamfer":
      return {
        ...base,
        distance: detail.distance,
        edgesText: detail.edges.join(", "),
      };
    case "shell":
      return {
        ...base,
        thickness: detail.thickness,
        openingFacesText: detail.opening_faces.join(", "),
      };
    case "wedge":
      return {
        ...base,
        spec: {
          ...base.spec,
          kind: "wedge",
          width: detail.dx,
          depth: detail.dy,
          height: detail.dz,
        },
        distance: detail.ltx,
      };
    case "extrude":
      return {
        ...base,
        plane: detail.plane,
        profileText: formatProfile(detail.profile),
        holesText: formatProfiles(detail.holes ?? []),
        constraintsText: formatConstraints(detail.constraints),
        sketchOperation: detail.operation ?? "fuse",
        extrudeHeight: detail.height,
        frameText: formatLocalFrame(detail.frame),
        entitiesText: formatSketchEntities(detail.entities),
        holeEntitiesText: formatHoleEntities(detail.hole_entities),
      };
    case "revolve":
      return {
        ...base,
        plane: detail.plane,
        profileText: formatProfile(detail.profile),
        holesText: formatProfiles(detail.holes ?? []),
        constraintsText: formatConstraints(detail.constraints),
        sketchOperation: detail.operation ?? "fuse",
        revolveAxis: detail.axis,
        angleDeg: detail.angle_deg,
        frameText: formatLocalFrame(detail.frame),
        entitiesText: formatSketchEntities(detail.entities),
        holeEntitiesText: formatHoleEntities(detail.hole_entities),
      };
    case "loft":
      return {
        ...base,
        plane: detail.plane,
        sectionsText: formatSections(detail.sections),
        sketchOperation: detail.operation ?? "fuse",
        ruled: detail.ruled ?? false,
        frameText: formatLocalFrame(detail.frame),
      };
    case "path_sweep":
      return {
        ...base,
        plane: detail.plane,
        profileText: formatProfile(detail.profile),
        holesText: formatProfiles(detail.holes ?? []),
        constraintsText: formatConstraints(detail.constraints),
        pathText: formatProfile(detail.path),
        sketchOperation: detail.operation ?? "fuse",
        ruled: detail.ruled ?? false,
        frameText: formatLocalFrame(detail.frame),
        entitiesText: formatSketchEntities(detail.entities),
        holeEntitiesText: formatHoleEntities(detail.hole_entities),
        pathEntitiesText: formatSketchEntities(detail.path_entities),
      };
    case "pattern":
      return {
        ...base,
        count: detail.count,
        translate: tuple3(detail.translate),
        rotateDeg: tuple3(detail.rotate_deg),
      };
    case "mirror":
      return {
        ...base,
        plane: detail.plane,
        keepOriginal: detail.keep_original,
      };
    case "sweep":
      return {
        ...base,
        steps: detail.steps,
        translate: tuple3(detail.translate),
        rotateDeg: tuple3(detail.rotate_deg),
      };
    case "import":
      return base;
  }
}

function parseIndexList(text: string): number[] {
  const tokens = text
    .split(/[\s,]+/)
    .map((part) => part.trim())
    .filter((part) => part.length > 0);
  const indices: number[] = [];
  for (const token of tokens) {
    const value = Number(token);
    if (!Number.isInteger(value) || value < 0) {
      throw new Error(
        `Edge/face indices must be non-negative whole numbers separated by commas; found "${token}".`,
      );
    }
    indices.push(value);
  }
  return indices;
}

function specPatch(spec: CadSpecDetail): FeatureEditInput {
  const keys = new Set(specFields(spec.kind).map((field) => field.key));
  const patch: FeatureEditInput = {};
  if (keys.has("width")) patch.width = spec.width;
  if (keys.has("depth")) patch.depth = spec.depth;
  if (keys.has("height")) patch.height = spec.height;
  if (keys.has("radius")) patch.radius = spec.radius;
  if (keys.has("top_radius")) patch.top_radius = spec.top_radius;
  if (keys.has("major_radius")) patch.major_radius = spec.major_radius;
  if (keys.has("minor_radius")) patch.minor_radius = spec.minor_radius;
  if (keys.has("hole_radius")) patch.hole_radius = spec.hole_radius;
  return patch;
}

export function buildFeatureEdit(
  detail: FeatureDetail,
  form: FeatureEditForm,
): FeatureEditInput {
  const name = form.name.trim() ? { name: form.name.trim() } : {};
  switch (detail.op) {
    case "primitive":
      return { ...name, ...specPatch(form.spec) };
    case "boolean":
      return {
        ...name,
        operation: form.operation,
        operand_kind: form.operandKind,
        ...specPatch(form.spec),
        translate: tuple3(form.translate),
        rotate_deg: tuple3(form.rotateDeg),
      };
    case "transform":
      return {
        ...name,
        translate: tuple3(form.translate),
        rotate_deg: tuple3(form.rotateDeg),
      };
    case "fillet":
      return {
        ...name,
        radius: form.spec.radius,
        edges: parseIndexList(form.edgesText),
      };
    case "chamfer":
      return {
        ...name,
        distance: form.distance,
        edges: parseIndexList(form.edgesText),
      };
    case "shell":
      return {
        ...name,
        thickness: form.thickness,
        opening_faces: parseIndexList(form.openingFacesText),
      };
    case "wedge":
      return {
        ...name,
        width: form.spec.width,
        depth: form.spec.depth,
        height: form.spec.height,
        ...(form.distance > 0 ? { ltx: form.distance } : {}),
      };
    case "extrude": {
      const entities = parseSketchEntities(form.entitiesText, "Sketch entities");
      const holeEntities = parseHoleEntities(form.holeEntitiesText);
      const frame = parseLocalFrame(form.frameText);
      return {
        ...name,
        plane: form.plane,
        profile: parseProfile(form.profileText),
        holes: parseProfiles(form.holesText),
        constraints: parseConstraints(form.constraintsText),
        ...(entities.length > 0 ? { entities } : {}),
        ...(holeEntities.length > 0 ? { hole_entities: holeEntities } : {}),
        ...(frame ? { frame } : {}),
        operation: form.sketchOperation,
        height: form.extrudeHeight,
      };
    }
    case "revolve": {
      const entities = parseSketchEntities(form.entitiesText, "Sketch entities");
      const holeEntities = parseHoleEntities(form.holeEntitiesText);
      const frame = parseLocalFrame(form.frameText);
      return {
        ...name,
        plane: form.plane,
        profile: parseProfile(form.profileText),
        holes: parseProfiles(form.holesText),
        constraints: parseConstraints(form.constraintsText),
        ...(entities.length > 0 ? { entities } : {}),
        ...(holeEntities.length > 0 ? { hole_entities: holeEntities } : {}),
        ...(frame ? { frame } : {}),
        operation: form.sketchOperation,
        axis: form.revolveAxis,
        angle_deg: form.angleDeg,
      };
    }
    case "loft": {
      const frame = parseLocalFrame(form.frameText);
      return {
        ...name,
        plane: form.plane,
        sections: parseSections(form.sectionsText),
        ...(frame ? { frame } : {}),
        operation: form.sketchOperation,
        ruled: form.ruled,
      };
    }
    case "path_sweep": {
      const entities = parseSketchEntities(form.entitiesText, "Sketch entities");
      const holeEntities = parseHoleEntities(form.holeEntitiesText);
      const pathEntities = parseSketchEntities(form.pathEntitiesText, "Path entities");
      const frame = parseLocalFrame(form.frameText);
      return {
        ...name,
        plane: form.plane,
        profile: parseProfile(form.profileText),
        holes: parseProfiles(form.holesText),
        constraints: parseConstraints(form.constraintsText),
        ...(entities.length > 0 ? { entities } : {}),
        ...(holeEntities.length > 0 ? { hole_entities: holeEntities } : {}),
        ...(pathEntities.length > 0 ? { path_entities: pathEntities } : {}),
        ...(frame ? { frame } : {}),
        path: parseProfile(form.pathText),
        operation: form.sketchOperation,
        ruled: form.ruled,
      };
    }
    case "pattern":
      return {
        ...name,
        count: form.count,
        translate: tuple3(form.translate),
        rotate_deg: tuple3(form.rotateDeg),
      };
    case "mirror":
      return {
        ...name,
        plane: form.plane,
        keep_original: form.keepOriginal,
      };
    case "sweep":
      return {
        ...name,
        steps: form.steps,
        translate: tuple3(form.translate),
        rotate_deg: tuple3(form.rotateDeg),
      };
    case "import":
      return { ...name };
  }
}

export function validateFeatureEdit(detail: FeatureDetail, form: FeatureEditForm): string | null {
  try {
    buildFeatureEdit(detail, form);
    return null;
  } catch (error) {
    return error instanceof Error ? error.message : String(error);
  }
}
