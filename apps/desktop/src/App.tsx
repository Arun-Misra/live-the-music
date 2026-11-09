import { DesktopShell } from "./shell/DesktopShell";
import { LibraryProvider } from "./state/library";
import { NavigationProvider } from "./state/navigation";
import { PlayerProvider } from "./state/player";
import { UiProvider } from "./state/ui";
import { ThemeProvider } from "./theme/ThemeProvider";

/**
 * Provider tree for the port: theme tokens feed every component, the UI layer
 * owns overlays/toasts/settings, library and player mirror app state, and the
 * navigation provider sits closest to the shell so tabs/routes drive rendering.
 */
export default function App() {
  return (
    <ThemeProvider>
      <UiProvider>
        <LibraryProvider>
          <PlayerProvider>
            <NavigationProvider>
              <DesktopShell />
            </NavigationProvider>
          </PlayerProvider>
        </LibraryProvider>
      </UiProvider>
    </ThemeProvider>
  );
}
