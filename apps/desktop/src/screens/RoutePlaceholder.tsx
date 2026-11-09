import { EmptyState } from "../components/EmptyState";
import { ExpressiveHeader } from "../components/ExpressiveHeader";
import "./RoutePlaceholder.css";

/**
 * Stand-in for screens that have not landed in the port yet. It keeps the
 * shell's navigation honest: the header works, back works, and the copy says
 * this surface is still being built instead of faking content.
 */
export function RoutePlaceholder({
  title,
  subtitle,
  onBack,
}: {
  title: string;
  subtitle?: string;
  onBack?: () => void;
}) {
  return (
    <div className="route-placeholder">
      <ExpressiveHeader title={title} subtitle={subtitle} onBack={onBack} />
      <EmptyState
        fill
        icon="auto-awesome"
        title={`${title} is next in the port`}
        body="This surface is wired into the shell already. Its Compose layout is queued for the next pass."
      />
    </div>
  );
}
