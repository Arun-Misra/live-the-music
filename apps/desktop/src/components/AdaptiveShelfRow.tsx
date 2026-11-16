import { useEffect, useRef, useState, type ReactNode } from "react";
import { portIsWideDesktop, useViewportWidth } from "../lib/cardSizing";
import "./AdaptiveShelfRow.css";

export type AdaptiveShelfRowProps = {
  itemCount: number;
  maxColumns?: number;
  gap?: number;
  contentPadding?: number;
  topPadding?: number;
  /** Compact (phone-style) item width, in px or derived from the available width. */
  compactItemWidth: number | ((availableWidth: number) => number);
  /** Render prop invoked for every item with its resolved width. */
  item?: (index: number, width: number) => ReactNode;
  renderItem?: (index: number, width: number) => ReactNode;
  /** Alias accepting either a render function or static children. */
  children?: ReactNode | ((index: number, width: number) => ReactNode);
  className?: string;
};

/**
 * Port of `PortAdaptiveShelfRow`: a horizontally scrolling shelf. On wide
 * desktop windows the visible cards are sized to fill the available width
 * exactly (more cards on screen, extras slide in from the right); otherwise the
 * compact item width is used.
 */
export function AdaptiveShelfRow({
  itemCount,
  maxColumns = 6,
  gap = 12,
  contentPadding = 16,
  topPadding = 12,
  compactItemWidth,
  item,
  renderItem,
  children,
  className,
}: AdaptiveShelfRowProps) {
  const viewportWidth = useViewportWidth();
  const containerRef = useRef<HTMLDivElement>(null);
  const [containerWidth, setContainerWidth] = useState(() =>
    typeof window === "undefined" ? 1280 : window.innerWidth,
  );

  useEffect(() => {
    const node = containerRef.current;
    if (!node) return;
    const update = () => setContainerWidth(node.clientWidth || window.innerWidth);
    update();
    if (typeof ResizeObserver !== "undefined") {
      const observer = new ResizeObserver(update);
      observer.observe(node);
      return () => observer.disconnect();
    }
    const onResize = () => update();
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  if (itemCount <= 0) return null;

  const wide = portIsWideDesktop(containerWidth || viewportWidth);
  const columns = Math.min(Math.max(itemCount, 1), Math.max(1, maxColumns));
  const available = Math.max((containerWidth || viewportWidth) - contentPadding * 2, 120);
  const wideItemWidth = Math.max(72, (available - gap * (columns - 1)) / columns);

  const resolvedCompactWidth =
    typeof compactItemWidth === "function"
      ? compactItemWidth(containerWidth || viewportWidth)
      : compactItemWidth;

  const itemWidth = wide ? wideItemWidth : resolvedCompactWidth;

  const render =
    item ??
    renderItem ??
    (typeof children === "function"
      ? (children as (index: number, width: number) => ReactNode)
      : null);

  const classes = ["adaptive-shelf-row"];
  if (className) classes.push(className);

  return (
    <div
      ref={containerRef}
      className={classes.join(" ")}
      style={{
        paddingTop: topPadding,
        paddingLeft: contentPadding,
        paddingRight: contentPadding,
        gap,
      }}
    >
      {Array.from({ length: itemCount }, (_, index) => (
        <div
          key={index}
          className="adaptive-shelf-row-item"
          style={{ width: itemWidth, flex: "0 0 auto" }}
        >
          {render ? render(index, itemWidth) : (children as ReactNode)}
        </div>
      ))}
    </div>
  );
}

export const PortAdaptiveShelfRow = AdaptiveShelfRow;
export type PortAdaptiveShelfRowProps = AdaptiveShelfRowProps;
export const AdaptiveShelfRowPort = AdaptiveShelfRow;