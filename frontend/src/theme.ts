import type { GlobalThemeOverrides } from "naive-ui";
import { MATERIAL_PALETTES, THEME_COLORS, type MaterialRoles, type ThemeColor } from "./material-data";

export { THEME_COLORS };
export type { ThemeColor };

export type ThemeStyle = "material" | "glass" | "fluent";

export const DEFAULT_THEME_STYLE: ThemeStyle = "material";
export const DEFAULT_THEME_COLOR: ThemeColor = "teal";

export interface ThemeTokens {
  bg: string;
  bgElevated: string;
  bgSunken: string;
  sidebar: string;
  popover: string;
  border: string;
  borderStrong: string;
  text: string;
  textMuted: string;
  textDim: string;
  primary: string;
  primaryRgb: string;
  primaryHover: string;
  primaryPressed: string;
  selection: string;
  hover: string;
  success: string;
  danger: string;
  errorHover: string;
  errorPressed: string;
  warning: string;
  shadow: string;
  radius: string;
  radiusSm: string;
  controlRadius: string;
  controlRadiusSm: string;
  blur: string;
  saturate: string;
  maskBlur: string;
  glassHighlight: string;
  glassSheen: string;
  ambientA: string;
  ambientB: string;
  ambientC: string;
}

export function isThemeColor(value: string): value is ThemeColor {
  return (THEME_COLORS as readonly string[]).includes(value);
}

export function normalizeThemeColor(value: string): ThemeColor {
  return isThemeColor(value) ? value : DEFAULT_THEME_COLOR;
}

export function normalizeThemeStyle(value: string): ThemeStyle {
  return value === "glass" || value === "fluent" ? value : DEFAULT_THEME_STYLE;
}

function hexToRgbTriplet(hex: string): string {
  const value = parseInt(hex.replace("#", ""), 16);
  return [(value >> 16) & 255, (value >> 8) & 255, value & 255].join(" ");
}

function mix(from: string, to: string, weight: number): string {
  const a = parseInt(from.replace("#", ""), 16);
  const b = parseInt(to.replace("#", ""), 16);
  const channels = [16, 8, 0].map((shift) => {
    const start = (a >> shift) & 255;
    const end = (b >> shift) & 255;
    return Math.round(start + (end - start) * weight);
  });
  return `#${channels.map((channel) => channel.toString(16).padStart(2, "0")).join("")}`;
}

function withAlpha(hex: string, alpha: number): string {
  const value = parseInt(hex.replace("#", ""), 16);
  return `rgba(${(value >> 16) & 255}, ${(value >> 8) & 255}, ${value & 255}, ${alpha})`;
}

function materialTokens(roles: MaterialRoles, dark: boolean): ThemeTokens {
  return {
    bg: roles.surface,
    bgElevated: dark ? roles.surfaceContainer : roles.surfaceLowest,
    bgSunken: dark ? roles.surfaceLowest : roles.surfaceContainer,
    sidebar: roles.surfaceLow,
    popover: dark ? roles.surfaceHigh : roles.surfaceLowest,
    border: roles.outlineVariant,
    borderStrong: roles.outline,
    text: roles.onSurface,
    textMuted: roles.onSurfaceVariant,
    textDim: roles.outline,
    primary: roles.primary,
    primaryRgb: hexToRgbTriplet(roles.primary),
    primaryHover: mix(roles.primary, "#ffffff", 0.12),
    primaryPressed: mix(roles.primary, "#000000", 0.12),
    selection: roles.secondaryContainer,
    hover: roles.surfaceHigh,
    success: roles.success,
    danger: roles.error,
    errorHover: mix(roles.error, "#ffffff", 0.12),
    errorPressed: mix(roles.error, "#000000", 0.12),
    warning: roles.warning,
    shadow: dark ? "0 12px 32px rgba(0, 0, 0, 0.4)" : "0 12px 32px rgba(0, 0, 0, 0.14)",
    radius: "11px",
    radiusSm: "7px",
    controlRadius: "7px",
    controlRadiusSm: "6px",
    blur: "0px",
    saturate: "100%",
    maskBlur: "0px",
    glassHighlight: "transparent",
    glassSheen: "transparent",
    ambientA: "transparent",
    ambientB: "transparent",
    ambientC: "transparent",
  };
}

