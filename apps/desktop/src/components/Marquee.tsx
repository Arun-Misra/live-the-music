import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import "./Marquee.css";

/**
 * Port of Compose's `basicMarquee`: scrolls the label only when it actually
 * overflows its container, pausing instead of leaving a gap at the loop point.
 */
export function Marquee({
  children,
  className,
  style,
}: {
  children: ReactNode;
  className?: string;
  style?: CSSProperties;
}) {
  const wrapRef = useRef<HTMLSpanElement | null>(null);
  const contentRef = useRef<HTMLSpanElement | null>(null);
  const [overflowing, setOverflowing] = useState(false);
  const [duration, setDuration] = useState(12);

  useEffect(() => {
    const wrap = wrapRef.current;
    const content = contentRef.current;
    if (!wrap || !content) return;
    const measure = () => {
      const width = content.scrollWidth;
      const available = wrap.clientWidth;
      setOverflowing(width > available + 2);
      setDuration(Math.max(6, Math.round(width / 34)));
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(wrap);
    observer.observe(content);
    return () => observer.disconnect();
  }, [children]);

  const classes = ["marquee"];
  if (className) classes.push(className);

  return (
    <span ref={wrapRef} className={classes.join(" ")} style={style}>
      <span
        className={overflowing ? "marquee-track scrolling" : "marquee-track"}
        style={{ "--marquee-duration": `${duration}s` } as CSSProperties}
      >
        <span ref={contentRef} className="marquee-content">
          {children}
        </span>
        {overflowing ? (
          <span className="marquee-content" aria-hidden="true">
            {children}
          </span>
        ) : null}
      </span>
    </span>
  );
}
