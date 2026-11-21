import { useState } from "react";
import { SwitchRow, ActionRow, Segmented, SectionLabel, SettingChip } from "./SettingsControls";
import {
  AddonDialog,
  EqualizerDialog,
  LastFmDialog,
  ManageDownloadsDialog,
  ModulesDialog,
  StorageDialog,
} from "./SettingsDetailDialogs";
import { tracks } from "../data/catalogue";
import { shelves } from "../data/feed";
import { Icon, type IconName } from "../components/Icon";
import type { Shelf } from "../data/types";
import { useLibrary } from "../state/library";
import { useUi } from "../state/ui";
import { useTheme } from "../theme/ThemeProvider";

const ACCENT_PRESETS = [
  { name: "Crimson", hex: "#E03030" },
  { name: "Violet", hex: "#7C4DFF" },
  { name: "Ocean", hex: "#2196C6" },
  { name: "Sage", hex: "#6B9E6B" },
  { name: "Amber", hex: "#E0A030" },
  { name: "Rose", hex: "#E0507A" },
];

const IMPORT_SOURCES = ["Playlist URL", "YouTube Music", "CSV file", "Text list"];

export type SettingsSectionId =
  | "Appearance"
  | "Engine & account"
  | "Playback"
  | "Audio"
  | "Lyrics"
  | "Downloads"
  | "AutoEQ"
  | "Modules"
  | "Imports"
  | "Excluded songs"
  | "Home sections"
  | "About";

/**
 * Settings detail body — port of the `when (section)` branches in
 * `SettingsPortScreen` plus the independent `SettingsDetailPort` pages.
 *
 * Theme and audio preferences write the real local stores. Anything that needs
 * the native bridge (Spotify, AutoEQ import, playlist import) says so.
 */
