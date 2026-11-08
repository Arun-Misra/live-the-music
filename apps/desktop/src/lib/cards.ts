import { useEffect, useState } from "react";

/**
 * Card geometry ported from `CardSizingPort` / `PortCardTokens`: wide desktop
 * windows fit six square cards exactly; narrower windows scale from 42% of the
 * viewport with a 132–200px cap.
 */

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

export type CardDimensions = {
  screenWidth: number;
  squareWidth: number;
  coverHeight: number;
  wide: boolean;
};

const clamp = (value: number, min: number, max: number): number =>
  Math.min(max, Math.max(min, value));

export function cardDimensions(screenWidth: number): CardDimensions {
  if (screenWidth >= CARD_TOKENS.wideBreakpoint) {
    const size = clamp((screenWidth - 92) / 6, 132, 300);
    return { screenWidth, squareWidth: size, coverHeight: size, wide: true };
  }
  const cover = clamp(screenWidth * 0.42, 132, 200);
  return { screenWidth, squareWidth: cover, coverHeight: cover, wide: false };
}

/** Featured/community card widths from `rememberPortFeaturedCardWidth`. */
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
