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