function glassTokens(roles: MaterialRoles, dark: boolean): ThemeTokens {
  return {
    bg: roles.surface,
    bgElevated: dark ? "rgba(22, 25, 28, 0.56)" : "rgba(255, 255, 255, 0.58)",
    bgSunken: dark ? "rgba(255, 255, 255, 0.05)" : "rgba(255, 255, 255, 0.34)",
    sidebar: dark ? "rgba(16, 19, 21, 0.52)" : "rgba(255, 255, 255, 0.44)",
    popover: dark ? "rgba(30, 33, 37, 0.78)" : "rgba(255, 255, 255, 0.74)",
    border: dark ? "rgba(255, 255, 255, 0.14)" : "rgba(255, 255, 255, 0.65)",
    borderStrong: dark ? "rgba(255, 255, 255, 0.3)" : "rgba(0, 0, 0, 0.16)",
    text: roles.onSurface,
    textMuted: roles.onSurfaceVariant,
    textDim: roles.outline,
    primary: roles.primary,
    primaryRgb: hexToRgbTriplet(roles.primary),
    primaryHover: mix(roles.primary, "#ffffff", 0.12),
    primaryPressed: mix(roles.primary, "#000000", 0.12),
    selection: withAlpha(roles.primary, dark ? 0.24 : 0.16),
    hover: dark ? "rgba(255, 255, 255, 0.08)" : "rgba(255, 255, 255, 0.5)",
    success: roles.success,
    danger: roles.error,
    errorHover: mix(roles.error, "#ffffff", 0.12),
    errorPressed: mix(roles.error, "#000000", 0.12),
    warning: roles.warning,
    shadow: dark ? "0 18px 44px rgba(0, 0, 0, 0.45)" : "0 18px 44px rgba(23, 32, 38, 0.18)",
    radius: "20px",
    radiusSm: "13px",
    controlRadius: "12px",
    controlRadiusSm: "10px",
    blur: "22px",
    saturate: "165%",
    maskBlur: "9px",
    glassHighlight: dark ? "rgba(255, 255, 255, 0.16)" : "rgba(255, 255, 255, 0.85)",
    glassSheen: dark ? "rgba(255, 255, 255, 0.07)" : "rgba(255, 255, 255, 0.34)",
    ambientA: withAlpha(roles.primary, dark ? 0.32 : 0.26),
    ambientB: withAlpha(roles.tertiary, dark ? 0.24 : 0.19),
    ambientC: withAlpha(roles.secondary, dark ? 0.2 : 0.16),
  };
}

function fluentTokens(roles: MaterialRoles, dark: boolean): ThemeTokens {
  return {
    bg: mix(dark ? "#202020" : "#f3f3f3", roles.primary, dark ? 0.06 : 0.04),
    bgElevated: dark ? "rgba(43, 43, 43, 0.72)" : "rgba(255, 255, 255, 0.72)",
    bgSunken: dark ? "rgba(255, 255, 255, 0.045)" : "rgba(0, 0, 0, 0.035)",
    sidebar: dark ? "rgba(32, 32, 32, 0.6)" : "rgba(255, 255, 255, 0.5)",
    popover: dark ? "rgba(44, 44, 44, 0.85)" : "rgba(252, 252, 252, 0.85)",
    border: dark ? "rgba(255, 255, 255, 0.09)" : "rgba(0, 0, 0, 0.08)",
    borderStrong: dark ? "rgba(255, 255, 255, 0.25)" : "rgba(0, 0, 0, 0.22)",
    text: dark ? "#f5f5f5" : "#1a1a1a",
    textMuted: dark ? "#c7c7c7" : "#5b5b5b",
    textDim: dark ? "#9a9a9a" : "#767676",
    primary: roles.primary,
    primaryRgb: hexToRgbTriplet(roles.primary),
    primaryHover: mix(roles.primary, "#ffffff", 0.1),
    primaryPressed: mix(roles.primary, "#000000", 0.12),
    selection: withAlpha(roles.primary, dark ? 0.24 : 0.14),
    hover: dark ? "rgba(255, 255, 255, 0.06)" : "rgba(0, 0, 0, 0.045)",
    success: roles.success,
    danger: roles.error,
    errorHover: mix(roles.error, "#ffffff", 0.1),
    errorPressed: mix(roles.error, "#000000", 0.12),
    warning: roles.warning,
    shadow: dark ? "0 4px 16px rgba(0, 0, 0, 0.35)" : "0 2px 8px rgba(0, 0, 0, 0.08)",
    radius: "8px",
    radiusSm: "6px",
    controlRadius: "5px",
    controlRadiusSm: "4px",
    blur: "30px",
    saturate: "125%",
    maskBlur: "4px",
    glassHighlight: dark ? "rgba(255, 255, 255, 0.07)" : "rgba(255, 255, 255, 0.7)",
    glassSheen: dark ? "rgba(255, 255, 255, 0.045)" : "rgba(255, 255, 255, 0.25)",
    ambientA: withAlpha(roles.primary, dark ? 0.1 : 0.07),
    ambientB: withAlpha(roles.tertiary, dark ? 0.07 : 0.05),
    ambientC: withAlpha(roles.secondary, dark ? 0.05 : 0.035),
  };
}

