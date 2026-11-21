import { useEffect, useRef, useState, type CSSProperties } from "react";
import { Artwork } from "../components/Artwork";
import { ExpressiveHeader } from "../components/ExpressiveHeader";
import { GenerationProgressCard } from "../components/GenerationProgressCard";
import { LiquidGlassCard } from "../components/LiquidGlassCard";
import { Icon, type IconName } from "../components/Icon";
import {
  generatePreview,
  generatorModes,
  generatorPeriods,
  generatorTags,
  type GeneratorModeId,
} from "../data/generator";
import type { Track } from "../data/types";
import { useLibrary } from "../state/library";
import { useNavigation } from "../state/navigation";
import { usePlayer } from "../state/player";
import { useUi } from "../state/ui";
import "./GeneratorScreen.css";

const MODE_ICONS: Record<GeneratorModeId, IconName> = {
  "top-tracks": "play-arrow",
  "recently-played": "history",
  "similar-tracks": "music-note",
  "similar-artists": "person-outline",
  "genre-tag": "graphic-eq",
  "personal-mix": "shuffle",
  recommendations: "auto-awesome",
  "never-heard": "explore",
  "your-library": "album",
};

/**
 * Generator — port of `GeneratePortScreen`: the nine mode rows, the option card
 * that changes with the selected mode, the track-count slider and the generated
 * preview with Save playlist.
 *
 * Generation runs locally over the bundled catalogue; the Compose screen calls
 * the backend generator.
 */
