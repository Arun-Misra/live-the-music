/**
 * Material 3 colour-scheme builder — faithful port of
 * desktop/src/main/kotlin/com/lastwave/desktop/port/theme/Md3SchemeBuilder.kt
 *
 * The desktop app deliberately rebuilds its dark Material You scheme from a
 * single source hue in CSS-HSL space (mirroring the legacy app.js
 * `_applyMaterialYouScheme()` helper) instead of Android's HCT dynamic colour.
 * Keeping that algorithm identical is what preserves the visual relationships,
 * so this file is a literal translation and should not be "improved".
 */

export type ColorScheme = {
  primary: string;
  onPrimary: string;
  primaryContainer: string;
  onPrimaryContainer: string;

  secondary: string;
  onSecondary: string;
  secondaryContainer: string;
  onSecondaryContainer: string;

  tertiary: string;
  onTertiary: string;
  tertiaryContainer: string;
  onTertiaryContainer: string;

  error: string;
  onError: string;
  errorContainer: string;
  onErrorContainer: string;

  background: string;
  onBackground: string;
  surface: string;
  onSurface: string;
  surfaceContainerLowest: string;
  surfaceContainerLow: string;
  surfaceContainer: string;
  surfaceContainerHigh: string;
  surfaceContainerHighest: string;
  surfaceVariant: string;
  onSurfaceVariant: string;

  outline: string;
  outlineVariant: string;

  inverseSurface: string;
  inverseOnSurface: string;
  inversePrimary: string;
  scrim: string;
};

export type AccentMode = "lastwave" | "dynamic" | "monochrome" | "custom";

/** CSS-HSL percentages, identical to the app.js constants. */
const CHROMA_PRIMARY = 30;
const CHROMA_SECONDARY = 14;
const CHROMA_TERTIARY = 22;
const CHROMA_NEUTRAL = 4;
const CHROMA_NEUTRAL_VARIANT = 8;

/** Extracts just the hue (0-360) from a hex colour. */
export function hueOf(hex: string): number {
  const clean = hex.replace(/^#/, "");
  if (clean.length < 6) return 0;
  const rgb = Number.parseInt(clean.slice(0, 6), 16);
  if (Number.isNaN(rgb)) return 0;
  const r = ((rgb >> 16) & 0xff) / 255;
  const g = ((rgb >> 8) & 0xff) / 255;
  const b = (rgb & 0xff) / 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  if (max === min) return 0;
  const d = max - min;
  let h: number;
  if (max === r) h = (g - b) / d + (g < b ? 6 : 0);
  else if (max === g) h = (b - r) / d + 2;
  else h = (r - g) / d + 4;
  h /= 6;
  return ((Math.round(h * 360) % 360) + 360) % 360;
}

/**
 * HSL(h 0-360, s 0-100, l 0-100) -> `#rrggbb`.
 * Matches the browser's CSS `hsl()` conversion exactly.
 */
export function hsl(h: number, s: number, l: number): string {
  const hf = ((((h % 360) + 360) % 360) / 360);
  const sf = clamp(s, 0, 100) / 100;
  const lf = clamp(l, 0, 100) / 100;

  if (sf === 0) {
    const v = Math.round(lf * 255);
    return toHex(v, v, v);
  }

  const q = lf < 0.5 ? lf * (1 + sf) : lf + sf - lf * sf;
  const p = 2 * lf - q;

  const hueToRgb = (tIn: number): number => {
    let t = tIn;
    if (t < 0) t += 1;
    if (t > 1) t -= 1;
    if (t < 1 / 6) return p + (q - p) * 6 * t;
    if (t < 1 / 2) return q;
    if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6;
    return p;
  };

  return toHex(
    Math.round(hueToRgb(hf + 1 / 3) * 255),
    Math.round(hueToRgb(hf) * 255),
    Math.round(hueToRgb(hf - 1 / 3) * 255),
  );
}

function clamp(v: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, v));
}

function toHex(r: number, g: number, b: number): string {
  return `#${[r, g, b]
    .map((c) => clamp(c, 0, 255).toString(16).padStart(2, "0"))
    .join("")}`;
}

export function buildDarkScheme(seedHex: string, amoled: boolean): ColorScheme {
  const h = hueOf(seedHex);
  return build(h, h, (h + 60) % 360, h, amoled, false);
}

export function buildLightScheme(seedHex: string): ColorScheme {
  const h = hueOf(seedHex);
  return buildLight(h, h, (h + 60) % 360, h, false);
}

export function buildMonochromeDarkScheme(amoled: boolean): ColorScheme {
  return build(0, 0, 0, 0, amoled, true);
}

export function buildMonochromeLightScheme(): ColorScheme {
  return buildLight(0, 0, 0, 0, true);
}

