export type CadParamKey =
  | "width"
  | "depth"
  | "height"
  | "radius"
  | "top_radius"
  | "major_radius"
  | "minor_radius"
  | "hole_radius"
  | "deflection";

export type CadParams = Record<CadParamKey, number>;

export type CadField = {
  key: CadParamKey;
  label: string;
  min: number;
  max: number;
  step: number;
};

export type CadModelOption = {
  id: string;
  title: string;
  source: string;
  fields: CadField[];
};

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

export type CadSpecInput = CadParams & { kind: string };

const BASE_PARAMS: CadParams = {
  width: 4.0,
  depth: 3.0,
  height: 2.0,
  radius: 1.5,
  top_radius: 0.6,
  major_radius: 1.6,
  minor_radius: 0.6,
  hole_radius: 0.8,
  deflection: 0.05,
};

const DEFLECTION_FIELD: CadField = {
  key: "deflection",
  label: "Deflection",
  min: 0.01,
  max: 0.5,
  step: 0.01,
};

export const CAD_MODELS: CadModelOption[] = [
  {
    id: "box",
    title: "Box",
    source: "BRepPrimBox",
    fields: [
      { key: "width", label: "Width X", min: 0.2, max: 10, step: 0.1 },
      { key: "depth", label: "Depth Y", min: 0.2, max: 10, step: 0.1 },
      { key: "height", label: "Height Z", min: 0.2, max: 10, step: 0.1 },
      DEFLECTION_FIELD,
    ],
  },
  {
    id: "cylinder",
    title: "Cylinder",
    source: "BRepPrimCylinder",
    fields: [
      { key: "radius", label: "Radius", min: 0.2, max: 5, step: 0.1 },
      { key: "height", label: "Height", min: 0.2, max: 10, step: 0.1 },
      DEFLECTION_FIELD,
    ],
  },
  {
    id: "sphere",
    title: "Sphere",
    source: "BRepPrimSphere",
    fields: [
      { key: "radius", label: "Radius", min: 0.2, max: 5, step: 0.1 },
      DEFLECTION_FIELD,
    ],
  },
  {
    id: "cone",
    title: "Cone",
    source: "BRepPrimCone",
    fields: [
      { key: "radius", label: "Base radius", min: 0.2, max: 5, step: 0.1 },
      { key: "top_radius", label: "Top radius", min: 0, max: 4.9, step: 0.1 },
      { key: "height", label: "Height", min: 0.2, max: 10, step: 0.1 },
      DEFLECTION_FIELD,
    ],
  },
  {
    id: "torus",
    title: "Torus",
    source: "BRepPrimTorus",
    fields: [
      { key: "major_radius", label: "Major radius", min: 0.3, max: 5, step: 0.1 },
      { key: "minor_radius", label: "Minor radius", min: 0.1, max: 4.9, step: 0.1 },
      DEFLECTION_FIELD,
    ],
  },
  {
    id: "plate_hole",
    title: "Plate + Hole",
    source: "Boolean Cut",
    fields: [
      { key: "width", label: "Width X", min: 0.4, max: 10, step: 0.1 },
      { key: "depth", label: "Depth Y", min: 0.4, max: 10, step: 0.1 },
      { key: "height", label: "Thickness", min: 0.2, max: 5, step: 0.1 },
      { key: "hole_radius", label: "Hole radius", min: 0.1, max: 4.9, step: 0.1 },
      DEFLECTION_FIELD,
    ],
  },
];

const KIND_DEFAULTS: Record<string, Partial<CadParams>> = {
  box: { width: 4.0, depth: 3.0, height: 2.0 },
  cylinder: { radius: 1.5, height: 3.0 },
  sphere: { radius: 1.5 },
  cone: { radius: 1.6, top_radius: 0.6, height: 3.0 },
  torus: { major_radius: 1.6, minor_radius: 0.6 },
  plate_hole: { width: 4.0, depth: 3.0, height: 1.0, hole_radius: 0.8 },
};

export function defaultParams(kind: string): CadParams {
  return { ...BASE_PARAMS, ...(KIND_DEFAULTS[kind] ?? {}) };
}

export function createParamTable(): Record<string, CadParams> {
  const table: Record<string, CadParams> = {};
  for (const model of CAD_MODELS) {
    table[model.id] = defaultParams(model.id);
  }
  return table;
}

export function toSpecInput(kind: string, params: CadParams): CadSpecInput {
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

export function paramsFromStatus(status: CadStatus): CadParams {
  return {
    width: status.width,
    depth: status.depth,
    height: status.height,
    radius: status.radius,
    top_radius: status.top_radius,
    major_radius: status.major_radius,
    minor_radius: status.minor_radius,
    hole_radius: status.hole_radius,
    deflection: status.deflection,
  };
}

export const CAD_PROMPTS: Record<string, string> = {
  box: "Create a box 4 x 3 x 2",
  cylinder: "Create a cylinder radius 1.5 height 3",
  sphere: "Create a sphere radius 1.5",
  cone: "Create a cone radius 1.6 top radius 0.6 height 3",
  torus: "Create a torus major radius 1.6 minor radius 0.6",
  plate_hole: "Create a plate 5 x 4 x 1 with a hole radius 1.0",
};
