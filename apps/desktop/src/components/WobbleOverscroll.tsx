import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import "./WobbleOverscroll.css";

export type WobbleOverscrollProps = {
  children: ReactNode;
  className?: string;
  style?: CSSProperties;
  /** Scroll axis. Defaults to "y". */
  axis?: "y" | "x";
  /** Maximum rubber-band offset in pixels. Defaults to 24. */
  maxOffset?: number;
  /** Resistance applied to overscroll deltas. Defaults to 0.22. */
  resistance?: number;
};

/**
 * Port of Compose's `portWobbleOverscroll`: a small rubber-band "squeeze"
 * for scrollable content dragged past its bounds. The inner content is
 * translated while overscrolling and springs back once the gesture ends.
 */
export function WobbleOverscroll({
  children,
  className,
  style,
  axis = "y",
  maxOffset = 24,
  resistance = 0.22,
}: WobbleOverscrollProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [offset, setOffset] = useState(0);
  const offsetRef = useRef(0);
  const settlingRef = useRef(false);
  const [settling, setSettling] = useState(false);
  const timerRef = useRef<number | null>(null);

  const clamp = (value: number) => Math.max(-maxOffset, Math.min(maxOffset, value));

  const scheduleSettle = () => {
    if (timerRef.current !== null) window.clearTimeout(timerRef.current);
    timerRef.current = window.setTimeout(() => {
      settlingRef.current = true;
      setSettling(true);
      offsetRef.current = 0;
      setOffset(0);
      const finish = window.setTimeout(() => {
        settlingRef.current = false;
        setSettling(false);
      }, 320);
      timerRef.current = finish;
    }, 140);
  };

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    const handleWheel = (event: Event) => {
      const wheel = event as WheelEvent;
      const delta = axis === "y" ? wheel.deltaY : wheel.deltaX;
      const atStart =
        axis === "y" ? container.scrollTop <= 0 : container.scrollLeft <= 0;
      const atEnd =
        axis === "y"
          ? container.scrollTop + container.clientHeight >= container.scrollHeight - 1
          : container.scrollLeft + container.clientWidth >= container.scrollWidth - 1;

      const overscrolling = (delta < 0 && atStart) || (delta > 0 && atEnd);
      if (!overscrolling) return;

      wheel.preventDefault();
      const next = clamp(offsetRef.current + delta * resistance);
      offsetRef.current = next;
      setOffset(next);
      if (settlingRef.current) {
        settlingRef.current = false;
        setSettling(false);
      }
      scheduleSettle();
    };

    container.addEventListener("wheel", handleWheel, { passive: false });
    return () => {
      container.removeEventListener("wheel", handleWheel);
    };
  }, [axis, maxOffset, resistance]);

  useEffect(() => {
    return () => {
      if (timerRef.current !== null) window.clearTimeout(timerRef.current);
    };
  }, []);

  const transform =
    axis === "y" ? `translateY(${offset}px)` : `translateX(${offset}px)`;

  const classes = ["wobble-overscroll"];
  if (settling) classes.push("is-settling");
  if (className) classes.push(className);

  return (
    <div ref={containerRef} className={classes.join(" ")} style={style}>
      <div className="wobble-overscroll-content" style={{ transform }}>
        {children}
      </div>
    </div>
  );
}

export const PortWobbleOverscroll = WobbleOverscroll;
export type PortWobbleOverscrollProps = WobbleOverscrollProps;
export const WobbleOverscrollPort = WobbleOverscroll;
export const PortWobbleOverscrollPort = WobbleOverscroll;
