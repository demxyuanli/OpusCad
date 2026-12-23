import { useCallback, useEffect, useRef, useState } from "react";

import { setCadShape } from "./api";
import {
  CAD_MODELS,
  createParamTable,
  paramsFromStatus,
  toSpecInput,
  type CadParams,
} from "./cad";
import DocumentParameters from "./DocumentParameters";
import FeatureEditor from "./FeatureEditor";
import InlineConfirmBar from "./InlineConfirmBar";
import { useI18n } from "./i18n";
import { cadFieldLabel, cadModelLabel } from "./labels";
import type { DocumentHistory, ViewportStatus } from "./types";

type ParametersPanelProps = {
  status: ViewportStatus;
  onError: (message: string) => void;
};

function ParametersPanel({ status, onError }: ParametersPanelProps) {
  const { t } = useI18n();
  const cad = status.cad;
  const [overrideHistory, setOverrideHistory] = useState<DocumentHistory | null>(null);
  const history = overrideHistory ?? status.history;
  const features = history.features;
  const [kind, setKind] = useState("box");
  const [table, setTable] = useState<Record<string, CadParams>>(createParamTable);
  const [busy, setBusy] = useState(false);
  const [pendingReplace, setPendingReplace] = useState<{
    targetKind: string;
    params: CadParams;
  } | null>(null);
  const timerRef = useRef<number | null>(null);
  const lastShapeRef = useRef("");
  const [selectedIndex, setSelectedIndex] = useState<number | null>(null);

  useEffect(() => {
    if (!overrideHistory) {
      return;
    }
    // The 300ms poll is read-only and can carry a response that was in flight
    // before the mutation committed. Only drop the optimistic history once the
    // server poll has caught up to it; a stale poll must not overwrite it.
    if (JSON.stringify(status.history) === JSON.stringify(overrideHistory)) {
      setOverrideHistory(null);
    }
  }, [status.history, overrideHistory]);

  useEffect(() => {
    if (!overrideHistory) {
      return;
    }
    // Safety bound: polls arrive every ~300ms, so after 2s the server state is
    // certainly current. Re-sync even if the two histories never compare equal.
    const timer = window.setTimeout(() => setOverrideHistory(null), 2000);
    return () => window.clearTimeout(timer);
  }, [overrideHistory]);

  useEffect(() => {
    if (!cad.active || !cad.kind) {
      return;
    }
    if (lastShapeRef.current === cad.shape) {
      return;
    }
    lastShapeRef.current = cad.shape;
    const activeKind = cad.kind;
    setKind(activeKind);
    setTable((prev) => ({ ...prev, [activeKind]: paramsFromStatus(cad) }));
  }, [cad]);

  useEffect(() => {
    if (selectedIndex === null) {
      return;
    }
    if (!features.some((feature) => feature.index === selectedIndex)) {
      setSelectedIndex(null);
    }
  }, [features, selectedIndex]);

  useEffect(
    () => () => {
      if (timerRef.current !== null) {
        window.clearTimeout(timerRef.current);
      }
    },
    [],
  );

  const apply = useCallback(
    (targetKind: string, params: CadParams, force = false) => {
      const destructive =
        cad.active && (cad.kind !== targetKind || features.length > 1);
      if (destructive && !force) {
        setPendingReplace({ targetKind, params });
        return;
      }
      setPendingReplace(null);
      setBusy(true);
      setCadShape(toSpecInput(targetKind, params))
        .then(() => onError(""))
        .catch((error) => {
          onError(String(error));
          console.error("set_cad_shape failed", error);
        })
        .finally(() => setBusy(false));
    },
    [cad.active, cad.kind, features.length, onError],
  );

  const cancelReplace = useCallback(() => {
    setPendingReplace(null);
    if (cad.active && cad.kind) {
      setKind(cad.kind);
    }
  }, [cad.active, cad.kind]);

  const confirmReplace = useCallback(() => {
    if (!pendingReplace) {
      return;
    }
    const next = pendingReplace;
    setPendingReplace(null);
    apply(next.targetKind, next.params, true);
  }, [apply, pendingReplace]);

  const selectModel = useCallback(
    (modelId: string) => {
      setSelectedIndex(null);
      setKind(modelId);
      if (timerRef.current !== null) {
        window.clearTimeout(timerRef.current);
        timerRef.current = null;
      }
      apply(modelId, table[modelId]);
    },
    [apply, table],
  );

  const selectFeature = useCallback((index: number) => {
    if (timerRef.current !== null) {
      window.clearTimeout(timerRef.current);
      timerRef.current = null;
    }
    setSelectedIndex(index);
  }, []);

  const updateParam = useCallback(
    (modelId: string, key: keyof CadParams, value: number) => {
      if (!Number.isFinite(value)) {
        return;
      }
      const nextParams: CadParams = { ...table[modelId], [key]: value };
      setTable((prev) => ({ ...prev, [modelId]: nextParams }));
      if (timerRef.current !== null) {
        window.clearTimeout(timerRef.current);
      }
      timerRef.current = window.setTimeout(() => {
        timerRef.current = null;
        apply(modelId, nextParams);
      }, 180);
    },
    [apply, table],
  );

  const selectedFeature =
    selectedIndex === null
      ? null
      : features.find((feature) => feature.index === selectedIndex) ?? null;
  const activeModel = CAD_MODELS.find((item) => item.id === kind) ?? CAD_MODELS[0];
  const params = table[kind];
  const isLive = cad.active && cad.kind === kind;

  return (
    <div className="params-panel">
      <div className="params-left">
        <div className="mini-title">
          {t("params.featureTree")} <span className="count-pill">{features.length}</span>
        </div>
        {features.length === 0 ? (
          <div className="sandbox-empty">{t("params.noHistory")}</div>
        ) : (
          <div className="feature-tree">
            {features.map((feature) => (
              <button
                key={feature.index}
                type="button"
                className={`feature-tree-row ${selectedIndex === feature.index ? "active" : ""}`}
                onClick={() => selectFeature(feature.index)}
                title={feature.label}
              >
                <span className="feature-tree-index">{feature.index}</span>
                <span className="feature-tree-body">
                  <span className="feature-tree-label">{feature.label}</span>
                  <span className="feature-tree-sub">
                    <span className="feature-tree-kind">{feature.kind}</span>
                    <span
                      className={`feature-tree-state ${
                        feature.editable ? "editable" : "locked"
                      }`}
                    >
                      {feature.editable ? t("params.editable") : t("params.locked")}
                    </span>
                  </span>
                </span>
              </button>
            ))}
          </div>
        )}
        <div className="params-divider" />
        <div className="mini-title">{t("params.kernelPrimitives")}</div>
        <div className="params-models">
          {CAD_MODELS.map((model) => (
            <button
              key={model.id}
              type="button"
              className={`model-chip ${selectedFeature ? "" : kind === model.id ? "active" : ""}`}
              onClick={() => selectModel(model.id)}
              title={model.source}
            >
              {cadModelLabel(model.id, model.title, t)}
            </button>
          ))}
        </div>
        <div className="params-meta">
          {selectedFeature
            ? t("params.selectPrimitive")
            : `${activeModel.source}${busy ? ` / ${t("params.rebuilding")}` : ""}${
                isLive ? ` / ${t("params.live")}` : ""
              }`}
        </div>
      </div>
      <div className="params-right">
        {pendingReplace ? (
          <InlineConfirmBar
            className="params-replace-confirm"
            title={t("params.replaceConfirmTitle")}
            message={t("params.replaceConfirmMessage", {
              kind: cadModelLabel(
                pendingReplace.targetKind,
                activeModel.title,
                t,
              ),
            })}
            cancelLabel={t("confirm.cancel")}
            confirmLabel={t("params.replaceConfirmAction")}
            disabled={busy}
            onCancel={cancelReplace}
            onConfirm={confirmReplace}
          />
        ) : null}
        <DocumentParameters
          history={history}
          onUpdated={(response) => setOverrideHistory(response.history)}
          onError={onError}
        />
        <div className="params-divider" />
        {selectedFeature ? (
          <FeatureEditor
            key={selectedFeature.index}
            feature={selectedFeature}
            bindings={history.bindings ?? []}
            onUpdated={(response) => setOverrideHistory(response.history)}
            onError={onError}
          />
        ) : (
          <>
            <div className="mini-title">{t("params.newPrimitive")}</div>
            <div className="params-fields">
              {activeModel.fields.map((field) => (
                <label key={field.key} className="param-field">
                  <span>{cadFieldLabel(activeModel.id, field.key, field.label, t)}</span>
                  <input
                    type="number"
                    min={field.min}
                    max={field.max}
                    step={field.step}
                    value={params[field.key]}
                    onChange={(event) => updateParam(kind, field.key, Number(event.target.value))}
                  />
                </label>
              ))}
            </div>
            {cad.error ? <div className="inline-error">{cad.error}</div> : null}
          </>
        )}
      </div>
    </div>
  );
}

export default ParametersPanel;
