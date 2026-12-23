import { useCallback, useEffect, useState } from "react";

import {
  bindDocumentFeatureParameter,
  editDocumentFeature,
  previewDocumentFeature,
  unbindDocumentFeatureParameter,
} from "./api";
import {
  buildFeatureEdit,
  initialFeatureForm,
  specFields,
  validateFeatureEdit,
  type FeatureEditForm,
} from "./featureEdit";
import FeatureOperationFields from "./FeatureOperationFields";
import { tr, useI18n } from "./i18n";
import { cadFieldLabel, verificationCheckLabel } from "./labels";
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
  onUpdated?: (response: FeatureEditResponse | ParameterUpdateResponse) => void;
  onError: (message: string) => void;
};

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
    return ["width", "depth", "height", "ltx"];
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

function EditResultCard({
  response,
  preview,
}: {
  response: FeatureEditResponse;
  preview: boolean;
}) {
  const { t } = useI18n();
  const passed = response.verification.passed;
  return (
    <div className={`edit-verification ${passed ? "pass" : "fail"}`}>
      <div className="edit-verification-head">
        <span className={`eval-badge ${passed ? "pass" : "fail"}`}>
          {preview
            ? passed
              ? t("feature.previewPass")
              : t("feature.verificationFail")
            : passed
              ? t("feature.verificationPass")
              : t("feature.verificationFail")}
        </span>
        <span className="edit-verification-title">
          {preview
            ? t("feature.previewTitle", { index: response.edited_feature })
            : t("feature.replayed", { index: response.edited_feature })}
        </span>
        <span className="edit-verification-shape">{response.shape}</span>
      </div>
      <div className="edit-checks">
        {response.verification.checks.map((check) => (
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
          {t("feature.volumeChip", { value: response.volume.toFixed(3) })}
        </span>
        <span className="eval-chip">
          {t("feature.areaChip", { value: response.surface_area.toFixed(3) })}
        </span>
        <span className="eval-chip">
          {t("feature.featuresChip", { count: response.history.features.length })}
        </span>
      </div>
      {preview ? <div className="feature-edit-hint">{t("feature.previewHint")}</div> : null}
    </div>
  );
}

function FeatureEditor({ feature, bindings = [], onUpdated, onError }: FeatureEditorProps) {
  const { t } = useI18n();
  const detail: FeatureDetail | null = feature.detail ?? null;
  const detailKey = detail ? JSON.stringify(detail) : "";
  const currentName = feature.name ?? "";
  const [form, setForm] = useState<FeatureEditForm>(() => ({
    ...initialFeatureForm(detail),
    name: currentName,
  }));
  const [busyMode, setBusyMode] = useState<"" | "preview" | "apply">("");
  const [result, setResult] = useState<FeatureEditResponse | null>(null);
  const [preview, setPreview] = useState<FeatureEditResponse | null>(null);
  const [failure, setFailure] = useState("");
  const [failureMode, setFailureMode] = useState<"" | "preview" | "apply" | "validation">("");
  const [bindBusy, setBindBusy] = useState("");
  const [bindFailure, setBindFailure] = useState("");
  const [bindExpr, setBindExpr] = useState<Record<string, string>>({});

  useEffect(() => {
    setForm({ ...initialFeatureForm(detail), name: currentName });
    setFailure("");
    setFailureMode("");
    setResult(null);
    setPreview(null);
    // detailKey/currentName track structural changes from polling without resetting on identical polls
  }, [detailKey, currentName]);

  useEffect(() => {
    setPreview(null);
    setResult(null);
    setFailure("");
    setFailureMode("");
  }, [form]);

  const buildEdit = useCallback(() => {
    if (!detail || !feature.editable) {
      return null;
    }
    const invalid = validateFeatureEdit(detail, form);
    if (invalid) {
      setResult(null);
      setPreview(null);
      setFailureMode("validation");
      setFailure(invalid);
      return null;
    }
    try {
      return buildFeatureEdit(detail, form);
    } catch (error) {
      setResult(null);
      setPreview(null);
      setFailureMode("validation");
      setFailure(error instanceof Error ? error.message : String(error));
      return null;
    }
  }, [detail, feature.editable, form]);

  const handlePreview = useCallback(() => {
    const edit = buildEdit();
    if (!edit) {
      return;
    }
    setBusyMode("preview");
    setFailure("");
    setFailureMode("");
    onError("");
    setResult(null);
    previewDocumentFeature(feature.index, edit)
      .then((response) => {
        setPreview(response);
      })
      .catch((error) => {
        setPreview(null);
        setFailureMode("preview");
        setFailure(String(error));
      })
      .finally(() => setBusyMode(""));
  }, [buildEdit, feature.index, onError]);

  const handleApply = useCallback(() => {
    const edit = buildEdit();
    if (!edit) {
      return;
    }
    setBusyMode("apply");
    setFailure("");
    setFailureMode("");
    onError("");
    setPreview(null);
    editDocumentFeature(feature.index, edit)
      .then((response) => {
        setResult(response);
        onUpdated?.(response);
      })
      .catch((error) => {
        setResult(null);
        setFailureMode("apply");
        setFailure(String(error));
      })
      .finally(() => setBusyMode(""));
  }, [buildEdit, feature.index, onError, onUpdated]);

  const handleReset = useCallback(() => {
    setForm({ ...initialFeatureForm(detail), name: currentName });
    setFailure("");
    setFailureMode("");
    setResult(null);
    setPreview(null);
  }, [currentName, detail]);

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

  const busy = busyMode !== "";
  const verificationFailed = failure.startsWith("geometry verification failed");
  const scalars = bindableParameters(detail);
  const specKind =
    detail.op === "primitive"
      ? detail.spec.kind
      : detail.op === "boolean"
        ? detail.operand.spec.kind
        : detail.op === "wedge"
          ? "wedge"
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
          <label className="param-field feature-name-field">
            <span>{t("feature.name")}</span>
            <input
              type="text"
              value={form.name}
              placeholder={currentName || feature.label}
              aria-label={t("feature.nameAria")}
              onChange={(event) =>
                setForm((prev) => ({ ...prev, name: event.target.value }))
              }
            />
          </label>
          <FeatureOperationFields detail={detail} form={form} setForm={setForm} />
          <div className="feature-edit-actions">
            <button
              type="button"
              className="sandbox-button"
              onClick={handlePreview}
              disabled={busy}
            >
              {busyMode === "preview" ? t("feature.previewing") : t("feature.preview")}
            </button>
            <button
              type="button"
              className="sandbox-button primary"
              onClick={handleApply}
              disabled={busy}
            >
              {busyMode === "apply" ? t("feature.applying") : t("feature.apply")}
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
      {preview ? <EditResultCard response={preview} preview /> : null}
      {result ? <EditResultCard response={result} preview={false} /> : null}
      {failure ? (
        <div className="edit-verification fail">
          <div className="edit-verification-head">
            <span className="eval-badge fail">
              {failureMode === "preview"
                ? t("feature.previewFail")
                : verificationFailed
                  ? t("feature.verificationFail")
                  : t("feature.editFailed")}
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
