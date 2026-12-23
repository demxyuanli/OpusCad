import { defaultLocale, isLocale, type Locale } from "./i18n/locale";

export type ThemeId = "dark" | "midnight" | "light";
export type FontFamilyId = "system" | "segoe" | "inter" | "mono";

export type AppearanceSettings = {
  theme: ThemeId;
  accent: string | null;
  fontSize: number;
  fontFamily: FontFamilyId;
  locale: Locale;
};

export type ThemePreset = {
  id: ThemeId;
  label: string;
  description: string;
  swatches: [string, string, string];
  defaultAccent: string;
  defaultAccent2: string;
};

export type AccentPreset = {
  id: string;
  label: string;
  color: string;
};

export type FontFamilyPreset = {
  id: FontFamilyId;
  label: string;
  stack: string;
};

export const STORAGE_KEY = "opuscad.appearance.v1";
const LEGACY_STORAGE_KEY = "3dexplorer.appearance.v1";
export const BASE_FONT_SIZE = 13;
export const DEFAULT_FONT_SIZE = 14;
export const MIN_FONT_SIZE = 12;
export const MAX_FONT_SIZE = 18;

export const THEME_PRESETS: ThemePreset[] = [
  {
    id: "dark",
    label: "Dark",
    description: "Neutral charcoal surfaces with DeepSeek blue accents.",
    swatches: ["#151517", "#1b1b1c", "#5686fe"],
    defaultAccent: "#5686fe",
    defaultAccent2: "#7aaaff",
  },
  {
    id: "midnight",
    label: "Midnight",
    description: "Deep navy surfaces with bright indigo highlights.",
    swatches: ["#0b0f1a", "#101625", "#6d8bff"],
    defaultAccent: "#6d8bff",
    defaultAccent2: "#9ab0ff",
  },
  {
    id: "light",
    label: "Light",
    description: "Clean paper surfaces for daylight sessions.",
    swatches: ["#f9fafb", "#ffffff", "#4176e6"],
    defaultAccent: "#4176e6",
    defaultAccent2: "#7aaaff",
  },
];

export const ACCENT_PRESETS: AccentPreset[] = [
  { id: "deepseek", label: "DeepSeek", color: "#5686fe" },
  { id: "blue", label: "Blue", color: "#3b82f6" },
  { id: "indigo", label: "Indigo", color: "#6d7cff" },
  { id: "violet", label: "Violet", color: "#8b5cf6" },
  { id: "teal", label: "Teal", color: "#14b8a6" },
  { id: "green", label: "Green", color: "#22c55e" },
  { id: "amber", label: "Amber", color: "#f59e0b" },
  { id: "rose", label: "Rose", color: "#f25a5a" },
];

export const FONT_FAMILY_PRESETS: FontFamilyPreset[] = [
  {
    id: "system",
    label: "System UI",
    stack:
      '-apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", "Helvetica Neue", Helvetica, Arial, sans-serif',
  },
  {
    id: "segoe",
    label: "Segoe UI",
    stack: '"Segoe UI Variable Text", "Segoe UI", Tahoma, Geneva, Verdana, sans-serif',
  },
  {
    id: "inter",
    label: "Inter",
    stack: 'Inter, "Segoe UI", "PingFang SC", "Microsoft YaHei", system-ui, sans-serif',
  },
  {
    id: "mono",
    label: "Monospace",
    stack:
      '"Cascadia Code", "SF Mono", "JetBrains Mono", "Fira Code", Consolas, "Liberation Mono", Menlo, "Microsoft YaHei", monospace',
  },
];

export const FONT_SIZE_PRESETS = [
  { label: "S", size: 12 },
  { label: "M", size: 14 },
  { label: "L", size: 16 },
  { label: "XL", size: 18 },
];

export const DEFAULT_APPEARANCE: AppearanceSettings = {
  theme: "dark",
  accent: null,
  fontSize: DEFAULT_FONT_SIZE,
  fontFamily: "system",
  locale: defaultLocale(),
};

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

export function normalizeHex(input: string): string | null {
  const trimmed = input.trim();
  const match = /^#?([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/.exec(trimmed);
  if (!match) {
    return null;
  }
  let hex = match[1].toLowerCase();
  if (hex.length === 3) {
    hex = hex
      .split("")
      .map((character) => `${character}${character}`)
      .join("");
  }
  return `#${hex}`;
}

function hexToRgb(hex: string): [number, number, number] {
  const normalized = normalizeHex(hex) ?? "#5686fe";
  const value = Number.parseInt(normalized.slice(1), 16);
  return [(value >> 16) & 255, (value >> 8) & 255, value & 255];
}

function rgbToHex(red: number, green: number, blue: number): string {
  const toHex = (channel: number) => clamp(Math.round(channel), 0, 255).toString(16).padStart(2, "0");
  return `#${toHex(red)}${toHex(green)}${toHex(blue)}`;
}