export function SettingsSection({
  section,
  onOpenAuth,
}: {
  section: SettingsSectionId;
  onOpenAuth: () => void;
}) {
  const { settings: theme, update: updateTheme } = useTheme();
  const { settings, updateSettings, toast } = useUi();

  const [autoplay, setAutoplay] = useState(true);
  const [autoLyrics, setAutoLyrics] = useState(true);
  const [translatedLyrics, setTranslatedLyrics] = useState(false);
  const [wifiOnly, setWifiOnly] = useState(true);
  const [autoEq, setAutoEq] = useState(false);
  const [moduleLyrics, setModuleLyrics] = useState(true);
  const [moduleScrobble, setModuleScrobble] = useState(false);
  const [excluded, setExcluded] = useState<string[]>([]);
  const [importSource, setImportSource] = useState(IMPORT_SOURCES[0]);
  const [explicitHidden, setExplicitHidden] = useState(false);
  const [addonOpen, setAddonOpen] = useState(false);
  const [storageOpen, setStorageOpen] = useState(false);
  const [lastFmOpen, setLastFmOpen] = useState(false);
  const [equalizerOpen, setEqualizerOpen] = useState(false);
  const [modulesOpen, setModulesOpen] = useState(false);
  const [downloadsOpen, setDownloadsOpen] = useState(false);

  // Preview-only controls mirroring Compose SettingsPortScreen. These have no
  // native bridge in the UI port, so they are local component state.
  const [canvasProvider, setCanvasProvider] = useState("AUTO");
  const [canvasLayout, setCanvasLayout] = useState("FULL_BLEED");
  const [canvasFallback, setCanvasFallback] = useState("ARTWORK");
  const [canvasGradientBlur, setCanvasGradientBlur] = useState(true);
  const [canvasArtistHeaders, setCanvasArtistHeaders] = useState(false);
  const [preferSpotifyCanvas, setPreferSpotifyCanvas] = useState(false);
  const [spotifyConnected, setSpotifyConnected] = useState(false);
  const [debugWebView, setDebugWebView] = useState(false);
  const [waveVisualizer, setWaveVisualizer] = useState("HYBRID");
  const [crossfade, setCrossfade] = useState(false);
  const [addonUrl, setAddonUrl] = useState("");
  const [addonSecret, setAddonSecret] = useState("");
  const [addonHealth, setAddonHealth] = useState<string | null>(null);
  const [quality, setQuality] = useState("AUTO");
  const [wasapiExclusive, setWasapiExclusive] = useState(false);
  const [artworkSource, setArtworkSource] = useState("ARTWORK");

  switch (section) {
    case "Appearance":
      return (
        <div className="settings-stack">
          <Segmented
            label="Theme mode"
            value={theme.themeMode}
            onChange={(value) => updateTheme({ themeMode: value })}
            options={[
              { value: "system", label: "System" },
              { value: "light", label: "Light" },
              { value: "dark", label: "Dark" },
            ]}
          />

          <SwitchRow
            title="LastWave Signature theme"
            subtitle="Electric lime and deep teal brand palette"
            icon="settings"
            checked={theme.accentMode === "lastwave"}
            onChange={(checked) => updateTheme({ accentMode: checked ? "lastwave" : "custom" })}
          />

          <SectionLabel>Colour style</SectionLabel>
          <Segmented
            value={theme.accentMode === "monochrome" ? "mono" : theme.accentMode === "dynamic" ? "dynamic" : "manual"}
            onChange={(value) =>
              updateTheme({
                accentMode: value === "mono" ? "monochrome" : value === "dynamic" ? "dynamic" : "custom",
              })
            }
            options={[
              { value: "manual", label: "Manual" },
              { value: "dynamic", label: "Dynamic" },
              { value: "mono", label: "Mono" },
            ]}
          />

          <SectionLabel>Accent presets</SectionLabel>
          <div className="settings-presets">
            {ACCENT_PRESETS.map((preset) => {
              const selected =
                theme.accentMode === "custom" && theme.accentHex.toLowerCase() === preset.hex.toLowerCase();
              return (
                <button
                  key={preset.hex}
                  type="button"
                  className={selected ? "settings-preset selected" : "settings-preset"}
                  onClick={() => updateTheme({ accentMode: "custom", accentHex: preset.hex })}
                >
                  <span className="settings-swatch" style={{ background: preset.hex }} />
                  <span className="settings-preset-name">{preset.name}</span>
                </button>
              );
            })}
          </div>

          <label className="settings-custom-colour">
            <span>Custom colour</span>
            <input
              type="color"
              value={theme.accentHex}
              aria-label="Custom accent colour"
              onChange={(event) =>
                updateTheme({ accentMode: "custom", accentHex: event.target.value.toUpperCase() })
              }
            />
          </label>

          <SwitchRow
            title="AMOLED black"
            subtitle="Use true black surfaces where possible"
            checked={theme.amoled}
            onChange={(checked) => updateTheme({ amoled: checked })}
          />
          <SwitchRow
            title="Liquid glass"
            subtitle="Use translucent colour-tinted glass surfaces and edge highlights"
            icon="tune"
            checked={theme.liquidGlassEnabled}
            onChange={(checked) => updateTheme({ liquidGlassEnabled: checked })}
          />
          <SwitchRow
            title="Dynamic Now Playing theme"
            subtitle="Derive the Dynamic accent from the current cover art"
            icon="palette"
            checked={theme.dynamicNowPlayingTheme}
            onChange={(checked) => updateTheme({ dynamicNowPlayingTheme: checked })}
          />
          <SwitchRow
            title="Application font"
            subtitle="Use the bundled Google Sans Flex typeface"
            checked={theme.useCustomFont}
            onChange={(checked) => updateTheme({ useCustomFont: checked })}
          />
          <SwitchRow
            title="Material 3 navigation bar"
            subtitle="Use the full-width bottom bar instead of the floating dock"
            checked={theme.md3NavBar}
            onChange={(checked) => updateTheme({ md3NavBar: checked })}
          />
          <SwitchRow
            title="Motion artwork (canvas)"
            subtitle="Play Apple/TIDAL/community clips in the expanded player"
            icon="play-arrow"
            checked={settings.canvasEnabled}
            onChange={(checked) => updateSettings({ canvasEnabled: checked })}
          />
          {settings.canvasEnabled ? (
            <>
              <SectionLabel>Motion artwork source</SectionLabel>
              <div className="settings-chips">
                {[
                  { id: "AUTO", label: "Automatic" },
                  { id: "APPLE", label: "Apple Music" },
                  { id: "TIDAL", label: "TIDAL" },
                  { id: "COMMUNITY", label: "Community" },
                  { id: "SPOTIFY", label: "Spotify" },
                ].map((p) => (
                  <SettingChip key={p.id} label={p.label} selected={canvasProvider === p.id} onClick={() => setCanvasProvider(p.id)} />
                ))}
              </div>

              <SectionLabel>Motion artwork layout</SectionLabel>
              <div className="settings-chips">
                {[
                  { id: "FULL_BLEED", label: "Full screen" },
                  { id: "COVER_ONLY", label: "Cover only" },
                ].map((l) => (
                  <SettingChip key={l.id} label={l.label} selected={canvasLayout === l.id} onClick={() => setCanvasLayout(l.id)} />
                ))}
              </div>

              <SwitchRow
                title="Gradient blur on canvas"
                subtitle="Blend the clip's bottom edge into the ambient colour gradients"
                icon="palette"
                checked={canvasGradientBlur}
                onChange={setCanvasGradientBlur}
              />

              <SectionLabel>Canvas fallback background</SectionLabel>
              <div className="settings-chips">
                {[
                  { id: "ARTWORK", label: "Artwork" },
                  { id: "YOUTUBE", label: "YouTube thumbnail" },
                  { id: "NONE", label: "None" },
                ].map((f) => (
                  <SettingChip key={f.id} label={f.label} selected={canvasFallback === f.id} onClick={() => setCanvasFallback(f.id)} />
                ))}
              </div>

              <SwitchRow
                title="Artist page motion"
                subtitle="Play motion artwork in the artist page header"
                icon="person"
                checked={canvasArtistHeaders}
                onChange={setCanvasArtistHeaders}
              />
              <SwitchRow
                title="Prefer Spotify Canvas"
                subtitle={spotifyConnected ? "Ask Spotify before the account-free providers" : "Connect Spotify below to enable its canvas source"}
                icon="play-arrow"
                checked={preferSpotifyCanvas}
                onChange={setPreferSpotifyCanvas}
              />
              <ActionRow
                title="Spotify Canvas account"
                subtitle={spotifyConnected ? "Connected · tap to disconnect" : "Sign in to unlock Spotify Canvas loops"}
                onClick={() => {
                  setSpotifyConnected((v) => !v);
                  toast(spotifyConnected ? "Spotify Canvas disconnected" : "Spotify sign-in needs the native bridge");
                }}
              />
              {spotifyConnected ? (
                <ActionRow title="Sign in again" subtitle="Replace the stored Spotify session with a fresh sp_dc" onClick={() => toast("Spotify sign-in needs the native bridge")} />
              ) : null}
            </>
          ) : null}

          <SwitchRow
            title="History browser (debug)"
            subtitle="Show the hidden YouTube browser used to write watch history"
            icon="info"
            checked={debugWebView}
            onChange={setDebugWebView}
          />

          <SectionLabel>Wave visualiser</SectionLabel>
          <Segmented
            value={waveVisualizer}
            onChange={setWaveVisualizer}
            options={[
              { value: "CLASSIC", label: "Classic" },
              { value: "SPECTRUM", label: "Spectrum" },
              { value: "HYBRID", label: "Hybrid" },
            ]}
          />
          <p className="settings-note">
            Classic is the plain travelling wave. Spectrum maps live audio bands across the seek bar. Hybrid combines the wave with mirrored spectrum bars.
          </p>
        </div>
      );

    case "Engine & account":
      return (
        <div className="settings-stack">
          <ActionRow
            title="Sign in to YouTube Music"
            subtitle="Unlock home shelves, library and likes"
            onClick={onOpenAuth}
          />
          <SwitchRow
            title="Sync listening history"
            subtitle="Write completed plays to your YouTube Music history"
            checked={settings.scrobbleLastFm}
            onChange={(checked) => updateSettings({ scrobbleLastFm: checked })}
          />
          <Segmented
            label="Streaming quality"
            value={settings.audioQuality}
            onChange={(value) => updateSettings({ audioQuality: value })}
            options={[
              { value: "auto", label: "Auto" },
              { value: "lossless", label: "Lossless" },
              { value: "high", label: "High" },
              { value: "normal", label: "Normal" },
            ]}
          />
          <ActionRow
            title="Last.fm account"
            subtitle="API key, web authorisation and scrobbling"
            onClick={() => setLastFmOpen(true)}
          />
          <ActionRow
            title="Lossless addon"
            subtitle="Addon endpoint, signing secret and connection test"
            onClick={() => setAddonOpen(true)}
          />
          <ActionRow
            title="Storage"
            subtitle="Download folder and FFmpeg path"
            onClick={() => setStorageOpen(true)}
          />

          <SectionLabel>Lossless addon</SectionLabel>
          <label className="text-field">
            <input
              aria-label="Addon base URL"
              value={addonUrl}
              placeholder="Addon base URL"
              onChange={(event) => setAddonUrl(event.target.value)}
            />
          </label>
          <label className="text-field">
            <input
              aria-label="Addon signing secret (optional)"
              value={addonSecret}
              placeholder="Addon signing secret (optional)"
              onChange={(event) => setAddonSecret(event.target.value)}
            />
          </label>
          <div className="settings-inline-actions">
            <button type="button" className="btn btn-filled" onClick={() => {
              setAddonHealth(addonUrl.trim() ? "Not checked yet" : "Not configured");
              toast("Addon health check needs the native transport");
            }}>
              Check connection
            </button>
            <span className="settings-note">{addonHealth ?? "Not checked yet"}</span>
          </div>

          <SectionLabel>Stream quality</SectionLabel>
          {[
            { id: "AUTO", label: "Automatic" },
            { id: "LOSSLESS", label: "Lossless" },
            { id: "HIGH", label: "High" },
            { id: "NORMAL", label: "Normal" },
          ].map((q) => (
            <button key={q.id} type="button" className="setting-select-row" onClick={() => setQuality(q.id)}>
              <span>{q.label}</span>
              {quality === q.id ? <Icon name="check" size={18} /> : null}
            </button>
          ))}
          <SwitchRow
            title="WASAPI exclusive output"
            subtitle="Bypass the Windows mixer when the device allows it"
            icon="graphic-eq"
            checked={wasapiExclusive}
            onChange={setWasapiExclusive}
          />

          <SectionLabel>Artwork</SectionLabel>
          <div className="settings-chips">
            {["ARTWORK", "YOUTUBE", "NONE"].map((source) => (
              <SettingChip key={source} label={source} selected={artworkSource === source} onClick={() => setArtworkSource(source)} />
            ))}
          </div>

          <ActionRow
            title="Addon library"
            subtitle={addonUrl || "Not configured"}
            onClick={() => setAddonOpen(true)}
          />
          <ActionRow
            title="Download folder"
            subtitle="Not configured"
            onClick={() => setStorageOpen(true)}
          />
          <ActionRow
            title="Last.fm"
            subtitle="Not connected"
            onClick={() => setLastFmOpen(true)}
          />
          <p className="settings-note">These settings are read by the playback engine directly.</p>

          <LastFmDialog open={lastFmOpen} onClose={() => setLastFmOpen(false)} />
          <AddonDialog open={addonOpen} onClose={() => setAddonOpen(false)} />
          <StorageDialog open={storageOpen} onClose={() => setStorageOpen(false)} />
        </div>
      );

    case "Playback":
      return (
        <div className="settings-stack">
          <SwitchRow
            title="Gapless playback"
            subtitle="Reduce silence between consecutive tracks"
            checked={settings.gapless}
            onChange={(checked) => updateSettings({ gapless: checked })}
          />
          <SwitchRow
            title="Crossfade"
            subtitle="Blend the end of one track into the next"
            checked={crossfade}
            onChange={setCrossfade}
          />
          <SwitchRow
            title="Autoplay"
            subtitle="Continue with similar music when the queue ends"
            checked={autoplay}
            onChange={setAutoplay}
          />
          <SwitchRow
            title="Show explicit badges"
            subtitle="Mark explicit tracks in lists and the player"
            checked={settings.showExplicit}
            onChange={(checked) => updateSettings({ showExplicit: checked })}
          />
          <SwitchRow
            title="Reduce motion"
            subtitle="Fewer transitions and spring animations"
            checked={settings.reduceMotion}
            onChange={(checked) => updateSettings({ reduceMotion: checked })}
          />
          <label className="settings-range-field">
            <span className="settings-range-label">Crossfade · {settings.crossfadeMs} ms</span>
            <input
              type="range"
              min={0}
              max={12000}
              step={500}
              value={settings.crossfadeMs}
              onChange={(event) => updateSettings({ crossfadeMs: Number(event.target.value) })}
            />
          </label>
          <p className="settings-note">Playback options are presentation previews; no playback engine is connected.</p>
        </div>
      );

    case "Audio":
      return (
        <div className="settings-stack">
          <Segmented
            label="Output mode"
            value={settings.preferredOutput}
            onChange={(value) => updateSettings({ preferredOutput: value })}
            options={[
              { value: "exclusive", label: "Exclusive" },
              { value: "shared", label: "Shared" },
            ]}
          />
          <SwitchRow
            title="Volume normalization"
            subtitle="Not implemented by the desktop engine yet"
            checked={settings.normalizeVolume}
            onChange={(checked) => updateSettings({ normalizeVolume: checked })}
          />
          <ActionRow
            title="Equalizer"
            subtitle="Shape the output with the parametric EQ"
            onClick={() => setEqualizerOpen(true)}
          />
          <ActionRow
            title="Signal path"
            subtitle="Inspect the active decode and output chain"
            onClick={() => toast("Signal path is part of the expanded player overlays")}
          />
          <p className="settings-note">
            The signal-path dialog in the player shows the live endpoint format.
          </p>
          <EqualizerDialog open={equalizerOpen} onClose={() => setEqualizerOpen(false)} />
        </div>
      );

    case "Lyrics":
      return (
        <div className="settings-stack">
          <Segmented
            label="Lyrics provider"
            value={settings.lyricsProvider}
            onChange={(value) => updateSettings({ lyricsProvider: value })}
            options={[
              { value: "local", label: "Local files" },
              { value: "online", label: "Online" },
            ]}
          />
          <SwitchRow
            title="Auto-open lyrics"
            subtitle="Open the lyrics view when a track starts"
            checked={autoLyrics}
            onChange={setAutoLyrics}
          />
          <SwitchRow
            title="Translated lyrics"
            subtitle="Show a translation below the original lines"
            checked={translatedLyrics}
            onChange={setTranslatedLyrics}
          />
          <ActionRow
            title="Refresh current lyrics"
            subtitle="Re-fetch for the playing track"
            onClick={() => toast("Refreshing lyrics needs the native lyrics module")}
          />
        </div>
      );

    case "Downloads":
      return (
        <div className="settings-stack">
          <Segmented
            label="Download quality"
            value={settings.downloadQuality}
            onChange={(value) => updateSettings({ downloadQuality: value })}
            options={[
              { value: "normal", label: "Normal" },
              { value: "high", label: "High" },
              { value: "lossless", label: "Lossless" },
            ]}
          />
          <SwitchRow
            title="Download over Wi-Fi only"
            subtitle="Avoid using a metered connection"
            checked={wifiOnly}
            onChange={setWifiOnly}
          />
          <ActionRow
            title="Download folder"
            subtitle="The native setting controls where files are written"
            onClick={() => toast("The download folder is a native setting; it is not connected here")}
          />
          <ActionRow
            title="Manage downloads"
            subtitle="View queued and completed downloads"
            onClick={() => setDownloadsOpen(true)}
          />
          <ManageDownloadsDialog open={downloadsOpen} onClose={() => setDownloadsOpen(false)} />
          <p className="settings-note">Download manager is a local UI preview; no files are downloaded.</p>
        </div>
      );

    case "AutoEQ":
      return (
        <div className="settings-stack">
          <SwitchRow
            title="Enable AutoEQ"
            subtitle="Apply a headphone compensation profile"
            checked={autoEq}
            onChange={setAutoEq}
          />
          <ActionRow
            title="Import AutoEQ profile"
            subtitle="Load a measurement CSV or parametric filter set"
            onClick={() => toast("AutoEQ import needs the native audio engine")}
          />
          <p className="settings-note">
            AutoEQ profiles are processed by the native audio engine, which is not part of this
            UI-only port.
          </p>
        </div>
      );

    case "Modules":
      return (
        <div className="settings-stack">
          <SwitchRow
            title="Lyrics module"
            subtitle="Lyrics provider is not ported to desktop yet"
            checked={moduleLyrics}
            onChange={setModuleLyrics}
          />
          <SwitchRow
            title="Scrobbling module (Last.fm)"
            subtitle="Scrobbling and listening statistics"
            checked={moduleScrobble}
            onChange={setModuleScrobble}
          />
          <ActionRow
            title="Last.fm connection"
            subtitle="API key, secret and scrobble toggle"
            onClick={() => setModulesOpen(true)}
          />
          <ModulesDialog open={modulesOpen} onClose={() => setModulesOpen(false)} />
          <p className="settings-note">
            Optional modules run inside the desktop backend; this build only renders their switches.
          </p>
        </div>
      );

    case "Imports":
      return (
        <div className="settings-stack">
          <SectionLabel>Import source</SectionLabel>
          <div className="settings-chips">
            {IMPORT_SOURCES.map((source) => (
              <SettingChip
                key={source}
                label={source}
                selected={source === importSource}
                onClick={() => setImportSource(source)}
              />
            ))}
          </div>
          <label className="text-field">
            <span className="text-field-label">{importSource}</span>
            <input placeholder="https://music.youtube.com/playlist?list=…" />
          </label>
          <button
            type="button"
            className="btn btn-filled settings-stretch"
            onClick={() => toast("Resolving an import needs the native playlist transport")}
          >
            Start import
          </button>
          <p className="settings-note">
            Importing is a backend job in the desktop app; this build does not fetch playlists.
          </p>
        </div>
      );

    case "Excluded songs":
      return (
        <div className="settings-stack">
          <SwitchRow
            title="Hide explicit tracks"
            subtitle="Exclude tracks marked explicit from browsing"
            checked={explicitHidden}
            onChange={setExplicitHidden}
          />
          <p className="settings-note">
            Hidden tracks are skipped by radio, autoplay and generated mixes.
          </p>
          {tracks.slice(0, 10).map((track) => (
            <SwitchRow
              key={track.id}
              title={track.title}
              subtitle={track.artist}
              checked={excluded.includes(track.id)}
              onChange={(checked) =>
                setExcluded((current) =>
                  checked ? [...current, track.id] : current.filter((id) => id !== track.id),
                )
              }
            />
          ))}
        </div>
      );

    case "Home sections":
      return (
        <HomeSectionsEditor shelves={shelves} />
      );

    case "About":
      return (
        <div className="settings-stack">
          <ActionRow
            title="LastWave for Windows"
            subtitle="UI Port · 0.1.0"
            onClick={() => toast("Build 0.1.0 · UI port")}
          />
          <ActionRow
            title="Keyboard shortcuts"
            subtitle="See every transport and navigation shortcut"
            onClick={() => toast("Keyboard shortcuts are listed in the desktop shell")}
          />
          <ActionRow
            title="Credits"
            subtitle="Compose UI ported faithfully to React"
            onClick={() => toast("Original Compose desktop UI by LastWave")}
          />
          <p className="settings-note">
            A native Compose Desktop build connected to the YouTube Music, addon and local playback engines.
          </p>
        </div>
      );

    default:
      return null;
  }
}

