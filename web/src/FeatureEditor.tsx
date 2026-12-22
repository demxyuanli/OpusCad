import { useCallback, useEffect, useState } from "react";

import { editDocumentFeature } from "./api";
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
} from "./types";

type FeatureEditorProps = {
  feature: HistoryFeature;
  onError: (message: string) => void;
};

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

function FeatureEditor({ feature, onError }: FeatureEditorProps) {
  const { t } = useI18n();
  const detail: FeatureDetail | null = feature.detail ?? null;
  const detailKey = detail ? JSON.stringify(detail) : "";
  const [form, setForm] = useState<FeatureEditForm>(() => initialFeatureForm(detail));
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<FeatureEditResponse | null>(null);
  const [failure, setFailure] = useState("");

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

  if (!detail) {
    return <div className="empty-state">{t("feature.unavailable")}</div>;
  }

  const verificationFailed = failure.startsWith("geometry verification failed");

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