function hexToHsl(hex: string): [number, number, number] {
  const [red, green, blue] = hexToRgb(hex).map((channel) => channel / 255);
  const max = Math.max(red, green, blue);
  const min = Math.min(red, green, blue);
  const lightness = (max + min) / 2;
  if (max === min) {
    return [0, 0, lightness];
  }
  const delta = max - min;
  const saturation = lightness > 0.5 ? delta / (2 - max - min) : delta / (max + min);
  let hue: number;
  if (max === red) {
    hue = (green - blue) / delta + (green < blue ? 6 : 0);
  } else if (max === green) {
    hue = (blue - red) / delta + 2;
  } else {
    hue = (red - green) / delta + 4;
  }
  return [hue * 60, saturation, lightness];
}

function hslToHex(hue: number, saturation: number, lightness: number): string {
  const h = ((hue % 360) + 360) % 360;
  const s = clamp(saturation, 0, 1);
  const l = clamp(lightness, 0, 1);
  const chroma = (1 - Math.abs(2 * l - 1)) * s;
  const segment = h / 60;
  const x = chroma * (1 - Math.abs((segment % 2) - 1));
  let red = 0;
  let green = 0;
  let blue = 0;
  if (segment < 1) {
    red = chroma;
    green = x;
  } else if (segment < 2) {
    red = x;
    green = chroma;
  } else if (segment < 3) {
    green = chroma;
    blue = x;
  } else if (segment < 4) {
    green = x;
    blue = chroma;
  } else if (segment < 5) {
    red = x;
    blue = chroma;
  } else {
    red = chroma;
    blue = x;
  }
  const match = l - chroma / 2;
  return rgbToHex((red + match) * 255, (green + match) * 255, (blue + match) * 255);
}

export function deriveAccentPair(accent: string): { accent: string; accent2: string } {
  const normalized = normalizeHex(accent) ?? "#5686fe";
  const [hue, saturation, lightness] = hexToHsl(normalized);
  const accent2 = hslToHex(hue + 34, Math.min(1, saturation + 0.05), Math.min(0.78, lightness + 0.08));
  return { accent: normalized, accent2 };
}

export function sanitizeAppearance(input: Partial<AppearanceSettings> | null | undefined): AppearanceSettings {
  const theme = THEME_PRESETS.some((item) => item.id === input?.theme)
    ? (input?.theme as ThemeId)
    : DEFAULT_APPEARANCE.theme;
  const fontSizeRaw = Number(input?.fontSize);
  const fontSize = Number.isFinite(fontSizeRaw)
    ? Math.round(clamp(fontSizeRaw, MIN_FONT_SIZE, MAX_FONT_SIZE))
    : DEFAULT_APPEARANCE.fontSize;
  const fontFamily = FONT_FAMILY_PRESETS.some((item) => item.id === input?.fontFamily)
    ? (input?.fontFamily as FontFamilyId)
    : DEFAULT_APPEARANCE.fontFamily;
  const accent = typeof input?.accent === "string" ? normalizeHex(input.accent) : null;
  const locale = isLocale(input?.locale) ? input.locale : DEFAULT_APPEARANCE.locale;
  return { theme, accent, fontSize, fontFamily, locale };
}

export function loadAppearance(): AppearanceSettings {
  if (typeof window === "undefined") {
    return DEFAULT_APPEARANCE;
  }
  try {
    const raw =
      window.localStorage.getItem(STORAGE_KEY) ??
      window.localStorage.getItem(LEGACY_STORAGE_KEY);
    if (!raw) {
      return DEFAULT_APPEARANCE;
    }
    return sanitizeAppearance(JSON.parse(raw) as Partial<AppearanceSettings>);
  } catch {
    return DEFAULT_APPEARANCE;
  }
}

export function saveAppearance(settings: AppearanceSettings): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(settings));
  } catch {
    // Storage may be unavailable in restricted webviews; appearance still applies for the session.
  }
}

export function themeDefaultAccent(theme: ThemeId): string {
  return THEME_PRESETS.find((item) => item.id === theme)?.defaultAccent ?? "#5686fe";
}

export function applyAppearance(settings: AppearanceSettings): void {
  const root = document.documentElement;
  const theme = THEME_PRESETS.find((item) => item.id === settings.theme) ?? THEME_PRESETS[0];
  const size = clamp(settings.fontSize, MIN_FONT_SIZE, MAX_FONT_SIZE);
  const family = FONT_FAMILY_PRESETS.find((item) => item.id === settings.fontFamily) ?? FONT_FAMILY_PRESETS[0];
  root.dataset.theme = theme.id;
  root.lang = settings.locale;
  root.style.setProperty("--font-scale", (size / BASE_FONT_SIZE).toFixed(4));
  root.style.setProperty("--font-ui", family.stack);
  const accent = settings.accent ? normalizeHex(settings.accent) : null;
  if (accent) {
    const pair = deriveAccentPair(accent);
    const [red, green, blue] = hexToRgb(pair.accent);
    const [red2, green2, blue2] = hexToRgb(pair.accent2);
    root.style.setProperty("--accent", pair.accent);
    root.style.setProperty("--accent-rgb", `${red}, ${green}, ${blue}`);
    root.style.setProperty("--accent-2", pair.accent2);
    root.style.setProperty("--accent-2-rgb", `${red2}, ${green2}, ${blue2}`);
  } else {
    root.style.removeProperty("--accent");
    root.style.removeProperty("--accent-rgb");
    root.style.removeProperty("--accent-2");
    root.style.removeProperty("--accent-2-rgb");
  }
}
