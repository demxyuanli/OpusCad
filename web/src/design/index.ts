import type { Locale } from "../i18n";
import en from "./content.en";
import zhCN from "./content.zh-CN";
import type { DesignDocumentContent } from "./types";

export function getDesignDocument(locale: Locale): DesignDocumentContent {
  return locale === "zh-CN" ? zhCN : en;
}

export type { DesignDocumentContent } from "./types";
