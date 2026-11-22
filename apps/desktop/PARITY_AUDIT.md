# Compose UI port parity audit

Scope: `desktop/src/main/kotlin/com/lastwave/desktop/port/ui` (49 files) mapped to
`desktop/desktop-next/apps/desktop/src`.

## File mapping

| Compose port/ui file | React counterpart | Status |
| --- | --- | --- |
| AdaptiveLayoutPort | `lib/cardSizing.ts`, `styles/responsive.css` | wired |
| AdaptiveShelfRow | `components/AdaptiveShelfRow.tsx` | wired in feed |
| AndroidWavySeekBarPort | `components/WavySeekBar.tsx` | wired |
| ArtworkImagePort / ArtworkTilePort / PlaylistCoverPort | `components/Artwork.tsx` | wired |
| CardSizingPort | `lib/cardSizing.ts` | wired |
| ConnectedButtonGroupPort | `screens/SettingsControls.tsx` Segmented | wired |
| DesktopShell | `shell/DesktopShell.tsx` | wired |
| DetailScreensPort | PlaylistDetail / Artist / Album / PodcastShow screens | wired |
| ExpressiveComponentsPort | `components/Expressive*` | ported; unused in Compose port too |
| ExpressiveGroupPort | `components/GroupRow.tsx` | wired |
| ExpressiveHeaderPort | `components/ExpressiveHeader.tsx` | wired |
| ExpressiveMotionPort | `lib/motion.ts`, `ExpressiveMotion.tsx` | ported |
| ExtendedScreens | Discover, Genres, Moods, New Releases, Podcasts, Friends, Generator, Jam, Auth screens | wired |
| FeedAndroidSections | HomeFeedAndroidScreen + components | wired |
| FeedCardVariants | `components/FeedCardVariants.tsx` | ported; dead in Compose port |
| FloatingToolbarPort | `components/FloatingToolbar.tsx` | ported; dead in Compose port |
| FriendsPort | FriendsScreen, FriendProfileScreen | wired |
| GenerationProgressCardPort | `components/GenerationProgressCard.tsx` | wired |
| GlassAction | `components/GlassAction.tsx` | ported; dead in Compose port |
| HomeFeedAndroidScreen | `screens/HomeFeedAndroidScreen.tsx` | wired as feed tab |
| HomeFeedPort | HomeFeedAndroidScreen | legacy Compose variant |
| LastFmHomePort | n/a | Compose backend surface, not routed |
| LiquidGlassCardPort | `components/LiquidGlassCard.tsx` | wired in Generator |
| LyricsToolsPort | `components/LyricsToolsDialog.tsx` | wired in LyricsOverlay |
| MiniPlayerPort | `components/MiniPlayer.tsx` | wired |
| MoodMosaicPort | `components/MoodMosaic.tsx` | wired |
| NowPlayingPort | NowPlayingScene | legacy Compose player, unused |
| NowPlayingScenePort | `components/NowPlayingScene.tsx` | wired |
| OverflowMenuButtonPort | `components/OverflowMenuButton.tsx` | wired in TrackRow |
| PlayerDetailsPort | TrackDetailsDialog, SignalPathDialog | wired |
| PlayerUtilityDialogs | `components/PlayerUtilityDialogs.tsx` | wired |
| PlayingWaveBarsPort | `components/PlayingBars.tsx` | wired |
| PlaylistsScreenPort | `screens/PlaylistsScreen.tsx` | wired |
| PodcastComponentsPort | `components/PodcastCards.tsx` | wired |
| PortLyricsView | `components/LyricsPane.tsx` | wired in LyricsOverlay |
| PrimaryScreens | HomeFeedAndroidScreen, StatsScreen, DiscoverScreen | wired |
| ScreensPort | DownloadsScreen, PlaylistDetailScreen, FriendProfileScreen | wired |
| SearchPortScreen | `screens/SearchScreen.tsx` | wired |
| SettingsDetailPort | `screens/SettingsDetailDialogs.tsx` | wired |
| SettingsPort | SettingsScreen, SettingsSections, SettingsControls | wired |
| SignalPathPortDialog | `components/SignalPathDialog.tsx` | wired |
| TrackActionsPort | `components/TrackActionsButton.tsx` | wired |
| TrackMiniTrayPort | `components/TrackMiniTray.tsx` | wired in feed |
| TrackOverlaysPort | TrackContextMenu, TrackDetailsDialog | wired |
| VolumeSliderPort | `components/VolumeSlider.tsx` | ported; legacy player unused |
| WavySeekBarPort | `components/WavySeekBar.tsx` | wired |
| WobbleOverscrollPort | `components/WobbleOverscroll.tsx` | wired in shell |