const HOME_ICONS: Record<string, IconName> = {
  quick_picks: "home",
  discover: "explore",
  new_releases: "new-releases",
  charts: "bar-chart",
  podcasts: "smart-display",
  friends: "account-circle",
};

function sectionIcon(id: string): IconName {
  return HOME_ICONS[id] ?? "home";
}

/**
 * Home section editor — port of the Compose "Home sections" branch: visibility
 * counts, Show all/Reset, drag-handle rows with pin, reorder arrows and a
 * visibility switch. Reorder state is local to this preview window.
 */
function HomeSectionsEditor({ shelves }: { shelves: Shelf[] }) {
  const library = useLibrary();
  const { toast } = useUi();
  const [order, setOrder] = useState(() => shelves.map((shelf) => shelf.id));
  const [resetTick, setResetTick] = useState(0);

  const ordered = shelves
    .slice()
    .sort((a, b) => order.indexOf(a.id) - order.indexOf(b.id));
  const hiddenCount = ordered.filter((shelf) => library.isSectionHidden(shelf.id)).length;

  const move = (id: string, direction: -1 | 1) => {
    setOrder((current) => {
      const next = [...current];
      const from = next.indexOf(id);
      const to = from + direction;
      if (from < 0 || to < 0 || to >= next.length) return current;
      const [item] = next.splice(from, 1);
      next.splice(to, 0, item);
      library.saveHomeSections(next);
      return next;
    });
  };

  return (
    <div className="settings-stack">
      <div className="settings-home-head">
        <div>
          <h3>Home sections</h3>
          <p>
            {ordered.length - hiddenCount} of {ordered.length} sections visible
          </p>
        </div>
        <button
          type="button"
          className="setting-chip"
          disabled={hiddenCount === 0}
          onClick={() => {
            ordered.forEach((shelf) => {
              if (library.isSectionHidden(shelf.id)) library.toggleSectionHidden(shelf.id);
            });
          }}
        >
          <Icon name="check" size={16} />
          Show all
        </button>
        <button
          type="button"
          className="setting-chip"
          onClick={() => {
            setOrder(shelves.map((shelf) => shelf.id));
            library.saveHomeSections(shelves.map((shelf) => shelf.id));
            shelves.forEach((shelf) => {
              if (library.isSectionHidden(shelf.id)) library.toggleSectionHidden(shelf.id);
              if (library.isSectionPinned(shelf.id)) library.toggleSectionPinned(shelf.id);
            });
            setResetTick((value) => value + 1);
            toast("Home sections reset to the default order");
          }}
        >
          Reset
        </button>
      </div>

      <p className="settings-note">
        Reorder sections, pin favourites to the top, and toggle visibility for both LastWave and YouTube Music shelves. The same layout is used by the Home tab.
      </p>

      {ordered.map((shelf, index) => {
        const hidden = library.isSectionHidden(shelf.id);
        const pinned = library.isSectionPinned(shelf.id);
        return (
          <div
            key={`${shelf.id}-${resetTick}`}
            className={pinned ? "settings-home-row pinned" : "settings-home-row"}
          >
            <Icon name="drag-indicator" size={20} className="settings-home-handle" />
            <span className="settings-home-badge">
              <Icon name={sectionIcon(shelf.id)} size={18} />
            </span>
            <span className="settings-home-text">
              <span className="settings-home-title">{shelf.title}</span>
              <span className="settings-home-sub">
                {shelf.entries.length} items {pinned ? "· pinned" : ""}
              </span>
            </span>
            <button
              type="button"
              className={pinned ? "settings-home-icon accent" : "settings-home-icon"}
              aria-label={pinned ? "Unpin" : "Pin to top"}
              aria-pressed={pinned}
              onClick={() => library.toggleSectionPinned(shelf.id)}
            >
              <Icon name="push-pin" size={18} />
            </button>
            <div className="settings-home-move">
              <button
                type="button"
                className="settings-home-icon"
                aria-label="Move up"
                disabled={index === 0}
                onClick={() => move(shelf.id, -1)}
              >
                <Icon name="keyboard-arrow-up" size={18} />
              </button>
              <button
                type="button"
                className="settings-home-icon"
                aria-label="Move down"
                disabled={index === ordered.length - 1}
                onClick={() => move(shelf.id, 1)}
              >
                <Icon name="keyboard-arrow-down" size={18} />
              </button>
            </div>
            <span
              className={hidden ? "setting-switch" : "setting-switch on"}
              role="switch"
              tabIndex={0}
              aria-checked={!hidden}
              aria-label={`Show ${shelf.title}`}
              onClick={() => library.toggleSectionHidden(shelf.id)}
              onKeyDown={(event) => {
                if (event.key === "Enter" || event.key === " ") {
                  event.preventDefault();
                  library.toggleSectionHidden(shelf.id);
                }
              }}
            >
              <span className="setting-switch-thumb" />
            </span>
          </div>
        );
      })}
    </div>
  );
}
