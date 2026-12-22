import { createContext, useContext, useMemo } from "react";
import type { ReactNode } from "react";

import { createTranslator, defaultLocale, type Locale, type TranslateFn } from "./locale";

export type I18nValue = {
  locale: Locale;
  t: TranslateFn;
};

const fallbackValue: I18nValue = {
  locale: defaultLocale(),
  t: createTranslator(defaultLocale()),
};

const I18nContext = createContext<I18nValue>(fallbackValue);

type I18nProviderProps = {
  locale: Locale;
  children: ReactNode;
};

export function I18nProvider({ locale, children }: I18nProviderProps) {
  const value = useMemo<I18nValue>(() => ({ locale, t: createTranslator(locale) }), [locale]);
  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useI18n(): I18nValue {
  return useContext(I18nContext);
}
