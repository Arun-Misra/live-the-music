import { useEffect, useState } from "react";

/* -------------------------------------------------------------------------- */
/* Shared helpers                                                             */
/* -------------------------------------------------------------------------- */

const clamp = (value: number, min: number, max: number): number =>
  Math.min(max, Math.max(min, value));

/* -------------------------------------------------------------------------- */
/* Compose-parity responsive card tokens                                      */
/* -------------------------------------------------------------------------- */

export const PORT_RESPONSIVE_CARD_TOKENS = {
  coverHeightRatio: 0.42,
  minCoverHeight: 132,
  maxCoverHeight: 200,
  coverCornerRadius: 4,
  cardGap: 12,
  sectionGap: 16,
  coverToTextGap: 8,
  textAreaHeight: 42,
  titleToInfoGap: 2,
  titleFontSize: 14,
  titleLineHeight: 20,
  infoFontSize: 12,
  infoLineHeight: 16,
  wideBreakpoint: 1120,
} as const;

export const PortResponsiveCardTokens = PORT_RESPONSIVE_CARD_TOKENS;

/* -------------------------------------------------------------------------- */
/* Existing cards.ts tokens (kept for backwards compatibility)                */
/* -------------------------------------------------------------------------- */

export const CARD_TOKENS = {
  coverRadius: 18,
  gap: 12,
  coverTextGap: 8,
  textAreaHeight: 42,
  titleToInfoGap: 2,
  titleSize: 14,
  titleLineHeight: 20,
  infoSize: 12,
  infoLineHeight: 16,
  wideBreakpoint: 1120,
} as const;

/* -------------------------------------------------------------------------- */
/* Dimensions                                                                 */
/* -------------------------------------------------------------------------- */

export type PortCardDimensions = {
  screenWidth: number;
  coverHeight: number;
  squareWidth: number;
  wideWidth: number;
  totalHeight: number;
};

export type CardDimensions = {
  screenWidth: number;
  squareWidth: number;
  coverHeight: number;
  wide: boolean;
};

export function calculatePortCardDimensions(
  screenWidth: number,
  coverHeightRatio: number = PORT_RESPONSIVE_CARD_TOKENS.coverHeightRatio,
  minCoverHeight: number = PORT_RESPONSIVE_CARD_TOKENS.minCoverHeight,
  maxCoverHeight: number = PORT_RESPONSIVE_CARD_TOKENS.maxCoverHeight,
): PortCardDimensions {
  if (screenWidth >= PORT_RESPONSIVE_CARD_TOKENS.wideBreakpoint) {
    const card = clamp((screenWidth - 92) / 6, 132, 300);
    return {
      screenWidth,
      coverHeight: card,
      squareWidth: card,
      wideWidth: card,
      totalHeight:
        card +
        PORT_RESPONSIVE_CARD_TOKENS.coverToTextGap +
        PORT_RESPONSIVE_CARD_TOKENS.textAreaHeight,
    };
  }
  const cover = clamp(screenWidth * coverHeightRatio, minCoverHeight, maxCoverHeight);
  return {
    screenWidth,
    coverHeight: cover,
    squareWidth: cover,
    wideWidth: (cover * 16) / 9,
    totalHeight:
      cover +
      PORT_RESPONSIVE_CARD_TOKENS.coverToTextGap +
      PORT_RESPONSIVE_CARD_TOKENS.textAreaHeight,
  };
}

export const calculateCardDimensions = calculatePortCardDimensions;

export function cardDimensions(screenWidth: number): CardDimensions {
  if (screenWidth >= CARD_TOKENS.wideBreakpoint) {
    const size = clamp((screenWidth - 92) / 6, 132, 300);
    return { screenWidth, squareWidth: size, coverHeight: size, wide: true };
  }
  const cover = clamp(screenWidth * 0.42, 132, 200);
  return { screenWidth, squareWidth: cover, coverHeight: cover, wide: false };
}

export function portCardDimensions(screenWidth: number): PortCardDimensions {
  return calculatePortCardDimensions(screenWidth);
}

/* -------------------------------------------------------------------------- */
/* Card width helpers                                                         */
/* -------------------------------------------------------------------------- */

export function featuredCardWidth(screenWidth: number): number {
  if (screenWidth < 360) return Math.max(180, screenWidth * 0.56);
  if (screenWidth < 600) return Math.min(260, screenWidth * 0.54);
  if (screenWidth < 840) return Math.min(300, screenWidth * 0.36);
  return Math.min(320, screenWidth * 0.24);
}

export function communityCardWidth(screenWidth: number): number {
  if (screenWidth < 360) return Math.max(260, screenWidth * 0.78);
  if (screenWidth < 600) return Math.min(340, screenWidth * 0.76);
  if (screenWidth < 840) return Math.min(380, screenWidth * 0.5);
  return Math.min(400, screenWidth * 0.34);
}

