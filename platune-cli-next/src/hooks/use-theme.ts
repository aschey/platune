import { defaultTheme } from "@/lib/terminal-themes/default";
import type { Theme, ThemeContextValue } from "@/components/ui/types";
import { createContext, useContext } from "react";

export const ThemeContext = createContext<ThemeContextValue>({
  setTheme: () => {
    // The default context keeps useTheme provider-optional.
  },
  theme: defaultTheme,
});

export const useTheme = (): Theme => useContext(ThemeContext).theme;

export const useThemeUpdater = (): ((theme: Theme) => void) =>
  useContext(ThemeContext).setTheme;
