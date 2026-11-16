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
| Page max width | 1180dp wide / 860dp compact | `1180px` / `860px` |
| Feed scroll bottom | 112dp | `112px` |
| Chart card | width 380 @≥1120, height 76, radius 14 | `380px`, `76px`, `14px` |
| Stats hero | radius 32, inner 24 | `32px`, `24px` |
| Stats list | radius 28 | `28px` |
| Search pill | height 46, padding 14 | `46px`, `0 14px` |
| Search chips | padding 7×16 | `7px 16px` |
| Settings switch | 52×32 track, 24px thumb | `52×32`, `24px` |
| Settings segmented | height 44 | `44px` |
| Settings preset | radius 14 | `14px` |

## Verification

- `npm run build --prefix apps/desktop` — passes.
- Playwright route smoke checks cover all 17 routes.
- Dev server: `http://localhost:5173`.
