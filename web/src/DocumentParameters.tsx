import { useCallback, useMemo, useState } from "react";

import {
  removeDocumentParameter,
  setDocumentParameter,
  unbindDocumentFeatureParameter,
} from "./api";
import { useI18n } from "./i18n";
import type { DocumentHistory, ParameterUpdateResponse } from "./types";

type DocumentParametersProps = {
  history: DocumentHistory;
  onUpdated: (response: ParameterUpdateResponse) => void;
  onError: (message: string) => void;
};

function formatValue(value: number): string {
  return Number.isFinite(value) ? value.toFixed(3).replace(/\.?0+$/, "") : "0";
}

function DocumentParameters({ history, onUpdated, onError }: DocumentParametersProps) {
  const { t } = useI18n();
  const parameters = history.parameters ?? [];
  const bindings = history.bindings ?? [];
  const [name, setName] = useState("");
  const [expression, setExpression] = useState("");
  const [editing, setEditing] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState("");
  const [localError, setLocalError] = useState("");

  const featureLabel = useMemo(() => {
    const map = new Map<string, string>();
    for (const feature of history.features) {
      map.set(feature.id, `#${feature.index} ${feature.label}`);
    }
    return map;
  }, [history.features]);

  const run = useCallback(
    (key: string, action: () => Promise<ParameterUpdateResponse>, onSuccess?: () => void) => {
      setBusy(key);
      setLocalError("");
      onError("");
      action()
        .then((response) => {
          onUpdated(response);
          onSuccess?.();
        })
        .catch((error) => {
          const message = String(error);
          setLocalError(message);
          onError(message);
        })
        .finally(() => setBusy(""));
    },
    [onError, onUpdated],
  );

  const handleAdd = useCallback(() => {
    const trimmedName = name.trim();
    const trimmedExpr = expression.trim();
    if (!trimmedName || !trimmedExpr) {
      setLocalError(t("param.errorRequired"));
      return;
    }
    run(
      `add:${trimmedName}`,
      () => setDocumentParameter(trimmedName, trimmedExpr),
      () => {
        setName("");
        setExpression("");
        setEditing((prev) => {
          const next = { ...prev };
          delete next[trimmedName];
          return next;
        });
      },
    );
  }, [expression, name, run, t]);

  const handleApply = useCallback(
    (paramName: string) => {
      const raw = editing[paramName];
      const nextExpression = (raw ?? parameters.find((item) => item.name === paramName)?.expression ?? "").trim();
      if (!nextExpression) {
        setLocalError(t("param.errorRequired"));
        return;
      }
      run(
        `set:${paramName}`,
        () => setDocumentParameter(paramName, nextExpression),
        () =>
          setEditing((prev) => {
            const next = { ...prev };
            delete next[paramName];
            return next;
          }),
      );
    },
    [editing, parameters, run, t],
  );

  const handleRemove = useCallback(
    (paramName: string) => {
      run(
        `del:${paramName}`,
        () => removeDocumentParameter(paramName),
        () =>
          setEditing((prev) => {
            const next = { ...prev };
            delete next[paramName];
            return next;
          }),
      );
    },
    [run],
  );

  const handleUnbind = useCallback(
    (featureId: string, parameter: string) => {
      const feature = history.features.find((item) => item.id === featureId);
      if (!feature) {
        setLocalError(t("param.errorFeatureMissing", { feature: featureId }));
        return;
      }
      run(`unbind:${featureId}:${parameter}`, () =>
        unbindDocumentFeatureParameter(feature.index, parameter),
      );
    },
    [history.features, run, t],
  );

  return (
    <div className="doc-params">
      <div className="mini-title">
        {t("param.title")} <span className="count-pill">{parameters.length}</span>
      </div>
      <div className="doc-param-add">
        <input
          type="text"
          className="doc-param-name"
          value={name}
          placeholder={t("param.namePlaceholder")}
          aria-label={t("param.nameAria")}
          onChange={(event) => setName(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              handleAdd();
            }
          }}
        />
        <input
          type="text"
          className="doc-param-expr"
          value={expression}
          placeholder={t("param.expressionPlaceholder")}
          aria-label={t("param.expressionAria")}
          onChange={(event) => setExpression(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              handleAdd();
            }
          }}
        />
        <button
          type="button"
          className="sandbox-button primary"
          onClick={handleAdd}
          disabled={busy !== ""}
        >
          {busy === `add:${name.trim()}` ? t("param.saving") : t("param.add")}
        </button>
      </div>
      {parameters.length === 0 ? (
        <div className="sandbox-empty">{t("param.empty")}</div>
      ) : (
        <div className="doc-param-list">
          {parameters.map((param) => {
            const value = editing[param.name] ?? param.expression;
            const dirty = editing[param.name] !== undefined && editing[param.name] !== param.expression;
            return (
              <div className="doc-param-row" key={param.name}>
                <code className="doc-param-label">{param.name}</code>
                <input
                  type="text"
                  className="doc-param-expr"
                  value={value}
                  aria-label={t("param.expressionAria")}
                  onChange={(event) =>
                    setEditing((prev) => ({ ...prev, [param.name]: event.target.value }))
                  }
                  onKeyDown={(event) => {
                    if (event.key === "Enter") {
                      handleApply(param.name);
                    }
                  }}
                />
                <span className="doc-param-value">{formatValue(param.value)}</span>
                {dirty ? (
                  <button
                    type="button"
                    className="sandbox-button"
                    onClick={() => handleApply(param.name)}
                    disabled={busy !== ""}
                  >
                    {busy === `set:${param.name}` ? t("param.saving") : t("param.apply")}
                  </button>
                ) : null}
                <button
                  type="button"
                  className="sandbox-button danger"
                  onClick={() => handleRemove(param.name)}
                  disabled={busy !== ""}
                  title={t("param.deleteTitle", { name: param.name })}
                >
                  {t("param.delete")}
                </button>
              </div>
            );
          })}
        </div>
      )}
      {bindings.length > 0 ? (
        <>
          <div className="mini-title doc-param-bindings-title">
            {t("param.bindings")} <span className="count-pill">{bindings.length}</span>
          </div>
          <div className="doc-param-list">
            {bindings.map((binding) => (
              <div className="doc-param-row binding" key={`${binding.feature}:${binding.parameter}`}>
                <code className="doc-param-label">{binding.parameter}</code>
                <span className="doc-param-feature">
                  {featureLabel.get(binding.feature) ?? binding.feature}
                </span>
                <code className="doc-param-expr static">{binding.expression}</code>
                <button
                  type="button"
                  className="sandbox-button"
                  onClick={() => handleUnbind(binding.feature, binding.parameter)}
                  disabled={busy !== ""}
                >
                  {busy === `unbind:${binding.feature}:${binding.parameter}`
                    ? t("param.saving")
                    : t("param.unbind")}
                </button>
              </div>
            ))}
          </div>
        </>
      ) : null}
      {localError ? <div className="inline-error">{localError}</div> : null}
    </div>
  );
}

export default DocumentParameters;
