import { useCallback, useEffect, useState } from "react";

import {
  bindDocumentFeatureParameter,
  editDocumentFeature,
  unbindDocumentFeatureParameter,
} from "./api";
import {
  BOOLEAN_OPERATIONS,
  OPERAND_KINDS,
  buildFeatureEdit,
  defaultSpecDetail,
  initialFeatureForm,
  specFields,
  type FeatureEditForm,
} from "./featureEdit";
import { tr, useI18n } from "./i18n";
import { cadFieldLabel, cadModelLabel, verificationCheckLabel } from "./labels";
import type {
  CadSpecDetail,
  FeatureDetail,
  FeatureEditResponse,
  HistoryFeature,
  ParameterBinding,
  ParameterUpdateResponse,
  SketchConstraint,
} from "./types";

type FeatureEditorProps = {
  feature: HistoryFeature;
  bindings?: ParameterBinding[];
  onUpdated?: (response: ParameterUpdateResponse) => void;
  onError: (message: string) => void;
};

const AXES = ["X", "Y", "Z"] as const;

const BINDABLE_SCALARS = [
  "width",
  "depth",
  "height",
  "radius",
  "top_radius",
  "major_radius",
  "minor_radius",
  "hole_radius",
  "distance",
  "thickness",
  "ltx",
  "angle_deg",
] as const;

const VECTOR_BINDABLE = [
  "translate_x",
  "translate_y",
  "translate_z",
  "rotate_x",
  "rotate_y",
  "rotate_z",
] as const;

const EXTRA_BINDABLE = new Set<string>([
  ...VECTOR_BINDABLE,
  "count",
  "steps",
  "axis",
]);

function constraintParameters(constraints: SketchConstraint[] | undefined): string[] {
  if (!constraints) {
    return [];
  }
  return constraints.flatMap((constraint, index) =>
    constraint.kind === "length" ||
    constraint.kind === "distance" ||
    constraint.kind === "angle"
      ? [`constraint_${index + 1}_value`]
      : [],
  );
}

function bindableParameters(detail: FeatureDetail | null): string[] {
  if (!detail) {
    return [];
  }
  const specScalars = (spec: CadSpecDetail) =>
    specFields(spec.kind)
      .map((field) => field.key)
      .filter((key) => (BINDABLE_SCALARS as readonly string[]).includes(key));
  if (detail.op === "primitive") {
    return specScalars(detail.spec);
  }
  if (detail.op === "boolean") {
    return [...specScalars(detail.operand.spec), ...VECTOR_BINDABLE];
  }
  if (detail.op === "transform") {
    return [...VECTOR_BINDABLE];
  }
  if (detail.op === "fillet") {
    return ["radius"];
  }
  if (detail.op === "chamfer") {
    return ["distance"];
  }
  if (detail.op === "shell") {
    return ["thickness"];
  }
  if (detail.op === "wedge") {
    return ["ltx"];
  }
  if (detail.op === "extrude") {
    return [...constraintParameters(detail.constraints), "height"];
  }
  if (detail.op === "revolve") {
    return ["angle_deg", "axis", ...constraintParameters(detail.constraints)];
  }
  if (detail.op === "path_sweep") {
    return [...constraintParameters(detail.constraints)];
  }
  if (detail.op === "pattern") {
    return ["count", ...VECTOR_BINDABLE];
  }
  if (detail.op === "sweep") {
    return ["steps", ...VECTOR_BINDABLE];
  }
  return [];
}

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

