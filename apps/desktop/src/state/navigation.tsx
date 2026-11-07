import { createContext, useCallback, useContext, useMemo, useState, type ReactNode } from "react";

/**
 * Navigation model — port of `DesktopRoute` + the shell's route stack in
 * DesktopShell.kt. Main tabs live outside the stack; anything pushed (detail
 * screens, search, settings) stacks on top so Escape/back pops one level.
 */

export type TabId = "feed" | "stats" | "playlists";

export type RouteName =
  | "discover"
  | "genres"
  | "moods"
  | "new-releases"
  | "podcasts"
  | "friends"
  | "generator"
  | "jam"
  | "downloads"
  | "podcast-show"
  | "playlist"
  | "artist"
  | "album"
  | "friend"
  | "auth"
  | "settings"
  | "search";

export type Route = {
  name: RouteName;
  params: Record<string, string>;
};

type NavigationValue = {
  tab: TabId;
  setTab: (tab: TabId) => void;
  stack: Route[];
  current: Route | null;
  canGoBack: boolean;
  push: (name: RouteName, params?: Record<string, string>) => void;
  pop: () => void;
  popToTab: () => void;
  goBack: () => void;
  is: (name: RouteName) => boolean;
};

const NavigationContext = createContext<NavigationValue | null>(null);

export function NavigationProvider({ children }: { children: ReactNode }) {
  const [tab, setTabState] = useState<TabId>("feed");
  const [stack, setStack] = useState<Route[]>([]);

  const setTab = useCallback((next: TabId) => {
    setStack([]);
    setTabState(next);
  }, []);

  const push = useCallback((name: RouteName, params: Record<string, string> = {}) => {
    setStack((current) => [...current, { name, params }]);
  }, []);

  const pop = useCallback(() => {
    setStack((current) => current.slice(0, -1));
  }, []);

  const popToTab = useCallback(() => setStack([]), []);

  const goBack = useCallback(() => {
    setStack((current) => (current.length > 0 ? current.slice(0, -1) : current));
  }, []);

  const value = useMemo<NavigationValue>(() => {
    const current = stack.length > 0 ? stack[stack.length - 1] : null;
    return {
      tab,
      setTab,
      stack,
      current,
      canGoBack: stack.length > 0,
      push,
      pop,
      popToTab,
      goBack,
      is: (name) => current?.name === name,
    };
  }, [tab, setTab, stack, push, pop, popToTab, goBack]);

  return <NavigationContext.Provider value={value}>{children}</NavigationContext.Provider>;
}

export function useNavigation(): NavigationValue {
  const value = useContext(NavigationContext);
  if (!value) throw new Error("useNavigation must be used inside <NavigationProvider>");
  return value;
}

export const TAB_ORDER: TabId[] = ["feed", "stats", "playlists"];

export const TAB_LABELS: Record<TabId, string> = {
  feed: "Feed",
  stats: "Stats",
  playlists: "Playlists",
};
