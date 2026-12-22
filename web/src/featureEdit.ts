import { CAD_MODELS, defaultParams, type CadField } from "./cad";
import type {
  CadSpecDetail,
  FeatureDetail,
  FeatureEditInput,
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
  plane: "xy" | "yz" | "zx";
};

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
  return text
    .split(/[\s,]+/)
    .map((part) => part.trim())
    .filter((part) => part.length > 0)
    .map((part) => Number(part));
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
      return { ...name, ...specPatch(form.spec), ...(form.distance > 0 ? { ltx: form.distance } : {}) };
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