export function portFeaturedCardWidth(screenWidth: number): number {
  return featuredCardWidth(screenWidth);
}

export function portCommunityCardWidth(screenWidth: number): number {
  return communityCardWidth(screenWidth);
}

export function portPodcastEpisodeCardWidth(screenWidth: number): number {
  return clamp(screenWidth * 0.8, 260, 400);
}

/* -------------------------------------------------------------------------- */
/* Wide-desktop helpers                                                       */
/* -------------------------------------------------------------------------- */

export function portIsWideDesktop(screenWidth?: number): boolean {
  const width =
    screenWidth ?? (typeof window === "undefined" ? 1280 : window.innerWidth);
  return width >= PORT_RESPONSIVE_CARD_TOKENS.wideBreakpoint;
}

export function portWindowWidthDp(): number {
  return typeof window === "undefined" ? 1280 : window.innerWidth;
}

export type PortWindowSizeClass = "COMPACT" | "MEDIUM" | "EXPANDED";

export function portWindowSizeClass(screenWidth: number = portWindowWidthDp()): PortWindowSizeClass {
  if (screenWidth < 600) return "COMPACT";
  if (screenWidth < 840) return "MEDIUM";
  return "EXPANDED";
}

export function portIsTabletOrWideScreen(screenWidth: number = portWindowWidthDp()): boolean {
  return screenWidth >= 600;
}

export function portIsExpandedScreen(screenWidth: number = portWindowWidthDp()): boolean {
  return screenWidth >= 840;
}

/* -------------------------------------------------------------------------- */
/* React hooks                                                                */
/* -------------------------------------------------------------------------- */

export function useViewportWidth(): number {
  const [width, setWidth] = useState(() =>
    typeof window === "undefined" ? 1280 : window.innerWidth,
  );
  useEffect(() => {
    const onResize = () => setWidth(window.innerWidth);
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);
  return width;
}

export function useCardDimensions(): CardDimensions {
  return cardDimensions(useViewportWidth());
}

export function usePortCardDimensions(): PortCardDimensions {
  return calculatePortCardDimensions(useViewportWidth());
}

export function usePortFeaturedCardWidth(): number {
  return portFeaturedCardWidth(useViewportWidth());
}

export function usePortCommunityCardWidth(): number {
  return portCommunityCardWidth(useViewportWidth());
}

export function usePortPodcastEpisodeCardWidth(): number {
  return portPodcastEpisodeCardWidth(useViewportWidth());
}

/* Compose-style aliases for the hooks above. */
export const rememberPortCardDimensions = usePortCardDimensions;
export const rememberPortFeaturedCardWidth = usePortFeaturedCardWidth;
export const rememberPortCommunityCardWidth = usePortCommunityCardWidth;
export const rememberPortPodcastEpisodeCardWidth = usePortPodcastEpisodeCardWidth;
export const rememberPortWindowSizeClass = () => portWindowSizeClass(useViewportWidth());

/* -------------------------------------------------------------------------- */
/* -------------------------------------------------------------------------- */
/* Compose-style PortCardTokens (used by AdaptiveShelfRow defaults)            */
/* -------------------------------------------------------------------------- */

export const PORT_CARD_TOKENS = {
  coverHeightRatio: PORT_RESPONSIVE_CARD_TOKENS.coverHeightRatio,
  minCoverHeight: PORT_RESPONSIVE_CARD_TOKENS.minCoverHeight,
  maxCoverHeight: PORT_RESPONSIVE_CARD_TOKENS.maxCoverHeight,
  coverRadius: PORT_RESPONSIVE_CARD_TOKENS.coverCornerRadius,
  cardGap: PORT_RESPONSIVE_CARD_TOKENS.cardGap,
  sectionGap: PORT_RESPONSIVE_CARD_TOKENS.sectionGap,
  coverTextGap: PORT_RESPONSIVE_CARD_TOKENS.coverToTextGap,
  textAreaHeight: PORT_RESPONSIVE_CARD_TOKENS.textAreaHeight,
  titleInfoGap: PORT_RESPONSIVE_CARD_TOKENS.titleToInfoGap,
  titleSize: PORT_RESPONSIVE_CARD_TOKENS.titleFontSize,
  titleLineHeight: PORT_RESPONSIVE_CARD_TOKENS.titleLineHeight,
  infoSize: PORT_RESPONSIVE_CARD_TOKENS.infoFontSize,
  infoLineHeight: PORT_RESPONSIVE_CARD_TOKENS.infoLineHeight,
  wideBreakpoint: PORT_RESPONSIVE_CARD_TOKENS.wideBreakpoint,
} as const;

export const PortCardTokens = PORT_CARD_TOKENS;
