import type { Dispatch, SetStateAction } from "react";

import {
  BOOLEAN_OPERATIONS,
  OPERAND_KINDS,
  defaultSpecDetail,
  specFields,
  type FeatureEditForm,
} from "./featureEdit";
import AdvancedJsonField from "./AdvancedJsonField";
import { tr, useI18n } from "./i18n";
import { cadFieldLabel, cadModelLabel } from "./labels";
import type { CadSpecDetail, FeatureDetail } from "./types";

const AXES = ["X", "Y", "Z"] as const;

function readNumber(raw: string): number | null {
  if (raw.trim() === "") {
    return 0;
  }
  const value = Number(raw);
  return Number.isFinite(value) ? value : null;
}

function VectorInput({
  label,
  values,
  step,
  onChange,
}: {
  label: string;
  values: [number, number, number];
  step: number;
  onChange: (axis: number, value: number) => void;
}) {
  return (
    <div className="feature-vector">
      <span className="feature-vector-label">{label}</span>
      <div className="feature-vector-inputs">
        {AXES.map((axis, index) => (
          <label key={axis} className="feature-axis">
            <span>{axis}</span>
            <input
              type="number"
              step={step}
              value={values[index]}
              onChange={(event) => {
                const next = readNumber(event.target.value);
                if (next !== null) {
                  onChange(index, next);
                }
              }}
            />
          </label>
        ))}
      </div>
    </div>
  );
}

function SpecFields({
  spec,
  onChange,
}: {
  spec: CadSpecDetail;
  onChange: (key: string, value: number) => void;
}) {
  const { t } = useI18n();
  const fields = specFields(spec.kind);
  return (
    <div className="params-fields">
      {fields.map((field) => (
        <label key={field.key} className="param-field">
          <span>{cadFieldLabel(spec.kind, field.key, field.label, t)}</span>
          <input
            type="number"
            min={field.min}
            max={field.max}
            step={field.step}
            value={spec[field.key]}
            onChange={(event) => {
              const next = readNumber(event.target.value);
              if (next !== null) {
                onChange(field.key, next);
              }
            }}
          />
        </label>
      ))}
    </div>
  );
}

type FeatureOperationFieldsProps = {
  detail: FeatureDetail;
  form: FeatureEditForm;
  setForm: Dispatch<SetStateAction<FeatureEditForm>>;
};

