import { useState } from "react";
import { ExpressiveHeader, HeaderAction } from "../components/ExpressiveHeader";
import { GroupRow, groupPositionFor } from "../components/GroupRow";
import type { IconName } from "../components/Icon";
import { useNavigation } from "../state/navigation";
import { SettingsSection, type SettingsSectionId } from "./SettingsSections";
import "./SettingsScreen.css";

const SECTIONS: { id: SettingsSectionId; subtitle: string; icon: IconName }[] = [
  { id: "Appearance", subtitle: "Theme, colour and materials", icon: "palette" },
  { id: "Engine & account", subtitle: "YouTube Music, quality and storage", icon: "account-circle" },
  { id: "Playback", subtitle: "Gapless, crossfade and autoplay", icon: "play-arrow" },
  { id: "Audio", subtitle: "Output and loudness", icon: "graphic-eq" },
  { id: "Lyrics", subtitle: "Scrolling and translation", icon: "format-quote" },
  { id: "Downloads", subtitle: "Quality and storage", icon: "download" },
  { id: "AutoEQ", subtitle: "Headphone compensation", icon: "tune" },
  { id: "Modules", subtitle: "Optional Last.fm modules", icon: "extension" },
  { id: "Imports", subtitle: "Bring your playlists", icon: "cloud-download" },
  { id: "Excluded songs", subtitle: "Hide tracks from browsing", icon: "block" },
  { id: "Home sections", subtitle: "Reorder Home shelves", icon: "home" },
  { id: "About", subtitle: "Version and credits", icon: "info" },
];

/**
 * Settings — port of `SettingsPortScreen`: the section hub with settings search,
 * and one detail body per section (`SettingsSection`). Back unwinds detail →
 * hub → previous route, like the Compose header.
 */
export function SettingsScreen() {
  const { pop, push } = useNavigation();
  const [section, setSection] = useState<SettingsSectionId | null>(null);
  const [searchOpen, setSearchOpen] = useState(false);
  const [query, setQuery] = useState("");

  const needle = query.trim().toLowerCase();
  const visible = needle
    ? SECTIONS.filter((entry) => entry.id.toLowerCase().includes(needle))
    : SECTIONS;

  return (
    <div className="settings-screen">
      <div className="settings-inner">
        <ExpressiveHeader
          title={section ?? "Settings"}
          onBack={() => (section ? setSection(null) : pop())}
          actions={
            <HeaderAction
              icon={searchOpen ? "close" : "search"}
              label={searchOpen ? "Clear settings search" : "Search settings"}
              onClick={() => {
                setSearchOpen((value) => !value);
                if (searchOpen) setQuery("");
              }}
            />
          }
        />

        {searchOpen ? (
          <div className="settings-search">
            <input
              value={query}
              placeholder="Search settings"
              aria-label="Search settings"
              onChange={(event) => setQuery(event.target.value)}
            />
          </div>
        ) : null}

        <div className="settings-scroll">
          {section ? (
            <SettingsSection
              section={section}
              onOpenAuth={() => push("auth")}
            />
          ) : (
            <div className="settings-sections">
              {visible.map((entry, index) => (
                <GroupRow
                  key={entry.id}
                  icon={entry.icon}
                  title={entry.id}
                  subtitle={entry.subtitle}
                  position={groupPositionFor(index, visible.length)}
                  onClick={() => setSection(entry.id)}
                />
              ))}
              {visible.length === 0 ? (
                <p className="settings-empty">No settings match “{query.trim()}”.</p>
              ) : null}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
