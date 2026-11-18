import { useState } from "react";
import { Dialog, DialogButton } from "../components/Dialog";
import { ExpressiveHeader, HeaderAction } from "../components/ExpressiveHeader";
import { Icon } from "../components/Icon";
import { PodcastEpisodeRow, PodcastShowCard } from "../components/PodcastCards";
import {
  episodeTrack,
  podcastEpisodes,
  podcastShows,
  type PodcastEpisode,
} from "../data/podcasts";
import { useNavigation } from "../state/navigation";
import { usePlayer } from "../state/player";
import { useUi } from "../state/ui";
import "./PodcastsScreen.css";

/**
 * Podcasts — port of `PodcastsPortScreen`: spotlight hero, a horizontal show
 * shelf, the latest episode list and the episode detail dialog.
 *
 * The catalogue is bundled preview data; YouTube Music podcast shelves are not
 * connected in this build.
 */
export function PodcastsScreen() {
  const { pop, push } = useNavigation();
  const { playQueue, isPlayingId } = usePlayer();
  const { toast } = useUi();
  const [selected, setSelected] = useState<PodcastEpisode | null>(null);

  const episodeQueue = podcastEpisodes.map(episodeTrack);

  const playEpisode = (episode: PodcastEpisode) => {
    const index = podcastEpisodes.findIndex((entry) => entry.id === episode.id);
    playQueue(episodeQueue, index < 0 ? 0 : index, episode.showTitle);
  };

  return (
    <div className="podcasts-screen">
      <div className="podcasts-inner">
        <ExpressiveHeader
          title="Podcasts"
          subtitle="Shows and episodes from YouTube Music"
          onBack={pop}
          actions={
            <HeaderAction
              icon="podcasts"
              label="Refresh podcasts"
              onClick={() => toast("Podcast shelves are a bundled preview snapshot")}
            />
          }
        />

        <div className="podcasts-scroll">
          <button
            type="button"
            className="podcasts-spotlight"
            onClick={() => push("podcast-show", { id: podcastShows[0]?.id ?? "" })}
          >
            <Icon name="mic" size={25} filled />
            <span className="podcasts-spotlight-text">
              <span className="podcasts-spotlight-title">Podcast spotlight</span>
              <span className="podcasts-spotlight-sub">Stories that stay with you</span>
            </span>
          </button>

          <section className="podcasts-section">
            <h2>Shows for you</h2>
            <div className="podcasts-show-row">
              {podcastShows.map((show) => (
                <PodcastShowCard
                  key={show.id}
                  show={show}
                  onClick={() => push("podcast-show", { id: show.id })}
                />
              ))}
            </div>
          </section>

          <section className="podcasts-section">
            <h2>Latest episodes</h2>
            <div className="podcasts-episodes">
              {podcastEpisodes.map((episode) => (
                <PodcastEpisodeRow
                  key={episode.id}
                  episode={episode}
                  playing={isPlayingId(episode.id)}
                  onClick={() => {
                    setSelected(episode);
                    playEpisode(episode);
                  }}
                />
              ))}
            </div>
          </section>

          <p className="podcasts-footnote">
            Bundled preview catalogue · the desktop app reads YouTube Music podcast shelves.
          </p>
        </div>
      </div>

      <Dialog
        open={selected !== null}
        title={selected?.title ?? "Episode"}
        onClose={() => setSelected(null)}
        actions={
          <>
            <DialogButton onClick={() => setSelected(null)}>Close</DialogButton>
            <DialogButton
              variant="filled"
              onClick={() => {
                if (selected) playEpisode(selected);
                setSelected(null);
              }}
            >
              Play
            </DialogButton>
          </>
        }
      >
        {selected ? (
          <>
            <span className="podcasts-dialog-show">{selected.showTitle}</span>
            <p>{selected.description}</p>
            <span className="podcasts-dialog-published">{selected.publishedLabel}</span>
          </>
        ) : null}
      </Dialog>
    </div>
  );
}