export function GeneratorScreen() {
  const { pop } = useNavigation();
  const { playQueue } = usePlayer();
  const { createPlaylist } = useLibrary();
  const { toast } = useUi();

  const [modeId, setModeId] = useState<GeneratorModeId>("personal-mix");
  const [trackCount, setTrackCount] = useState(20);
  const [period, setPeriod] = useState(generatorPeriods[0]);
  const [tag, setTag] = useState("");
  const [seed, setSeed] = useState("");
  const [preview, setPreview] = useState<Track[] | null>(null);
  const [generating, setGenerating] = useState(false);
  const [savedMessage, setSavedMessage] = useState<string | null>(null);
  const timer = useRef<number | null>(null);

  useEffect(
    () => () => {
      if (timer.current) window.clearTimeout(timer.current);
    },
    [],
  );

  const mode = generatorModes.find((entry) => entry.id === modeId) ?? generatorModes[5];

  const generate = () => {
    setSavedMessage(null);
    setGenerating(true);
    if (timer.current) window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      const generated = generatePreview({ mode: modeId, tag, seed, count: trackCount });
      setPreview(generated);
      setGenerating(false);
    }, 420);
  };

  return (
    <div className="generator-screen">
      <div className="generator-inner">
        <ExpressiveHeader title="Generator" subtitle="Choose a mode to generate a playlist" onBack={pop} />

        <div className="generator-scroll">
          <h2 className="generator-heading">Choose a generation mode</h2>

          <div className="generator-modes">
            {generatorModes.map((entry, index) => {
              const selected = entry.id === modeId;
              const badge = `generator-badge tone-${index % 3}`;
              return (
                <button
                  key={entry.id}
                  type="button"
                  className={selected ? "generator-mode selected" : "generator-mode"}
                  aria-pressed={selected}
                  onClick={() => {
                    setModeId(entry.id);
                    setPreview(null);
                  }}
                >
                  <span className={badge} aria-hidden="true">
                    <Icon name={MODE_ICONS[entry.id]} size={21} />
                  </span>
                  <span className="generator-mode-text">
                    <span className="generator-mode-title">{entry.title}</span>
                    <span className="generator-mode-desc clamp-2">{entry.description}</span>
                  </span>
                  {selected ? <Icon name="check" size={20} className="generator-check" /> : null}
                </button>
              );
            })}
          </div>

          <section className="generator-options">
            <header className="generator-options-head">
              <Icon name="tune" size={20} />
              <h3>Generation options</h3>
            </header>

            {modeId === "top-tracks" || modeId === "your-library" ? (
              <div className="generator-field">
                <span className="generator-label">Time period</span>
                <div className="generator-chips">
                  {generatorPeriods.map((option) => (
                    <button
                      key={option}
                      type="button"
                      className={option === period ? "generator-chip selected" : "generator-chip"}
                      onClick={() => setPeriod(option)}
                    >
                      {option}
                    </button>
                  ))}
                </div>
              </div>
            ) : null}

            {modeId === "similar-tracks" || modeId === "similar-artists" ? (
              <label className="text-field">
                <span className="text-field-label">
                  {modeId === "similar-tracks" ? "Starting track" : "Starting artist"}
                </span>
                <input
                  value={seed}
                  placeholder={modeId === "similar-tracks" ? "Enter a track name" : "Enter an artist name"}
                  onChange={(event) => setSeed(event.target.value)}
                />
              </label>
            ) : null}

            {modeId === "genre-tag" ? (
              <div className="generator-field">
                <label className="text-field">
                  <span className="text-field-label">Describe the sound</span>
                  <input
                    value={tag}
                    placeholder="e.g. atmospheric electronic, indie rock…"
                    onChange={(event) => setTag(event.target.value)}
                  />
                </label>
                <div className="generator-chips">
                  {generatorTags.map((option) => (
                    <button
                      key={option}
                      type="button"
                      className="generator-tag"
                      onClick={() => setTag(option)}
                    >
                      {option}
                    </button>
                  ))}
                </div>
              </div>
            ) : null}

            {modeId === "recently-played" ? (
              <p className="generator-note">Builds around music you've played recently.</p>
            ) : null}
            {modeId === "personal-mix" ? (
              <p className="generator-note">
                A balanced mix combining familiar favourites and new discoveries.
              </p>
            ) : null}
            {modeId === "recommendations" ? (
              <p className="generator-note">Creates a focused recommendation set.</p>
            ) : null}
            {modeId === "never-heard" ? (
              <p className="generator-note">Prioritizes unfamiliar music beyond your usual rotation.</p>
            ) : null}

            <div className="generator-field">
              <span className="generator-label">Track count · {trackCount}</span>
              <input
                type="range"
                className="generator-slider"
                min={5}
                max={35}
                step={1}
                value={trackCount}
                aria-label="Track count"
                style={{ "--value": trackCount } as CSSProperties}
                onChange={(event) => setTrackCount(Number(event.target.value))}
              />
            </div>

            {generating ? (
              <GenerationProgressCard message="Building preview…" />
            ) : (
              <button
                type="button"
                className="btn btn-filled generator-generate"
                onClick={generate}
              >
                <Icon name="auto-awesome" size={18} filled />
                Generate preview
              </button>
            )}
          </section>

          {preview ? (
            <LiquidGlassCard className="generator-preview" shape={22}>
              <h3>Generated preview</h3>
              <p className="generator-preview-sub">
                {mode.title} · {period} · {preview.length} tracks
              </p>

              {preview.length === 0 ? (
                <p className="generator-note">
                  Nothing matched this mode yet. Listen to a few tracks, connect YouTube Music, or try another seed.
                </p>
              ) : (
                <div className="generator-preview-list">
                  {preview.slice(0, 8).map((track) => (
                    <button
                      key={track.id}
                      type="button"
                      className="generator-preview-row"
                      onClick={() => playQueue(preview, preview.indexOf(track), `${mode.title} mix`)}
                    >
                      <Artwork seed={track.seed} radius="8px" style={{ width: 40, height: 40 }} />
                      <span className="generator-preview-text">
                        <span className="generator-preview-title truncate">{track.title}</span>
                        <span className="generator-preview-artist truncate">{track.artist}</span>
                      </span>
                    </button>
                  ))}
                  {preview.length > 8 ? (
                    <span className="generator-preview-more">+ {preview.length - 8} more</span>
                  ) : null}
                </div>
              )}

              {savedMessage ? <p className="generator-saved">{savedMessage}</p> : null}

              <div className="generator-preview-actions">
                <button
                  type="button"
                  className="btn btn-filled"
                  disabled={preview.length === 0}
                  onClick={() => {
                    const created = createPlaylist(
                      `${mode.title} · ${new Date().toLocaleDateString()}`,
                      preview.map((track) => track.id),
                    );
                    if (!created) {
                      setSavedMessage("Nothing to save.");
                      return;
                    }
                    setSavedMessage(`Saved “${created.name}” to Playlists.`);
                    toast(`Saved “${created.name}” to Playlists`);
                  }}
                >
                  Save playlist
                </button>
                <button type="button" className="btn btn-outlined" onClick={() => setPreview(null)}>
                  Edit options
                </button>
              </div>
          </LiquidGlassCard>
        ) : null}

          <p className="generator-footnote">
            Generated locally from the bundled preview catalogue · the desktop app calls the
            backend generator.
          </p>
        </div>
      </div>
    </div>
  );
}
