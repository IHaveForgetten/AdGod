import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { ThemeMode } from "../types/ipc";

const STORAGE_KEY = "adgod-color-scheme";

export function useTheme(initial: ThemeMode = "system") {
  const [theme, setTheme] = useState<ThemeMode>(initial);
  const [osDark, setOsDark] = useState<boolean>(() =>
    window.matchMedia("(prefers-color-scheme: dark)").matches
  );

  useEffect(() => {
    setTheme(initial);
  }, [initial]);

  useEffect(() => {
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const listener = (e: MediaQueryListEvent) => setOsDark(e.matches);
    mq.addEventListener("change", listener);
    return () => mq.removeEventListener("change", listener);
  }, []);

  useEffect(() => {
    const meta = document.querySelector('meta[name="color-scheme"]');
    const content = theme === "system" ? "light dark" : theme;
    if (meta) {
      meta.setAttribute("content", content);
    }
    if (theme === "system") {
      document.documentElement.removeAttribute("data-color-scheme");
    } else {
      document.documentElement.setAttribute("data-color-scheme", theme);
    }
    try {
      if (theme === "system") {
        localStorage.removeItem(STORAGE_KEY);
      } else {
        localStorage.setItem(STORAGE_KEY, theme);
      }
    } catch {
      // ignore storage errors
    }
    invoke("set_window_theme", { theme }).catch(() => {});
  }, [theme]);

  return { theme, setTheme, osDark };
}