## Verified Compose metrics (Playwright computed styles, 1600×900)

| Surface | Compose source | Computed |
| --- | --- | --- |
| Header padding | horizontal 20, top 2, bottom 10 | `2px 20px 10px` |
| Header bottom radius | 24dp | `0 0 24px 24px` |
| Page width | `window-56` capped 1320 (wide), 860 compact | `1320px` @1440/1600, `860px` @1000 |
| Home chips | native controller chip titles | All + 11 reference chips verified via Playwright |
| Home shelves | reference: From your library, Mixes to explore | both headings present in DOM |
| Theme | reference: AMOLED, violet accent | `--md-background #000000`, primary `#cbc3df` |
| Library artwork | reference: multi-image collages | `LibraryCollageCard` used in From your library |
| Player preview | reference: Bad Dream / Stellar, LOSSLESS, 0:48, purple wave | seeded preview track + quality label + animated wave verified in Playwright capture |
| Feed scroll bottom | 112dp | `112px` |
| Chart card | width 380 @≥1120, height 76, radius 14 | `380px`, `76px`, `14px` |
| Stats hero | radius 32, inner 24 | `32px`, `24px` |
| Stats list | radius 28 | `28px` |
| Stats identity | reference: `Malle Jalle` pill + `6h 2m` listen pill | `Malle Jalle`, `6h 2m` |
| Stats snapshot | reference: 1,650 scrobbles / 936 / 596 / 475, `Last.fm · Legend27101` | matches reference |
| Stats now-playing row | compact row, not stretched | `64px` (was `560px` before CSS-scope fix) |
| Search pill | height 46, padding 14 | `46px`, `0 14px` |
| Search chips | padding 7×16 | `7px 16px` |
| Settings switch | 52×32 track, 24px thumb | `52×32`, `24px` |
| Settings segmented | height 44 | `44px` |
| Settings preset | radius 14 | `14px` |

## Verification

- `npm run build --prefix apps/desktop` — passes.
- Playwright route smoke checks cover all 17 routes.
- Dev server: `http://localhost:5173`.

## Per-screen parity fixes (Playwright-verified)

| Agent scope | Commit | Verified changes |
| --- | --- | --- |
| Genres / Moods | `6f9d083` | genre sheet 420px, mosaic cell 88px, labelSmall weights |
| Podcasts / Friends | `9d6004b` | Compose type scale across show/episode/friend rows |
| Detail routes | `b180cc3` | Play buttons 38/36px, list gaps 6/12/10, artist banner rhythm |
| Player / Mini player | `94fa3ca` | NOW PLAYING centred, glass blur 12px/saturate 1.1, dock 8/6 padding, mini 81px |
| Generator / Jam / Auth | `5083943` | 17px mode rows, 50px generate button, 30px auth hero |
| Dialogs / overlays | `69266dc` | dialog title 22/28, lyrics padding 40/18, tray corners 26/20, spec gaps 10px |
| Home chip/section order | `39780d3`, `8787275`, `1e99376` | native chips, greetings, taste tags, quick tiles, section order |
| Home flex geometry | `13fbc65` | hero/quick tiles no longer shrink (`232px` / `188px`) |
| Stats | `74ba39a`, `a5f01fc`, `85c9b9d` | expanded-player CSS scoped to `.np-scene` (fixes 560px Stats row), identity + preview snapshot match native Stats reference |
| Search | `aa9a803` | starts with empty recent-search history, matching a fresh native install; chips + genre order verified |
| Navigation | `cb5678d` | default to floating dock (selected-tab label only) matching native |
| Home quick access | `9a40a9d` | "Liked on YT" uses thumb-up icon (heart reserved for "Liked Songs") |
| Import dialog | `7002baf` | M3 outlined-field labels inside boxes, matching Compose `OutlinedTextField` |
| Downloads | `c95414a` | generic note-tile placeholders + file sizes on the right (Compose `ArtworkTilePort` + `row.size`), replacing gradient art + duration |
| Discover | verified | header, refresh/shuffle actions, row geometry match; Compose uses real artwork URLs so unresolved tiles are note placeholders, port uses deterministic gradients |
| Hero | `4b2c438` | removed decorative signal rings — Compose `InfiniteRadioHeroPort` is a plain vertical gradient with no art layer |
| Genres | `b1f5400` | period control is an icon-only `expand-more` chevron (Compose `HeaderActionIconPort`), not an "Overall" text label |
| Friends | `575dc76` | Maya + Isha rows show "· Following" (Compose `followed` set) — verified against maximized native Friends capture |
| Podcasts | `344e678` | header action uses the podcasts icon (Compose `Icons.Default.Podcasts`), not refresh — source-verified |

