import { Icon } from "./Icon";
import "./GenerationProgressCard.css";

export type GenerationProgressCardProps = {
  message?: string;
  title?: string;
  className?: string;
};

/**
 * Generation progress card — port of `PortGenerationProgressCard`: a rounded
 * elevated surface with a breathing, rotating sparkle badge, title + message
 * and an indeterminate progress bar.
 */
export function GenerationProgressCard({
  message = "",
  title = "Creating your playlist",
  className,
}: GenerationProgressCardProps) {
  const classes = ["generation-progress-card"];
  if (className) classes.push(className);

  const body = message.trim() ? message : "Creating your personalized mix…";

  return (
    <section className={classes.join(" ")} aria-busy="true" aria-live="polite">
      <div className="generation-progress-badge" aria-hidden="true">
        <span className="generation-progress-sparkle">
          <Icon name="auto-awesome" size={32} />
        </span>
      </div>
      <h3 className="generation-progress-title">{title}</h3>
      <p className="generation-progress-message">{body}</p>
      <div className="generation-progress-track" role="progressbar" aria-indeterminate="true">
        <span className="generation-progress-bar" />
      </div>
    </section>
  );
}

export { GenerationProgressCard as PortGenerationProgressCard };
