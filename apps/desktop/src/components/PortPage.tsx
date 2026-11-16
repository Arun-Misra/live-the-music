import type { CSSProperties, ReactNode } from "react";
import { ExpressiveHeader } from "./ExpressiveHeader";
import { useViewportWidth } from "../lib/cards";
import "./PortPage.css";

export type PortPageProps = {
  title: string;
  subtitle?: string;
  onBack?: () => void;
  actions?: ReactNode;
  /** Page body. Accepts either children or a `body` node (Compose-style). */
  body?: ReactNode | (() => ReactNode);
  children?: ReactNode;
  className?: string;
  style?: CSSProperties;
  /** Phone/compact cap in px (Compose dp). Defaults to 860. */
  compact?: number;
  /** Wide-desktop cap in px. Defaults to 1180. */
  wideCap?: number;
};

/**
 * Standard page scaffold — port of `PortPage` (ScreensPort.kt top): a centred,
 * width-capped column with the expressive header followed by the scrollable body.
 */
export function PortPage({
  title,
  subtitle,
  onBack,
  actions,
  body,
  children,
  className,
  style,
  compact = 860,
  wideCap = 1180,
}: PortPageProps) {
  const width = useViewportWidth();
  const maxWidth = width < 1120 ? compact : Math.min(wideCap, Math.max(compact, width - 56));

  const resolvedBody =
    typeof body === "function" ? (body as () => ReactNode)() : body;

  const classes = ["port-page"];
  if (className) classes.push(className);

  return (
    <div className={classes.join(" ")} style={style}>
      <div className="port-page-column" style={{ maxWidth }}>
        <ExpressiveHeader title={title} subtitle={subtitle} onBack={onBack} actions={actions} />
        <div className="port-page-body">{resolvedBody ?? children}</div>
      </div>
    </div>
  );
}

export { PortPage as PortPortPage };
export { PortPage as PortPagePort };