New Releases port screen matches `NewReleasesPortScreen` source (play-arrow + shuffle header actions, 52dp rows, title/subtitle/quality badge/actions); native visual capture not completed — native app crashed repeatedly before the route could be reached.

## Source-level parity pass (Compose → React text/label fixes)

A subagent audited Settings / Playlists / Generator / Jam against Compose source. Applied:
- Settings (`4499fa3`): restored Compose captions for Liquid glass, Dynamic accent, canvas, Volume normalization, signal path, downloads, AutoEQ; renamed nav-bar/application-font/scrobbling/last.fm rows; reordered download-quality chips (Normal/High/Lossless); added playback/lyrics-refresh/download captions; `settings`/`edit` icons; check icon on Show all; About copy; revived YouTube Music sign-in + history-sync labels.
- Playlists (`aa3a9b5`): "synced" subtitle, Compose empty-state + import captions, "Import" confirm button, `edit` icon, Compose add-songs caption.
- Generator (`2ba453e`): Compose empty-state caption.
- Jam: no mismatches found.

Then applied the remaining structural gaps (`a053c17`), all verified live in Firefox:
- Appearance: canvas sub-options shown when Motion artwork is on — MOTION ARTWORK SOURCE chips (Automatic/Apple Music/TIDAL/Community/Spotify), MOTION ARTWORK LAYOUT chips (Full screen/Cover only), Gradient blur on canvas, CANVAS FALLBACK BACKGROUND chips (Artwork/YouTube thumbnail/None), Artist page motion, Prefer Spotify Canvas + Spotify account rows; History browser (debug); WAVE VISUALISER segmented (Classic/Spectrum/Hybrid) + Compose caption.
- Engine & account: LOSSLESS ADDON header, addon base URL + signing secret fields, Check connection button + status, STREAM QUALITY option rows, WASAPI exclusive output, ARTWORK chips, Addon library / Download folder / Last.fm rows, Compose caption.
- Playback: Crossfade switch with Compose caption.

Second source-level audit (Search/Downloads/FriendProfile/Moods/New Releases) applied:
- Downloads (`c23ab50`): subtitle uses download dir, Compose empty-state body, single overflow icon opens folder (removed "Remove download"), rows non-clickable (Compose rows have no `clickable`).
- FriendProfile (`062f5a6`): removed follow button and "Listening now" badge — Compose hero has only avatar/name/status.
- Moods (`2b5f8ba`): removed non-Compose "Pick a mood" hint; added "Nothing playable in this category right now." empty-category caption.
- Search (`b3d6729`): empty state uses search icon + title only (no body/extra button), per Compose.
Third pass — all deferred items now implemented from Compose source:
- Search (`249660b`): featured `TopResultCardPort` with TOP SONG/PODCAST/ARTIST/ALBUM/PLAYLIST labels (first result, rows follow; users tab has no top card), follow/unfollow icon buttons on user rows, track-actions menu on result rows. Verified headless: top card + 32 action buttons on tracks tab; no top card + 8 follow buttons on users tab.
- New Releases (`689c1e9`): LOSSLESS quality badge beside each title, "Load more" button shown when ≥20 rows (preview has 16 so hidden), Compose empty state ("No releases loaded" / "Refresh" / Refresh). Verified headless: 16 rows, 16 LOSSLESS badges, no Load more.

