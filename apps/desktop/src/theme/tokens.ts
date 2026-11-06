/**
 * Design tokens ported from
 * desktop/src/main/kotlin/com/lastwave/desktop/port/theme/LastWaveDesktopTheme.kt
 * and LastWaveTypography.kt.
 */

/** Material 3 Expressive 10-step corner scale. */
export const radius = {
  none: 0,
  xxs: 4,
  xs: 8,
  sm: 12,
  md: 16,
  lg: 20,
  lgIncreased: 24,
  xl: 28,
  xlIncreased: 32,
  xxl: 48,
  full: 999,
} as const;

/** Named shapes used across the shell. */
export const shapes = {
  extraSmall: radius.xs,
  small: radius.sm,
  medium: radius.md,
  large: radius.lg,
  extraLarge: radius.xl,
  hero: 32,
  heroInner: 24,
  statPill: 16,
  listContainer: 28,
  nowPlayingCard: 18,
  trackRow: 16,
  artwork: 12,
  groupLeft: "20px 4px 4px 20px",
  groupMiddle: "4px",
  groupRight: "4px 20px 20px 4px",
  groupSingle: "20px",
} as const;

export type TypographyToken =
  | "display-large"
  | "display-medium"
  | "display-small"
  | "headline-large"
  | "headline-medium"
  | "headline-small"
  | "title-large"
  | "title-medium"
  | "title-small"
  | "body-large"
  | "body-medium"
  | "body-small"
  | "label-large"
  | "label-medium"
  | "label-small";

/**
 * Type scale. Google Sans Flex is variable, so the optical-size / width
 * variation axes from the Compose port are approximated with weight, tracking
 * and `font-stretch` where the browser honours it.
 */
export const typography: Record<
  TypographyToken,
  { size: number; lineHeight: number; weight: number; tracking: string; stretch: string }
> = {
  "display-large": { size: 57, lineHeight: 64, weight: 760, tracking: "-0.02em", stretch: "112%" },
  "display-medium": { size: 45, lineHeight: 52, weight: 740, tracking: "-0.02em", stretch: "110%" },
  "display-small": { size: 36, lineHeight: 44, weight: 720, tracking: "-0.015em", stretch: "108%" },
  "headline-large": { size: 32, lineHeight: 40, weight: 800, tracking: "-0.02em", stretch: "112%" },
  "headline-medium": { size: 28, lineHeight: 36, weight: 780, tracking: "-0.015em", stretch: "110%" },
  "headline-small": { size: 24, lineHeight: 32, weight: 760, tracking: "-0.01em", stretch: "106%" },
  "title-large": { size: 22, lineHeight: 28, weight: 640, tracking: "-0.005em", stretch: "102%" },
  "title-medium": { size: 16, lineHeight: 24, weight: 600, tracking: "0", stretch: "100%" },
  "title-small": { size: 14, lineHeight: 20, weight: 580, tracking: "0.005em", stretch: "100%" },
  "body-large": { size: 16, lineHeight: 24, weight: 440, tracking: "0", stretch: "100%" },
  "body-medium": { size: 15, lineHeight: 22, weight: 430, tracking: "0.005em", stretch: "100%" },
  "body-small": { size: 13, lineHeight: 18, weight: 420, tracking: "0.01em", stretch: "100%" },
  "label-large": { size: 14, lineHeight: 20, weight: 680, tracking: "0.005em", stretch: "106%" },
  "label-medium": { size: 12, lineHeight: 16, weight: 660, tracking: "0.02em", stretch: "106%" },
  "label-small": { size: 11, lineHeight: 16, weight: 660, tracking: "0.03em", stretch: "106%" },
};

/** Window size classes from AdaptiveLayoutPort.kt. */
export const breakpoints = {
  compact: 600,
  expanded: 840,
  wide: 1120,
  pageMax: 1320,
} as const;

/** Motion curves tuned to feel like the Compose springs. */
export const motion = {
  spring: "cubic-bezier(.22,1.2,.36,1)",
  standard: "cubic-bezier(.2,0,0,1)",
  emphasized: "cubic-bezier(.05,.7,.1,1)",
  durationFast: "140ms",
  duration: "220ms",
  durationSlow: "380ms",
} as const;
