import type { CSSProperties } from "react";
import "./Skeleton.css";

export type SkeletonProps = {
  width?: number | string;
  height?: number | string;
  radius?: number | string;
  className?: string;
  style?: CSSProperties;
};

/** Pulsing placeholder block used while preview shelves resolve. */
export function Skeleton({ width = "100%", height = 16, radius = 8, className, style }: SkeletonProps) {
  const classes = ["skeleton"];
  if (className) classes.push(className);
  return (
    <span
      className={classes.join(" ")}
      style={{ width, height, borderRadius: radius, ...style }}
      aria-hidden="true"
    />
  );
}

/** Port of `FeedLoadingSkeletonPort`: hero, quick-tile grid, then three shelves. */
export function FeedSkeleton() {
  return (
    <div className="feed-skeleton" aria-label="Loading feed" role="status">
      <Skeleton height={208} radius={28} />
      <div className="feed-skeleton-tiles">
        {Array.from({ length: 4 }).map((_, index) => (
          <Skeleton key={index} height={64} radius={18} />
        ))}
      </div>
      {Array.from({ length: 3 }).map((_, row) => (
        <div className="feed-skeleton-shelf" key={row}>
          <Skeleton width={140 + row * 30} height={20} radius={8} className="feed-skeleton-heading" />
          <div className="feed-skeleton-row">
            {Array.from({ length: 4 }).map((_, index) => (
              <div className="feed-skeleton-card" key={index}>
                <Skeleton width={148} height={148} radius={18} />
                <Skeleton width={110} height={12} radius={6} />
              </div>
            ))}
          </div>
        </div>
      ))}
    </div>
  );
}
