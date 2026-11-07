/**
 * Small colour toolkit mirroring the Compose helpers used by the ported
 * player widgets (`toHsv`, `Color.hsv`, `luminance`, `shiftTonal`,
 * `ensureLuminous`). Channel values are normalised 0..1, hue is degrees.
 */

export type Rgb = { r: number; g: number; b: number; a: number };
export type Hsv = { h: number; s: number; v: number; a: number };

const clamp01 = (value: number): number => Math.min(1, Math.max(0, value));

export function parseColor(input: string): Rgb {
  const value = input.trim();
  if (value.startsWith("#")) {
    const hex = value.slice(1);
    const expand = hex.length === 3 || hex.length === 4;
    const parts = expand
      ? hex.split("").map((char) => parseInt(char + char, 16))
      : hex.match(/.{2}/g)?.map((pair) => parseInt(pair, 16)) ?? [];
    if (parts.length >= 3 && parts.every((part) => Number.isFinite(part))) {
      return {
        r: parts[0] / 255,
        g: parts[1] / 255,
        b: parts[2] / 255,
        a: parts.length > 3 ? parts[3] / 255 : 1,
      };
    }
  }
  const match = value.match(/rgba?\(([^)]+)\)/i);
  if (match) {
    const [r, g, b, a] = match[1].split(/[,/\s]+/).filter(Boolean).map(Number);
    if ([r, g, b].every((channel) => Number.isFinite(channel))) {
      return { r: r / 255, g: g / 255, b: b / 255, a: Number.isFinite(a) ? a : 1 };
    }
  }
  return { r: 0, g: 0, b: 0, a: 1 };
}

export function toHex(color: Rgb): string {
  const byte = (channel: number) =>
    Math.round(clamp01(channel) * 255)
      .toString(16)
      .padStart(2, "0");
  return `#${byte(color.r)}${byte(color.g)}${byte(color.b)}`;
}

export function toCss(color: Rgb, alpha = color.a): string {
  const byte = (channel: number) => Math.round(clamp01(channel) * 255);
  return `rgba(${byte(color.r)}, ${byte(color.g)}, ${byte(color.b)}, ${clamp01(alpha)})`;
}

export function rgbToHsv(color: Rgb): Hsv {
  const max = Math.max(color.r, color.g, color.b);
  const min = Math.min(color.r, color.g, color.b);
  const delta = max - min;
  let h = 0;
  if (delta !== 0) {
    if (max === color.r) h = 60 * (((color.g - color.b) / delta) % 6);
    else if (max === color.g) h = 60 * ((color.b - color.r) / delta + 2);
    else h = 60 * ((color.r - color.g) / delta + 4);
  }
  if (h < 0) h += 360;
  return { h, s: max === 0 ? 0 : delta / max, v: max, a: color.a };
}

export function hsvToRgb({ h, s, v, a = 1 }: Hsv): Rgb {
  const hue = ((h % 360) + 360) % 360;
  const chroma = clamp01(v) * clamp01(s);
  const x = chroma * (1 - Math.abs(((hue / 60) % 2) - 1));
  const m = clamp01(v) - chroma;
  let rgb: [number, number, number];
  if (hue < 60) rgb = [chroma, x, 0];
  else if (hue < 120) rgb = [x, chroma, 0];
  else if (hue < 180) rgb = [0, chroma, x];
  else if (hue < 240) rgb = [0, x, chroma];
  else if (hue < 300) rgb = [x, 0, chroma];
  else rgb = [chroma, 0, x];
  return { r: rgb[0] + m, g: rgb[1] + m, b: rgb[2] + m, a };
}

/** Relative luminance in the linear sRGB space, like Compose's `luminance()`. */
export function luminance(color: Rgb): number {
  const linear = (channel: number) =>
    channel <= 0.03928 ? channel / 12.92 : Math.pow((channel + 0.055) / 1.055, 2.4);
  return 0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b);
}

/**
 * Compose `ensureLuminous`: nudge value upward (never hue) until the colour is
 * bright enough to read on dark glass.
 */
export function ensureLuminous(input: Rgb, minLuminance: number): Rgb {
  if (luminance(input) >= minLuminance) return input;
  const hsv = rgbToHsv(input);
  if (hsv.s < 0.12) return hsvToRgb({ ...hsv, v: Math.max(hsv.v, 0.82) });
  let v = hsv.v;
  for (let attempt = 0; attempt < 20; attempt += 1) {
    v = Math.min(0.92, v + 0.04);
    const candidate = hsvToRgb({ ...hsv, v });
    if (luminance(candidate) >= minLuminance) return candidate;
  }
  return hsvToRgb({ ...hsv, v });
}

/** Compose `shiftTonal`: move lightness and scale saturation in HSV. */
export function shiftTonal(input: Rgb, lightnessDelta: number, saturationScale: number): Rgb {
  const hsv = rgbToHsv(input);
  const floor = hsv.s > 0.05 ? 0.15 : 0;
  const s = Math.min(1, Math.max(floor, hsv.s * saturationScale));
  const v = Math.min(1, Math.max(0.25, hsv.v + lightnessDelta));
  return hsvToRgb({ h: hsv.h, s, v, a: input.a });
}

export function withAlpha(input: Rgb, alpha: number): Rgb {
  return { ...input, a: alpha };
}

export function mixColors(from: Rgb, to: Rgb, amount: number): Rgb {
  const t = clamp01(amount);
  return {
    r: from.r + (to.r - from.r) * t,
    g: from.g + (to.g - from.g) * t,
    b: from.b + (to.b - from.b) * t,
    a: from.a + (to.a - from.a) * t,
  };
}
