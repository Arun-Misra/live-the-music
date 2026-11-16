import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import {
  schemeFor,
  schemeToCssVars,
  type AccentMode,
  type ColorScheme,
} from "./scheme";

export type ThemeMode = "system" | "dark" | "light";

export type ThemeSettings = {
  themeMode: ThemeMode;
  amoled: boolean;
  accentMode: AccentMode;
  accentHex: string;
  /** Seed the whole scheme from the current artwork palette (DYNAMIC only). */
  dynamicNowPlayingTheme: boolean;
  liquidGlassEnabled: boolean;
  useCustomFont: boolean;
  md3NavBar: boolean;
};

export const defaultThemeSettings: ThemeSettings = {
  themeMode: "dark",
  amoled: false,
  accentMode: "lastwave",
  accentHex: "#C9FB00",
  dynamicNowPlayingTheme: false,
  liquidGlassEnabled: true,
  useCustomFont: true,
  md3NavBar: false,
};

type ThemeContextValue = {
  settings: ThemeSettings;
  theme: ThemeSettings;
  dark: boolean;
  scheme: ColorScheme;
  /** Seed actually in effect, after the artwork-palette override. */
  effectiveSeed: string;
  /** Palette sampled from the current cover, if any. */
  coverPalette: CoverPalette | null;
  setCoverPalette: (palette: CoverPalette | null) => void;
  update: (patch: Partial<ThemeSettings>) => void;
  reset: () => void;
};

export type CoverPalette = {
  accentHex: string;
  dominantHex: string;
  darkHex: string;
  lightHex: string;
};

const STORAGE_KEY = "lastwave.theme.v1";

const ThemeContext = createContext<ThemeContextValue | null>(null);

function readStored(): ThemeSettings {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return defaultThemeSettings;
    const parsed = JSON.parse(raw) as Partial<ThemeSettings>;
    if (parsed.accentMode && !["lastwave", "dynamic", "monochrome", "custom"].includes(parsed.accentMode)) {
      parsed.accentMode = defaultThemeSettings.accentMode;
    }
    if (parsed.themeMode && !["system", "dark", "light"].includes(parsed.themeMode)) {
      parsed.themeMode = defaultThemeSettings.themeMode;
    }
    return { ...defaultThemeSettings, ...parsed };
  } catch {
    return defaultThemeSettings;
  }
}

function prefersDark(): boolean {
  if (typeof window === "undefined" || !window.matchMedia) return true;
  return window.matchMedia("(prefers-color-scheme: dark)").matches;
}

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [settings, setSettings] = useState<ThemeSettings>(readStored);
  const [systemDark, setSystemDark] = useState(prefersDark);
  const [coverPalette, setCoverPalette] = useState<CoverPalette | null>(null);

  useEffect(() => {
    if (!window.matchMedia) return;
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = (event: MediaQueryListEvent) => setSystemDark(event.matches);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);

  useEffect(() => {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(settings));
    } catch {
      /* storage unavailable — keep the session-only theme */
    }
  }, [settings]);

  const dark =
    settings.themeMode === "dark"
      ? true
      : settings.themeMode === "light"
        ? false
        : systemDark;

  const effectiveSeed =
    settings.accentMode === "dynamic" && settings.dynamicNowPlayingTheme
      ? coverPalette?.accentHex ?? settings.accentHex
      : settings.accentHex;

  const scheme = useMemo(
    () => schemeFor(settings.accentMode, dark, settings.amoled, effectiveSeed),
    [settings.accentMode, dark, settings.amoled, effectiveSeed],
  );

  // Paint the tokens on the document root so portalled overlays and the
  // native window chrome (scrollbars, selection) pick up the same values.
  useEffect(() => {
    const root = document.documentElement;
    const vars = schemeToCssVars(scheme);
    Object.entries(vars).forEach(([name, value]) => root.style.setProperty(name, value));
    root.dataset.theme = dark ? "dark" : "light";
    root.dataset.glass = settings.liquidGlassEnabled ? "on" : "off";
    root.dataset.font = settings.useCustomFont ? "custom" : "system";
    root.dataset.amoled = settings.amoled ? "on" : "off";
    root.style.colorScheme = dark ? "dark" : "light";
    return () => {
      Object.keys(vars).forEach((name) => root.style.removeProperty(name));
    };
  }, [scheme, dark, settings.liquidGlassEnabled, settings.useCustomFont, settings.amoled]);

  const update = useCallback((patch: Partial<ThemeSettings>) => {
    setSettings((current) => ({ ...current, ...patch }));
  }, []);

  const reset = useCallback(() => setSettings(defaultThemeSettings), []);

  const value = useMemo<ThemeContextValue>(
    () => ({
      settings,
      theme: settings,
      dark,
      scheme,
      effectiveSeed,
      coverPalette,
      setCoverPalette,
      update,
      reset,
    }),
    [settings, dark, scheme, effectiveSeed, coverPalette, update, reset],
  );

  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
}