export function resolveTokens(style: string, color: string, dark: boolean): ThemeTokens {
  const palette = MATERIAL_PALETTES[normalizeThemeColor(color)];
  const roles = dark ? palette.dark : palette.light;
  const safeStyle = normalizeThemeStyle(style);
  if (safeStyle === "glass") return glassTokens(roles, dark);
  if (safeStyle === "fluent") return fluentTokens(roles, dark);
  return materialTokens(roles, dark);
}

function cssName(key: string): string {
  return `--yy-${key.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}`;
}

export function applyTokens(tokens: ThemeTokens) {
  const root = document.documentElement;
  for (const [key, value] of Object.entries(tokens)) {
    root.style.setProperty(cssName(key), value);
  }
}

/** Reads the pre-paint token cache; falls back to the default theme. */
export function readCachedTokens(dark: boolean): ThemeTokens {
  const fallback = resolveTokens(DEFAULT_THEME_STYLE, DEFAULT_THEME_COLOR, dark);
  try {
    const cached = JSON.parse(localStorage.getItem("yy-material-tokens") || "null");
    const tokens = cached?.[dark ? "dark" : "light"];
    if (tokens && typeof tokens === "object") return { ...fallback, ...tokens };
  } catch {
    // Corrupt or unavailable storage falls back to the default theme.
  }
  return fallback;
}

/** Mirrors the inline tokens into localStorage so index.html can paint them before Vue mounts. */
export function cacheTokens(style: string, color: string) {
  try {
    const safeStyle = normalizeThemeStyle(style);
    const palette = MATERIAL_PALETTES[normalizeThemeColor(color)];
    localStorage.setItem(
      "yy-material-tokens",
      JSON.stringify({
        style: safeStyle,
        color: palette.seed,
        light: resolveTokens(safeStyle, color, false),
        dark: resolveTokens(safeStyle, color, true),
      }),
    );
  } catch {
    // Private mode may reject localStorage; the inline tokens already applied this session.
  }
}

export function naiveOverrides(tokens: ThemeTokens): GlobalThemeOverrides {
  return {
    common: {
      fontFamily: "var(--yy-font)",
      fontFamilyMono: "var(--yy-mono)",
      primaryColor: tokens.primary,
      primaryColorHover: tokens.primaryHover,
      primaryColorPressed: tokens.primaryPressed,
      primaryColorSuppl: tokens.primary,
      successColor: tokens.success,
      warningColor: tokens.warning,
      errorColor: tokens.danger,
      errorColorHover: tokens.errorHover,
      errorColorPressed: tokens.errorPressed,
      textColor1: tokens.text,
      textColor2: tokens.textMuted,
      textColor3: tokens.textDim,
      borderColor: tokens.borderStrong,
      dividerColor: tokens.border,
      bodyColor: tokens.bg,
      cardColor: tokens.bgElevated,
      modalColor: tokens.bgElevated,
      popoverColor: tokens.popover,
      hoverColor: tokens.hover,
      borderRadius: tokens.controlRadius,
      borderRadiusSmall: tokens.controlRadiusSm,
      boxShadow2: tokens.shadow,
    },
  };
}