Fourth audit (detail screens / overlays) applied:
- TrackContextMenu (`d9975d1`): quick actions Jam / Play next / Save track (Compose), uppercase TRACK ACTIONS, added Background thumbnail + Artwork: YouTube Music cover / YouTube thumbnail + Canvas video actions, removed Start radio / Shuffle queue / Clear queue (not in this sheet), Compose note text.
- Auth (`45cfde3`): device-code panel replaced with Compose captions (no device code yet / requesting), Retry + Cancel buttons, removed React-only cookie/auth notes.
- QueueOverlay (`4788d56`): rebuilt as Compose `QueuePanelPort` — "Up next" + position subtitle, lock / scroll-to-current / clear-except-playing / close controls, "Nothing queued", index + artwork rows with per-item Play now / Remove from queue menu + drag handle.
- LyricsOverlay (`ca1bd4e`): header "LYRICS" + "title · artist", timing + Song options controls, removed Share/Settings toolbar (Compose has no Share).
- PlaylistDetail (`b1b8de4`): quality badge replaces duration label, removed React-only description / empty-state / footnote sections.

Fourth audit (detail screens / overlays) applied:
- TrackContextMenu (`d9975d1`): quick actions Jam / Play next / Save track (Compose), uppercase TRACK ACTIONS, added Background thumbnail + Artwork: YouTube Music cover / YouTube thumbnail + Canvas video actions, removed Start radio / Shuffle queue / Clear queue (not in this sheet), Compose note text.
- Auth (`ab7899c`): "unlocks your home shelves" wording.
- QueueOverlay (`4788d56`): rebuilt as Compose `QueuePanelPort` — "Up next" + position subtitle, lock / scroll-to-current / clear-except-playing / close controls, "Nothing queued", index + artwork rows with per-item Play now / Remove from queue menu + drag handle.
- LyricsOverlay (`ca1bd4e`): header "LYRICS" + "title · artist", timing + Song options controls, removed Share/Settings toolbar (Compose has no Share).
- PlaylistDetail (`b1b8de4`): quality badge replaces duration label, removed React-only description / empty-state / footnote sections.

These use local component state (no native bridge), matching the existing preview-only pattern. The crossfade duration slider is kept alongside the new Crossfade switch. All Compose labels/captions come from `SettingsPort.kt` + `DesktopCanvas.kt`.

All captures in this pass were taken with windows **maximized**: native LastWave at 3226×1930 physical (3200×1904 @2× = 1600×952 logical), port Playwright viewport 1600×952.

Route screenshots compared at 1429×894 against fresh native captures (`native-search-settled.png`,
`native-route-start.png`, `native-settings3.png`, `native-playlists-settled.png`,
`native-import-dialog.png`). Settings and Playlists match structurally; remaining deltas are
bundled preview data (counts/track titles/artwork). The import dialog keeps honest helper text
and a "Create empty" action because the UI-only build has no native YouTube transport.

Notes on Stats parity: structure, geometry and metrics match the native Stats screenshot
(`ss/Screenshot 2026-11-17 031630.png`). Remaining deltas are bundled preview catalogue
data (track titles/artwork), not layout — the port intentionally ships no backend/history store.
The seeded preview track (`Bad Dream / Stellar`) matches the expanded-player crop
(`ss/image.png`) but differs from the mini-player track in the Home/Stats screenshots
(`Running With The Wolves / AURORA`), which were captured at a different playback moment.

Final Playwright dialog check: `.dialog-title` = `22px / 28px`, letter-spacing `normal`, dialog radius `28px`.
