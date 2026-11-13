import { EmptyState } from "../components/EmptyState";
import { ExpressiveHeader, HeaderAction } from "../components/ExpressiveHeader";
import { Artwork } from "../components/Artwork";
import { Icon } from "../components/Icon";
import { episodeTrack, episodesForShow, showById } from "../data/podcasts";
import { usePlayer } from "../state/player";
import "./PodcastShowScreen.css";

function formatDuration(ms: number): string {
  const totalMinutes = Math.floor(ms / 60_000);
  const hours = Math.floor(totalMinutes / 60);
  const minutes = totalMinutes % 60;
  return hours > 0 ? `${hours}h ${minutes}m` : `${minutes} min`;
}

/**
 * Podcast show — port of `PodcastShowPortScreen`: 112px hero art, show notes,
 * episode count, Play latest and the episode list.
 *
 * The show and episodes come from the bundled preview catalogue.
 */
export function PodcastShowScreen({ showId, onBack }: { showId: string; onBack: () => void }) {
  const { playQueue, isPlayingId } = usePlayer();
  const show = showById(showId);
  const episodes = showId ? episodesForShow(showId) : [];
  const queue = episodes.map(episodeTrack);

  if (!show) {
    return (
      <div className="podcast-show-screen">
        <ExpressiveHeader title="Podcast" onBack={onBack} />
        <EmptyState
          fill
          icon="mic"
          title="Show not found"
          body="This podcast is not part of the bundled preview catalogue."
        />
      </div>
    );
  }

  const playLatest = () => {
    if (queue.length > 0) playQueue(queue, 0, show.title);
  };

  return (
    <div className="podcast-show-screen">
      <div className="podcast-show-inner">
        <ExpressiveHeader
          title={show.title}
          subtitle={show.publisher}
          onBack={onBack}
          actions={<HeaderAction icon="play-arrow" label="Play latest" onClick={playLatest} />}
        />

        <div className="podcast-show-scroll">
          <div className="podcast-show-hero">
            <Artwork seed={show.seed} icon="mic" radius="18px" style={{ width: 112, height: 112, flex: "none" }} />
            <div className="podcast-show-hero-text">
              <p className="podcast-show-description clamp-3">
                {show.description || "Show notes are not available for this show."}
              </p>
              <p className="podcast-show-count">{episodes.length} episodes</p>
              <button type="button" className="btn btn-filled podcast-show-play" onClick={playLatest}>
                <Icon name="play-arrow" size={18} filled />
                Play latest
              </button>
            </div>
          </div>

          {episodes.length === 0 ? (
            <EmptyState icon="mic" title="No episodes found" body="This preview show has no episodes yet." />
          ) : null}

          <div className="podcast-show-episodes">
            {episodes.map((episode, index) => (
              <button
                key={episode.id}
                type="button"
                className="podcast-show-episode"
                onClick={() => playQueue(queue, index, show.title)}
              >
                <Artwork
                  seed={show.seed}
                  icon="mic"
                  radius="12px"
                  playing={isPlayingId(episode.id)}
                  style={{ width: 52, height: 52, flex: "none" }}
                />
                <span className="podcast-show-episode-text">
                  <span className="podcast-show-episode-title clamp-2">{episode.title}</span>
                  <span className="podcast-show-episode-sub truncate">
                    {[episode.publishedLabel, episode.durationMs > 0 ? formatDuration(episode.durationMs) : ""]
                      .filter(Boolean)
                      .join(" · ")}
                  </span>
                </span>
                <Icon name="play-arrow" size={22} filled className="podcast-show-episode-play" />
              </button>
            ))}
          </div>

          <p className="podcast-show-footnote">
            Bundled preview catalogue · YouTube Music podcast shows are not connected.
          </p>
        </div>
      </div>
    </div>
  );
}