function FeatureEditor({ feature, bindings = [], onUpdated, onError }: FeatureEditorProps) {
  const { t } = useI18n();
  const detail: FeatureDetail | null = feature.detail ?? null;
  const detailKey = detail ? JSON.stringify(detail) : "";
  const [form, setForm] = useState<FeatureEditForm>(() => initialFeatureForm(detail));
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<FeatureEditResponse | null>(null);
  const [failure, setFailure] = useState("");
  const [bindBusy, setBindBusy] = useState("");
  const [bindFailure, setBindFailure] = useState("");
  const [bindExpr, setBindExpr] = useState<Record<string, string>>({});

  useEffect(() => {
    setForm(initialFeatureForm(detail));
    setFailure("");
    // detailKey tracks structural changes from status polling without resetting on identical polls
  }, [detailKey]);

  const updateSpec = useCallback((key: string, value: number) => {
    setForm((prev) => ({
      ...prev,
      spec: { ...prev.spec, [key]: value } as CadSpecDetail,
    }));
  }, []);

  const updateEdgesText = useCallback((edgesText: string) => {
    setForm((prev) => ({ ...prev, edgesText }));
  }, []);

  const updateVector = useCallback(
    (field: "translate" | "rotateDeg", axis: number, value: number) => {
      setForm((prev) => {
        const source = prev[field];
        const next: [number, number, number] = [source[0], source[1], source[2]];
        next[axis] = value;
        return { ...prev, [field]: next };
      });
    },
    [],
  );

  const changeOperandKind = useCallback((nextKind: string) => {
    setForm((prev) => ({
      ...prev,
      operandKind: nextKind,
      spec: defaultSpecDetail(nextKind),
    }));
  }, []);

  const handleApply = useCallback(() => {
    if (!detail || !feature.editable) {
      return;
    }
    const edit = buildFeatureEdit(detail, form);
    setBusy(true);
    setFailure("");
    onError("");
    editDocumentFeature(feature.index, edit)
      .then((response) => setResult(response))
      .catch((error) => {
        setResult(null);
        setFailure(String(error));
      })
      .finally(() => setBusy(false));
  }, [detail, feature.editable, feature.index, form, onError]);

  const handleReset = useCallback(() => {
    setForm(initialFeatureForm(detail));
    setFailure("");
  }, [detail]);

  const runBinding = useCallback(
    (key: string, action: () => Promise<ParameterUpdateResponse>, onDone?: () => void) => {
      setBindBusy(key);
      setBindFailure("");
      action()
        .then((response) => {
          onUpdated?.(response);
          onDone?.();
        })
        .catch((error) => {
          setBindFailure(String(error));
        })
        .finally(() => setBindBusy(""));
    },
    [onUpdated],
  );

  const handleBind = useCallback(
    (param: string) => {
      const expr = (bindExpr[param] ?? "").trim();
      if (!expr) {
        setBindFailure(t("param.errorRequired"));
        return;
      }
      runBinding(
        `bind:${param}`,
        () => bindDocumentFeatureParameter(feature.index, param, expr),
        () => setBindExpr((prev) => ({ ...prev, [param]: "" })),
      );
    },
    [bindExpr, feature.index, runBinding, t],
  );

  const handleUnbind = useCallback(
    (param: string) => {
      runBinding(`unbind:${param}`, () =>
        unbindDocumentFeatureParameter(feature.index, param),
      );
    },
    [feature.index, runBinding],
  );

  if (!detail) {
    return <div className="empty-state">{t("feature.unavailable")}</div>;
  }

  const verificationFailed = failure.startsWith("geometry verification failed");
  const scalars = bindableParameters(detail);
  const specKind =
    detail.op === "primitive"
      ? detail.spec.kind
      : detail.op === "boolean"
        ? detail.operand.spec.kind
        : "";

  return (
    <div className="feature-editor">
      <div className="feature-editor-head">
        <div className="mini-title">
          {t("feature.editTitle", { index: feature.index })}{" "}
          <span className="feature-kind-tag">{detail.op}</span>
        </div>
        <div className="feature-editor-label">{feature.label}</div>
      </div>
      {detail.op === "import" ? (
        <div className="sandbox-empty">{t("feature.importReadonly")}</div>
      ) : (
        <>
          {detail.op === "primitive" ? (
            <SpecFields spec={form.spec} onChange={updateSpec} />
          ) : null}
          {detail.op === "boolean" ? (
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
          ) : null}
          {detail.op === "transform" ? (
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
          ) : null}
          {detail.op === "extrude" || detail.op === "revolve" || detail.op === "path_sweep" ? (
            <>
              <div className="feature-edit-row">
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
              <label className="param-field">
                <span>{t("feature.profile")}</span>
                <textarea
                  className="feature-profile-input"
                  rows={4}
                  value={form.profileText}
                  placeholder="0, 0; 2, 0; 2, 2; 0, 2"
                  onChange={(event) =>
                    setForm((prev) => ({ ...prev, profileText: event.target.value }))
                  }
                />
              </label>
              <label className="param-field">
                <span>{t("feature.holes")}</span>
                <textarea
                  className="feature-profile-input"
                  rows={3}
                  value={form.holesText}
                  placeholder="1, 1; 2, 1; 2, 2; 1, 2 | 3, 1; 4, 1; 4, 2; 3, 2"
                  onChange={(event) =>
                    setForm((prev) => ({ ...prev, holesText: event.target.value }))
                  }
                />
              </label>
              {detail.op === "path_sweep" ? (
                <label className="param-field">
                  <span>{t("feature.path")}</span>
                  <textarea
                    className="feature-profile-input"
                    rows={3}
                    value={form.pathText}
                    placeholder="0, 0; 4, 0"
                    onChange={(event) =>
                      setForm((prev) => ({ ...prev, pathText: event.target.value }))
                    }
                  />
                </label>
              ) : null}
              <label className="param-field">
                <span>{t("feature.constraints")}</span>
                <textarea
                  className="feature-profile-input"
                  rows={4}
                  value={form.constraintsText}
                  placeholder='[{"kind":"length","edge":0,"value":4}]'
                  onChange={(event) =>
                    setForm((prev) => ({ ...prev, constraintsText: event.target.value }))
                  }
                />
              </label>
            </>
          ) : null}
          {detail.op === "loft" ? (
            <>
              <div className="feature-edit-row">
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
              <label className="param-field">
                <span>{t("feature.sections")}</span>
                <textarea
                  className="feature-profile-input"
                  rows={8}
                  value={form.sectionsText}
                  placeholder='[{"offset":0,"profile":[[0,0],[2,0],[2,2],[0,2]]}]'
                  onChange={(event) =>
                    setForm((prev) => ({ ...prev, sectionsText: event.target.value }))
                  }
                />
              </label>
            </>
          ) : null}
          {detail.op === "fillet" ? (
            <div className="feature-edit-row">
              <label className="param-field">
                <span>{t("feature.radius")}</span>
                <input
                  type="number"
                  min={0.01}
                  step={0.05}
                  value={form.spec.radius}
                  onChange={(event) => {
                    const next = readNumber(event.target.value);
                    if (next !== null) {
                      updateSpec("radius", next);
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
                  onChange={(event) => updateEdgesText(event.target.value)}
                />
              </label>
            </div>
          ) : null}
          <div className="feature-edit-actions">
            <button
              type="button"
              className="sandbox-button primary"
              onClick={handleApply}
              disabled={busy}
            >
              {busy ? t("feature.applying") : t("feature.apply")}
            </button>
            <button
              type="button"
              className="sandbox-button"
              onClick={handleReset}
              disabled={busy}
            >
              {t("feature.reset")}
            </button>
            <span className="feature-edit-hint">{t("feature.applyHint")}</span>
          </div>
        </>
      )}
      {scalars.length > 0 ? (
        <div className="feature-bindings">
          <div className="mini-title">{t("param.featureBindings")}</div>
          {scalars.map((param) => {
            const binding = bindings.find(
              (item) => item.feature === feature.id && item.parameter === param,
            );
            const label = specKind && !EXTRA_BINDABLE.has(param)
              ? cadFieldLabel(specKind, param, param, t)
              : tr(t, `bind.param.${param}`, param);
            if (binding) {
              return (
                <div className="feature-binding-row" key={param}>
                  <span className="feature-binding-label">{label}</span>
                  <code className="doc-param-expr static">{binding.expression}</code>
                  <button
                    type="button"
                    className="sandbox-button"
                    onClick={() => handleUnbind(param)}
                    disabled={bindBusy !== ""}
                  >
                    {bindBusy === `unbind:${param}` ? t("param.saving") : t("param.unbind")}
                  </button>
                </div>
              );
            }
            return (
              <div className="feature-binding-row" key={param}>
                <span className="feature-binding-label">{label}</span>
                <input
                  type="text"
                  className="doc-param-expr"
                  value={bindExpr[param] ?? ""}
                  placeholder={t("param.expressionPlaceholder")}
                  aria-label={t("param.expressionAria")}
                  onChange={(event) =>
                    setBindExpr((prev) => ({ ...prev, [param]: event.target.value }))
                  }
                  onKeyDown={(event) => {
                    if (event.key === "Enter") {
                      handleBind(param);
                    }
                  }}
                />
                <button
                  type="button"
                  className="sandbox-button"
                  onClick={() => handleBind(param)}
                  disabled={bindBusy !== ""}
                >
                  {bindBusy === `bind:${param}` ? t("param.saving") : t("param.bind")}
                </button>
              </div>
            );
          })}
          {bindFailure ? <div className="inline-error">{bindFailure}</div> : null}
        </div>
      ) : null}
      {result ? (
        <div className="edit-verification pass">
          <div className="edit-verification-head">
            <span className="eval-badge pass">{t("feature.verificationPass")}</span>
            <span className="edit-verification-title">
              {t("feature.replayed", { index: result.edited_feature })}
            </span>
            <span className="edit-verification-shape">{result.shape}</span>
          </div>
          <div className="edit-checks">
            {result.verification.checks.map((check) => (
              <span
                key={check.name}
                className={`eval-chip ${check.passed ? "is-good" : "is-bad"}`}
                title={check.detail}
              >
                {verificationCheckLabel(check.name, t)}{" "}
                {check.passed ? t("feature.checkPass") : t("feature.checkFail")}
              </span>
            ))}
            <span className="eval-chip">
              {t("feature.volumeChip", { value: result.volume.toFixed(3) })}
            </span>
            <span className="eval-chip">
              {t("feature.areaChip", { value: result.surface_area.toFixed(3) })}
            </span>
            <span className="eval-chip">
              {t("feature.featuresChip", { count: result.history.features.length })}
            </span>
          </div>
        </div>
      ) : null}
      {failure ? (
        <div className="edit-verification fail">
          <div className="edit-verification-head">
            <span className="eval-badge fail">
              {verificationFailed ? t("feature.verificationFail") : t("feature.editFailed")}
            </span>
            <span className="edit-verification-title">
              {t("feature.unchanged", { index: feature.index })}
            </span>
          </div>
          <div className="inline-error">{failure}</div>
        </div>
      ) : null}
    </div>
  );
}

export default FeatureEditor;