/** LastWave Signature dark palette — Electric Lime on Deep Obsidian Teal. */
export function buildLastWaveDarkScheme(amoled: boolean): ColorScheme {
  const darkTeal = "#012226";
  const background = amoled ? "#000000" : "#01181b";
  const surface = amoled ? "#000000" : darkTeal;
  const surfaceLow = amoled ? "#000000" : "#011e22";
  const surfaceLowest = amoled ? "#000000" : "#001214";

  return {
    primary: "#c9fb00",
    onPrimary: darkTeal,
    primaryContainer: "#063e45",
    onPrimaryContainer: "#d6ff38",

    secondary: "#38e5b7",
    onSecondary: darkTeal,
    secondaryContainer: "#06474f",
    onSecondaryContainer: "#67f8d8",

    tertiary: "#a6ff38",
    onTertiary: "#1b3800",
    tertiaryContainer: "#0c464c",
    onTertiaryContainer: "#c9fb00",

    error: "#ffb4ab",
    onError: "#690005",
    errorContainer: "#93000a",
    onErrorContainer: "#ffdad6",

    background,
    onBackground: "#e4f8f8",
    surface,
    onSurface: "#e4f8f8",
    surfaceContainerLowest: surfaceLowest,
    surfaceContainerLow: surfaceLow,
    surfaceContainer: "#02272c",
    surfaceContainerHigh: "#04333a",
    surfaceContainerHighest: "#073f47",
    surfaceVariant: "#063b42",
    onSurfaceVariant: "#a1cace",

    outline: "#23656e",
    outlineVariant: "#0a444c",

    inverseSurface: "#e4f8f8",
    inverseOnSurface: darkTeal,
    inversePrimary: "#486300",
    scrim: "#000000",
  };
}

/** LastWave Signature light palette. */
export function buildLastWaveLightScheme(): ColorScheme {
  const darkTeal = "#012226";
  return {
    primary: "#486300",
    onPrimary: "#ffffff",
    primaryContainer: "#e0fe5b",
    onPrimaryContainer: darkTeal,

    secondary: "#014d56",
    onSecondary: "#ffffff",
    secondaryContainer: "#9ff2e2",
    onSecondaryContainer: darkTeal,

    tertiary: "#2c6855",
    onTertiary: "#ffffff",
    tertiaryContainer: "#b8f9a5",
    onTertiaryContainer: "#0e3800",

    error: "#ba1a1a",
    onError: "#ffffff",
    errorContainer: "#ffdad6",
    onErrorContainer: "#410002",

    background: "#f2fbf7",
    onBackground: darkTeal,
    surface: "#f2fbf7",
    onSurface: darkTeal,
    surfaceContainerLowest: "#ffffff",
    surfaceContainerLow: "#eaf6f2",
    surfaceContainer: "#e0f1ec",
    surfaceContainerHigh: "#d6eae5",
    surfaceContainerHighest: "#cce4de",
    surfaceVariant: "#d6ece8",
    onSurfaceVariant: "#1e464b",

    outline: "#5a8e89",
    outlineVariant: "#b0d5d0",

    inverseSurface: darkTeal,
    inverseOnSurface: "#e4f8f8",
    inversePrimary: "#c9fb00",
    scrim: "#000000",
  };
}

function build(
  primaryHue: number,
  secondaryHue: number,
  tertiaryHue: number,
  neutralHue: number,
  amoled: boolean,
  monochrome: boolean,
): ColorScheme {
  const cP = monochrome ? 0 : CHROMA_PRIMARY;
  const cS = monochrome ? 0 : CHROMA_SECONDARY;
  const cT = monochrome ? 0 : CHROMA_TERTIARY;
  const cN = monochrome ? 0 : CHROMA_NEUTRAL;
  const cNV = monochrome ? 0 : CHROMA_NEUTRAL_VARIANT;

  const bgL = amoled ? 0 : 6;
  const sc1L = amoled ? 4 : 11;
  const sc2L = amoled ? 8 : 16;
  const sc3L = amoled ? 12 : 20;

  const background = amoled ? "#000000" : hsl(neutralHue, cN, bgL);
  const surface = background;
  const surfaceLow = background;
  const surfaceLowest = amoled ? "#000000" : hsl(neutralHue, cN, Math.max(bgL - 2, 0));

  return {
    primary: hsl(primaryHue, cP, 82),
    onPrimary: hsl(primaryHue, cP, 16),
    primaryContainer: hsl(primaryHue, cP, amoled ? 24 : 30),
    onPrimaryContainer: hsl(primaryHue, Math.max(cP - 5, 0), 90),

    secondary: hsl(secondaryHue, cS, 80),
    onSecondary: hsl(secondaryHue, cS, 16),
    secondaryContainer: hsl(secondaryHue, cS, amoled ? 22 : 28),
    onSecondaryContainer: hsl(secondaryHue, Math.max(cS - 4, 0), 90),

    tertiary: hsl(tertiaryHue, cT, 80),
    onTertiary: hsl(tertiaryHue, cT, 16),
    tertiaryContainer: hsl(tertiaryHue, cT, amoled ? 22 : 28),
    onTertiaryContainer: hsl(tertiaryHue, Math.max(cT - 6, 0), 90),

    error: hsl(0, 45, 80),
    onError: hsl(0, 45, 16),
    errorContainer: hsl(0, 30, 25),
    onErrorContainer: hsl(0, 25, 88),

    background,
    onBackground: hsl(neutralHue, cNV, 90),
    surface,
    onSurface: hsl(neutralHue, cNV, 90),
    surfaceContainerLowest: surfaceLowest,
    surfaceContainerLow: surfaceLow,
    surfaceContainer: hsl(neutralHue, cN, sc1L),
    surfaceContainerHigh: hsl(neutralHue, cN, sc2L),
    surfaceContainerHighest: hsl(neutralHue, cN, sc3L),
    surfaceVariant: hsl(neutralHue, cNV, sc2L + 4),
    onSurfaceVariant: hsl(neutralHue, cNV, 80),

    outline: hsl(neutralHue, cNV, 60),
    outlineVariant: hsl(neutralHue, cNV, 28),

    inverseSurface: hsl(neutralHue, cNV, 90),
    inverseOnSurface: hsl(neutralHue, cNV, 20),
    inversePrimary: hsl(primaryHue, cP, 40),
    scrim: "#000000",
  };
}

