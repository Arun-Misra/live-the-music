import { Artwork } from "./Artwork";
import { Icon } from "./Icon";
import type { PodcastEpisode, PodcastShow } from "../data/podcasts";
import { PlayingBars } from "./PlayingBars";
import "./PodcastCards.css";

export type PodcastShowCardProps = {
  show: PodcastShow;
  onClick: () => void;
};

/** 150px show card — port of `PortPodcastShowCard`. */
export function PodcastShowCard({ show, onClick }: PodcastShowCardProps) {
  return (
    <button type="button" className="podcast-show-card" onClick={onClick}>
      <Artwork
        seed={show.seed}
        icon="mic"
        radius="16px"
        style={{ width: "100%", height: 150 }}
      />
      <span className="podcast-show-title clamp-2">{show.title}</span>
      <span className="podcast-show-publisher truncate">{show.publisher}</span>
    </button>
  );
}

export type PodcastEpisodeRowProps = {
  episode: PodcastEpisode;
  playing?: boolean;
  onClick: () => void;
};

/** Episode row with resume progress — port of `PortPodcastEpisodeRow`. */
export function PodcastEpisodeRow({ episode, playing = false, onClick }: PodcastEpisodeRowProps) {
  const percent = Math.round(Math.min(Math.max(episode.progress, 0), 1) * 100);

  return (
    <div
      className={playing ? "podcast-episode-row playing" : "podcast-episode-row"}
      role="button"
      tabIndex={0}
      onClick={onClick}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onClick();
        }
      }}
    >
      <Artwork seed={episode.seed} icon="mic" radius="12px" playing={playing} style={{ width: 52, height: 52 }} />
      <span className="podcast-episode-text">
        <span className="podcast-episode-title truncate">{episode.title}</span>
        <span className="podcast-episode-sub truncate">
          {[episode.publishedLabel, episode.showTitle].filter(Boolean).join(" • ") || "Podcast"}
        </span>
      </span>
      {episode.progress > 0 ? (
        <span className="podcast-episode-progress">
          <span className="podcast-episode-bar">
            <span className="podcast-episode-fill" style={{ width: `${percent}%` }} />
          </span>
          <span className="podcast-episode-percent">{percent}%</span>
        </span>
      ) : (
        <span className="podcast-episode-play" aria-hidden="true">
          {playing ? <PlayingBars /> : <Icon name="play-arrow" size={22} filled />}
        </span>
      )}
    </div>
  );
}
