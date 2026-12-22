import { tr, type TranslateFn } from "./i18n";

const OPENAI_PREFIX = "openai-compatible / ";

export function plannerLabel(raw: string, t: TranslateFn): string {
  const value = raw.trim();
  if (!value || value === "not configured") {
    return t("provider.notConfigured");
  }
  if (value === "local deterministic fallback") {
    return t("provider.localPlanner");
  }
  if (value.startsWith(OPENAI_PREFIX)) {
    return t("provider.openaiLabel", { model: value.slice(OPENAI_PREFIX.length) });
  }
  return raw;
}

export function runtimeValueLabel(raw: string, t: TranslateFn): string {
  switch (raw.trim()) {
    case "in-memory":
      return t("runtime.inMemory");
    case "in-process builtin tools":
      return t("runtime.inProcessTools");
    case "in-process kernel + sandboxed file exchange (approval)":
      return t("runtime.sandboxedExchange");
    default:
      return raw;
  }
}

export function displayModeLabel(id: string, t: TranslateFn): string {
  return tr(t, `displayMode.${id}`, id);
}

export function verificationCheckLabel(name: string, t: TranslateFn): string {
  return tr(t, `check.${name}`, name);
}

export function sceneTitleLabel(sceneId: string, fallback: string, t: TranslateFn): string {
  return tr(t, `scene.${sceneId}.title`, fallback);
}

export function cadFieldLabel(
  kind: string,
  fieldKey: string,
  fallback: string,
  t: TranslateFn,
): string {
  return tr(t, `cad.field.${kind}.${fieldKey}`, "") || tr(t, `cad.field.${fieldKey}`, fallback);
}

export function cadModelLabel(modelId: string, fallback: string, t: TranslateFn): string {
  return tr(t, `cad.model.${modelId}`, fallback);
}

export function toolDescriptionLabel(name: string, fallback: string, t: TranslateFn): string {
  return tr(t, `tool.desc.${name}`, fallback);
}

export function toolApprovalLabel(approval: string, t: TranslateFn): string {
  return tr(t, `tool.approval.${approval}`, approval);
}