function buildLight(
  primaryHue: number,
  secondaryHue: number,
  tertiaryHue: number,
  neutralHue: number,
  monochrome: boolean,
): ColorScheme {
  const cP = monochrome ? 0 : CHROMA_PRIMARY + 15;
  const cS = monochrome ? 0 : CHROMA_SECONDARY + 8;
  const cT = monochrome ? 0 : CHROMA_TERTIARY + 12;
  const cN = monochrome ? 0 : 4;
  const cNV = monochrome ? 0 : 6;

  return {
    primary: hsl(primaryHue, cP, 40),
    onPrimary: "#ffffff",
    primaryContainer: hsl(primaryHue, cP, 90),
    onPrimaryContainer: hsl(primaryHue, cP, 10),

    secondary: hsl(secondaryHue, cS, 40),
    onSecondary: "#ffffff",
    secondaryContainer: hsl(secondaryHue, cS, 90),
    onSecondaryContainer: hsl(secondaryHue, cS, 10),

    tertiary: hsl(tertiaryHue, cT, 40),
    onTertiary: "#ffffff",
    tertiaryContainer: hsl(tertiaryHue, cT, 90),
    onTertiaryContainer: hsl(tertiaryHue, cT, 10),

    error: hsl(0, 70, 40),
    onError: "#ffffff",
    errorContainer: hsl(0, 70, 90),
    onErrorContainer: hsl(0, 70, 12),

    background: hsl(neutralHue, cN, 98),
    onBackground: hsl(neutralHue, cNV, 10),
    surface: hsl(neutralHue, cN, 98),
    onSurface: hsl(neutralHue, cNV, 10),
    surfaceContainerLowest: "#ffffff",
    surfaceContainerLow: hsl(neutralHue, cN, 96),
    surfaceContainer: hsl(neutralHue, cN, 94),
    surfaceContainerHigh: hsl(neutralHue, cN, 92),
    surfaceContainerHighest: hsl(neutralHue, cN, 90),
    surfaceVariant: hsl(neutralHue, cNV, 90),
    onSurfaceVariant: hsl(neutralHue, cNV, 30),

    outline: hsl(neutralHue, cNV, 50),
    outlineVariant: hsl(neutralHue, cNV, 80),

    inverseSurface: hsl(neutralHue, cNV, 20),
    inverseOnSurface: hsl(neutralHue, cNV, 95),
    inversePrimary: hsl(primaryHue, cP, 80),
    scrim: "#000000",
  };
}

export function schemeFor(
  mode: AccentMode,
  dark: boolean,
  amoled: boolean,
  seedHex: string,
): ColorScheme {
  switch (mode) {
    case "lastwave":
      return dark ? buildLastWaveDarkScheme(amoled) : buildLastWaveLightScheme();
    case "monochrome":
      return dark ? buildMonochromeDarkScheme(amoled) : buildMonochromeLightScheme();
    case "dynamic":
    case "custom":
    default:
      return dark ? buildDarkScheme(seedHex, amoled) : buildLightScheme(seedHex);
  }
}

/** kebab-case CSS suffix for every scheme role, e.g. `surface-container-high`. */
export function roleToCssVar(role: keyof ColorScheme): string {
  return `--md-${role.replace(/[A-Z]/g, (m) => `-${m.toLowerCase()}`)}`;
}

/** Flatten a scheme into a CSS-variable record ready to spread on a style prop. */
export function schemeToCssVars(scheme: ColorScheme): Record<string, string> {
  const out: Record<string, string> = {};
  (Object.keys(scheme) as (keyof ColorScheme)[]).forEach((role) => {
    out[roleToCssVar(role)] = scheme[role];
  });
  return out;
}