export default function FeatureOperationFields({
  detail,
  form,
  setForm,
}: FeatureOperationFieldsProps) {
  const { t } = useI18n();

  const updateSpec = (key: string, value: number) => {
    setForm((prev) => ({
      ...prev,
      spec: { ...prev.spec, [key]: value } as CadSpecDetail,
    }));
  };

  const updateVector = (
    field: "translate" | "rotateDeg",
    axis: number,
    value: number,
  ) => {
    setForm((prev) => {
      const source = prev[field];
      const next: [number, number, number] = [source[0], source[1], source[2]];
      next[axis] = value;
      return { ...prev, [field]: next };
    });
  };

  const changeOperandKind = (nextKind: string) => {
    setForm((prev) => ({
      ...prev,
      operandKind: nextKind,
      spec: defaultSpecDetail(nextKind),
    }));
  };

  const planeSelect = (
    <label className="param-field">
      <span>{t("feature.plane")}</span>
      <select
        className="param-select"
        value={form.plane}
        onChange={(event) =>
          setForm((prev) => ({
            ...prev,
            plane: event.target.value as "xy" | "yz" | "zx",
          }))
        }
      >
        <option value="xy">XY</option>
        <option value="yz">YZ</option>
        <option value="zx">ZX</option>
      </select>
    </label>
  );

  const sketchOperationSelect = (
    <label className="param-field">
      <span>{t("feature.sketchOperation")}</span>
      <select
        className="param-select"
        value={form.sketchOperation}
        onChange={(event) =>
          setForm((prev) => ({
            ...prev,
            sketchOperation: event.target.value,
          }))
        }
      >
        {BOOLEAN_OPERATIONS.map((item) => (
          <option key={item.id} value={item.id}>
            {tr(t, `boolean.${item.id}`, item.label)}
          </option>
        ))}
      </select>
    </label>
  );

  if (detail.op === "primitive") {
    return <SpecFields spec={form.spec} onChange={updateSpec} />;
  }

  if (detail.op === "boolean") {
    return (
      <>
        <div className="feature-edit-row">
          <label className="param-field">
            <span>{t("feature.operation")}</span>
            <select
              className="param-select"
              value={form.operation}
              onChange={(event) =>
                setForm((prev) => ({ ...prev, operation: event.target.value }))
              }
            >
              {BOOLEAN_OPERATIONS.map((item) => (
                <option key={item.id} value={item.id}>
                  {tr(t, `boolean.${item.id}`, item.label)}
                </option>
              ))}
            </select>
          </label>
          <label className="param-field">
            <span>{t("feature.operand")}</span>
            <select
              className="param-select"
              value={form.operandKind}
              onChange={(event) => changeOperandKind(event.target.value)}
            >
              {OPERAND_KINDS.map((item) => (
                <option key={item.id} value={item.id}>
                  {cadModelLabel(item.id, item.label, t)}
                </option>
              ))}
            </select>
          </label>
        </div>
        <SpecFields spec={form.spec} onChange={updateSpec} />
        <div className="feature-vectors">
          <VectorInput
            label={t("feature.operandOffset")}
            values={form.translate}
            step={0.1}
            onChange={(axis, value) => updateVector("translate", axis, value)}
          />
          <VectorInput
            label={t("feature.operandRotation")}
            values={form.rotateDeg}
            step={5}
            onChange={(axis, value) => updateVector("rotateDeg", axis, value)}
          />
        </div>
      </>
    );
  }

  if (detail.op === "transform") {
    return (
      <div className="feature-vectors">
        <VectorInput
          label={t("feature.translate")}
          values={form.translate}
          step={0.1}
          onChange={(axis, value) => updateVector("translate", axis, value)}
        />
        <VectorInput
          label={t("feature.rotate")}
          values={form.rotateDeg}
          step={5}
          onChange={(axis, value) => updateVector("rotateDeg", axis, value)}
        />
      </div>
    );
  }

  if (
    detail.op === "extrude" ||
    detail.op === "revolve" ||
    detail.op === "path_sweep"
  ) {
    return (
      <>
        <div className="feature-edit-row">
          {planeSelect}
          {sketchOperationSelect}
          {detail.op === "extrude" ? (
            <label className="param-field">
              <span>{t("feature.extrudeHeight")}</span>
              <input
                type="number"
                min={0.01}
                step={0.1}
                value={form.extrudeHeight}
                onChange={(event) => {
                  const next = readNumber(event.target.value);
                  if (next !== null) {
                    setForm((prev) => ({ ...prev, extrudeHeight: next }));
                  }
                }}
              />
            </label>
          ) : null}
          {detail.op === "revolve" ? (
            <>
              <label className="param-field">
                <span>{t("feature.revolveAxis")}</span>
                <select
                  className="param-select"
                  value={form.revolveAxis}
                  onChange={(event) =>
                    setForm((prev) => ({
                      ...prev,
                      revolveAxis: event.target.value as "x" | "y" | "z",
                    }))
                  }
                >
                  <option value="x">X</option>
                  <option value="y">Y</option>
                  <option value="z">Z</option>
                </select>
              </label>
              <label className="param-field">
                <span>{t("feature.angleDeg")}</span>
                <input
                  type="number"
                  min={1}
                  max={360}
                  step={5}
                  value={form.angleDeg}
                  onChange={(event) => {
                    const next = readNumber(event.target.value);
                    if (next !== null) {
                      setForm((prev) => ({ ...prev, angleDeg: next }));
                    }
                  }}
                />
              </label>
            </>
          ) : null}
          {detail.op === "path_sweep" ? (
            <label className="param-field">
              <span>{t("feature.ruled")}</span>
              <input
                type="checkbox"
                checked={form.ruled}
                onChange={(event) =>
                  setForm((prev) => ({ ...prev, ruled: event.target.checked }))
                }
              />
            </label>
          ) : null}
        </div>
        <AdvancedJsonField
          label={t("feature.profile")}
          value={form.profileText}
          rows={4}
          placeholder="0, 0; 2, 0; 2, 2; 0, 2"
          onChange={(v) => setForm((prev) => ({ ...prev, profileText: v }))}
        />
        <AdvancedJsonField
          label={t("feature.holes")}
          value={form.holesText}
          rows={3}
          placeholder="1, 1; 2, 1; 2, 2; 1, 2 | 3, 1; 4, 1; 4, 2; 3, 2"
          onChange={(v) => setForm((prev) => ({ ...prev, holesText: v }))}
        />
        {detail.op === "path_sweep" ? (
          <AdvancedJsonField
            label={t("feature.path")}
            value={form.pathText}
            rows={3}
            placeholder="0, 0; 4, 0"
            onChange={(v) => setForm((prev) => ({ ...prev, pathText: v }))}
          />
        ) : null}
        <AdvancedJsonField
          label={t("feature.constraints")}
          value={form.constraintsText}
          rows={4}
          placeholder='[{"kind":"length","edge":0,"value":4}]'
          onChange={(v) => setForm((prev) => ({ ...prev, constraintsText: v }))}
        />
        <AdvancedJsonField
          label={t("feature.entities")}
          value={form.entitiesText}
          rows={4}
          placeholder='[{"kind":"circle","center":[0,0],"radius":2,"segments":32}]'
          onChange={(v) => setForm((prev) => ({ ...prev, entitiesText: v }))}
        />
        <AdvancedJsonField
          label={t("feature.holeEntities")}
          value={form.holeEntitiesText}
          rows={3}
          placeholder='[[{"kind":"circle","center":[1,1],"radius":0.5}]]'
          onChange={(v) => setForm((prev) => ({ ...prev, holeEntitiesText: v }))}
        />
        {detail.op === "path_sweep" ? (
          <AdvancedJsonField
            label={t("feature.pathEntities")}
            value={form.pathEntitiesText}
            rows={3}
            placeholder='[{"kind":"line","start":[0,0],"end":[3,0]},{"kind":"arc","center":[3,1],"radius":1,"start_deg":270,"end_deg":90,"segments":16}]'
            onChange={(v) => setForm((prev) => ({ ...prev, pathEntitiesText: v }))}
          />
        ) : null}
        <AdvancedJsonField
          label={t("feature.frame")}
          value={form.frameText}
          rows={4}
          placeholder='{"origin":[0,0,5],"u_axis":[1,0,0],"v_axis":[0,1,0]}'
          onChange={(v) => setForm((prev) => ({ ...prev, frameText: v }))}
        />
      </>
    );
  }

  if (detail.op === "loft") {
    return (
      <>
        <div className="feature-edit-row">
          {planeSelect}
          {sketchOperationSelect}
          <label className="param-field">
            <span>{t("feature.ruled")}</span>
            <input
              type="checkbox"
              checked={form.ruled}
              onChange={(event) =>
                setForm((prev) => ({ ...prev, ruled: event.target.checked }))
              }
            />
          </label>
        </div>
        <AdvancedJsonField
          label={t("feature.sections")}
          value={form.sectionsText}
          rows={8}
          placeholder='[{"offset":0,"profile":[[0,0],[2,0],[2,2],[0,2]]}]'
          onChange={(v) => setForm((prev) => ({ ...prev, sectionsText: v }))}
        />
        <AdvancedJsonField
          label={t("feature.frame")}
          value={form.frameText}
          rows={4}
          placeholder='{"origin":[0,0,5],"u_axis":[1,0,0],"v_axis":[0,1,0]}'
          onChange={(v) => setForm((prev) => ({ ...prev, frameText: v }))}
        />
      </>
    );
  }

  if (detail.op === "fillet" || detail.op === "chamfer") {
    const isFillet = detail.op === "fillet";
    const value = isFillet ? form.spec.radius : form.distance;
    return (
      <div className="feature-edit-row">
        <label className="param-field">
          <span>{isFillet ? t("feature.radius") : t("feature.distance")}</span>
          <input
            type="number"
            min={0.01}
            step={0.05}
            value={value}
            onChange={(event) => {
              const next = readNumber(event.target.value);
              if (next === null) {
                return;
              }
              if (isFillet) {
                updateSpec("radius", next);
              } else {
                setForm((prev) => ({ ...prev, distance: next }));
              }
            }}
          />
        </label>
        <label className="param-field">
          <span>{t("feature.edgeIndices")}</span>
          <input
            type="text"
            value={form.edgesText}
            placeholder="0, 1"
            onChange={(event) =>
              setForm((prev) => ({ ...prev, edgesText: event.target.value }))
            }
          />
        </label>
      </div>
    );
  }

  if (detail.op === "shell") {
    return (
      <div className="feature-edit-row">
        <label className="param-field">
          <span>{t("feature.thickness")}</span>
          <input
            type="number"
            min={0.01}
            step={0.05}
            value={form.thickness}
            onChange={(event) => {
              const next = readNumber(event.target.value);
              if (next !== null) {
                setForm((prev) => ({ ...prev, thickness: next }));
              }
            }}
          />
        </label>
        <label className="param-field">
          <span>{t("feature.openingFaces")}</span>
          <input
            type="text"
            value={form.openingFacesText}
            placeholder="0, 1"
            onChange={(event) =>
              setForm((prev) => ({ ...prev, openingFacesText: event.target.value }))
            }
          />
        </label>
      </div>
    );
  }

  if (detail.op === "wedge") {
    return (
      <div className="feature-edit-row">
        <label className="param-field">
          <span>{t("feature.wedgeWidth")}</span>
          <input
            type="number"
            min={0.2}
            step={0.1}
            value={form.spec.width}
            onChange={(event) => {
              const next = readNumber(event.target.value);
              if (next !== null) updateSpec("width", next);
            }}
          />
        </label>
        <label className="param-field">
          <span>{t("feature.wedgeDepth")}</span>
          <input
            type="number"
            min={0.2}
            step={0.1}
            value={form.spec.depth}
            onChange={(event) => {
              const next = readNumber(event.target.value);
              if (next !== null) updateSpec("depth", next);
            }}
          />
        </label>
        <label className="param-field">
          <span>{t("feature.wedgeHeight")}</span>
          <input
            type="number"
            min={0.2}
            step={0.1}
            value={form.spec.height}
            onChange={(event) => {
              const next = readNumber(event.target.value);
              if (next !== null) updateSpec("height", next);
            }}
          />
        </label>
        <label className="param-field">
          <span>{t("feature.ltx")}</span>
          <input
            type="number"
            min={0.01}
            step={0.1}
            value={form.distance}
            onChange={(event) => {
              const next = readNumber(event.target.value);
              if (next !== null) {
                setForm((prev) => ({ ...prev, distance: next }));
              }
            }}
          />
        </label>
      </div>
    );
  }

  if (detail.op === "pattern" || detail.op === "sweep") {
    const isPattern = detail.op === "pattern";
    const value = isPattern ? form.count : form.steps;
    return (
      <>
        <div className="feature-edit-row">
          <label className="param-field">
            <span>{isPattern ? t("feature.count") : t("feature.steps")}</span>
            <input
              type="number"
              min={2}
              max={64}
              step={1}
              value={value}
              onChange={(event) => {
                const next = readNumber(event.target.value);
                if (next === null) return;
                if (isPattern) {
                  setForm((prev) => ({ ...prev, count: next }));
                } else {
                  setForm((prev) => ({ ...prev, steps: next }));
                }
              }}
            />
          </label>
        </div>
        <div className="feature-vectors">
          <VectorInput
            label={t("feature.translate")}
            values={form.translate}
            step={0.1}
            onChange={(axis, value) => updateVector("translate", axis, value)}
          />
          <VectorInput
            label={t("feature.rotate")}
            values={form.rotateDeg}
            step={5}
            onChange={(axis, value) => updateVector("rotateDeg", axis, value)}
          />
        </div>
      </>
    );
  }

  if (detail.op === "mirror") {
    return (
      <div className="feature-edit-row">
        {planeSelect}
        <label className="param-field">
          <span>{t("feature.keepOriginal")}</span>
          <input
            type="checkbox"
            checked={form.keepOriginal}
            onChange={(event) =>
              setForm((prev) => ({ ...prev, keepOriginal: event.target.checked }))
            }
          />
        </label>
      </div>
    );
  }

  return null;
}