export function useTheme(): ThemeContextValue {
  const value = useContext(ThemeContext);
  if (!value) throw new Error("useTheme must be used inside <ThemeProvider>");
  return value;
}

/**
 * Sample a small palette out of cover art, replacing DesktopPalette.kt for the
 * web surface. Falls back gracefully for cross-origin or tainted canvases.
 */
export async function extractCoverPalette(url: string): Promise<CoverPalette | null> {
  if (typeof document === "undefined") return null;
  try {
    const image = await loadImage(url);
    const canvas = document.createElement("canvas");
    const size = 24;
    canvas.width = size;
    canvas.height = size;
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    if (!ctx) return null;
    ctx.drawImage(image, 0, 0, size, size);
    const { data } = ctx.getImageData(0, 0, size, size);
    let best = { sat: -1, r: 0, g: 0, b: 0, l: 0 };
    let sum = { r: 0, g: 0, b: 0 };
    let dark = { r: 0, g: 0, b: 0, score: 999 };
    let light = { r: 0, g: 0, b: 0, score: -1 };
    for (let i = 0; i < data.length; i += 4) {
      const r = data[i];
      const g = data[i + 1];
      const b = data[i + 2];
      const a = data[i + 3];
      if (a < 128) continue;
      sum = { r: sum.r + r, g: sum.g + g, b: sum.b + b };
      const { s, l } = rgbToHsl(r, g, b);
      if (l > 0.15 && l < 0.85 && s > best.sat) best = { sat: s, r, g, b, l };
      if (l < dark.score) dark = { r, g, b, score: l };
      if (l > light.score) light = { r, g, b, score: l };
    }
    const count = data.length / 4;
    const dominant = {
      r: Math.round(sum.r / count),
      g: Math.round(sum.g / count),
      b: Math.round(sum.b / count),
    };
    return {
      accentHex: toHex(best.sat > 0 ? best : dominant),
      dominantHex: toHex(dominant),
      darkHex: toHex(dark),
      lightHex: toHex(light),
    };
  } catch {
    return null;
  }
}

function loadImage(url: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const image = new Image();
    image.crossOrigin = "anonymous";
    image.onload = () => resolve(image);
    image.onerror = reject;
    image.src = url;
  });
}

function rgbToHsl(r: number, g: number, b: number): { s: number; l: number } {
  const rf = r / 255;
  const gf = g / 255;
  const bf = b / 255;
  const max = Math.max(rf, gf, bf);
  const min = Math.min(rf, gf, bf);
  const l = (max + min) / 2;
  if (max === min) return { s: 0, l };
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  return { s, l };
}

function toHex({ r, g, b }: { r: number; g: number; b: number }): string {
  return `#${[r, g, b]
    .map((c) => Math.max(0, Math.min(255, Math.round(c))).toString(16).padStart(2, "0"))
    .join("")}`;
}
