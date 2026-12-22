import en, { type MessageKey } from "./en";
import zhCN from "./zh-CN";

export const LOCALE_OPTIONS = [
  { id: "en", labelKey: "locale.en" },
  { id: "zh-CN", labelKey: "locale.zhCN" },
] as const;

export type Locale = (typeof LOCALE_OPTIONS)[number]["id"];
export type TranslateFn = (key: MessageKey, params?: Record<string, string | number>) => string;

export function isLocale(value: unknown): value is Locale {
  return typeof value === "string" && LOCALE_OPTIONS.some((option) => option.id === value);
}

export function defaultLocale(): Locale {
  return "en";
}

const enKeys = new Set<string>(Object.keys(en));

export function hasMessage(key: string): key is MessageKey {
  return enKeys.has(key);
}

export function createTranslator(locale: Locale): TranslateFn {
  const table: Record<MessageKey, string> = locale === "zh-CN" ? zhCN : en;
  return (key, params) => {
    let text: string = table[key] ?? en[key] ?? key;
    if (params) {
      for (const [name, value] of Object.entries(params)) {
        text = text.split(`{${name}}`).join(String(value));
      }
    }
    return text;
  };
}

export function tr(
  t: TranslateFn,
  key: string,
  fallback: string,
  params?: Record<string, string | number>,
): string {
  return hasMessage(key) ? t(key, params) : fallback;
}

export function localeLabel(locale: Locale, t: TranslateFn): string {
  const option = LOCALE_OPTIONS.find((item) => item.id === locale) ?? LOCALE_OPTIONS[0];
  return t(option.labelKey);
}
