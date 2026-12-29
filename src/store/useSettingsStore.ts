import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  DEFAULT_SETTINGS,
  type AppSettings,
  type AppearanceSettings,
  type FontFamily,
} from "../types/settings";

const FONT_MAP: Record<FontFamily, string> = {
  system: `-apple-system, BlinkMacSystemFont, "Segoe UI Variable", "Segoe UI", Roboto, sans-serif`,
  inter: `"Inter", "Segoe UI", system-ui, sans-serif`,
  segoe: `"Segoe UI Variable", "Segoe UI", sans-serif`,
  mono: `"JetBrains Mono", "Cascadia Code", Consolas, monospace`,
};

export function applyAppearanceToDom(
  appearance: AppearanceSettings,
  dynamicAccent?: string | null
) {
  const root = document.documentElement;
  root.dataset.theme = appearance.theme;
  root.dataset.density = appearance.density;
  root.dataset.radius = appearance.borderRadius;
  root.dataset.pattern = appearance.backgroundPattern;
  const resolvedAccent =
    appearance.accentFromCover && dynamicAccent
      ? dynamicAccent
      : appearance.accentColor;
  root.style.setProperty("--av-accent", resolvedAccent);
  root.style.setProperty("--av-font", FONT_MAP[appearance.fontFamily] ?? FONT_MAP.system);
}

interface SettingsState {
  settings: AppSettings;
  dynamicAccent: string | null;
  loaded: boolean;
  init: () => Promise<() => void>;
  setDynamicAccent: (color: string | null) => void;
  updateSettings: (next: AppSettings) => Promise<void>;
  patchSettings: (partial: {
    appearance?: Partial<AppSettings["appearance"]>;
    content?: Partial<AppSettings["content"]>;
    audio?: Partial<AppSettings["audio"]>;
    integrations?: Partial<AppSettings["integrations"]>;
  }) => Promise<void>;
  resetSettings: () => Promise<void>;
}

export const useSettingsStore = create<SettingsState>((set, get) => ({
  settings: DEFAULT_SETTINGS,
  dynamicAccent: null,
  loaded: false,

  setDynamicAccent: (color) => {
    set({ dynamicAccent: color });
    applyAppearanceToDom(get().settings.appearance, color);
  },

  init: async () => {
    applyAppearanceToDom(DEFAULT_SETTINGS.appearance, null);
    try {
      const current = await invoke<AppSettings>("get_settings");
      applyAppearanceToDom(current.appearance, get().dynamicAccent);
      set({ settings: current, loaded: true });
    } catch {
      set({ loaded: true });
    }

    let unlisten: (() => void) | undefined;
    try {
      unlisten = await listen<AppSettings>("settings-updated", (event) => {
        applyAppearanceToDom(event.payload.appearance, get().dynamicAccent);
        set({ settings: event.payload, loaded: true });
      });
    } catch {
      // Running outside Tauri webview (e.g. plain browser preview)
    }

    return () => {
      if (unlisten) unlisten();
    };
  },

  updateSettings: async (next) => {
    applyAppearanceToDom(next.appearance, get().dynamicAccent);
    set({ settings: next });
    try {
      const saved = await invoke<AppSettings>("update_settings", { settings: next });
      applyAppearanceToDom(saved.appearance, get().dynamicAccent);
      set({ settings: saved });
    } catch {
      // Keep local preview state if backend unavailable
    }
  },

  patchSettings: async (partial) => {
    const current = get().settings;
    const next: AppSettings = {
      appearance: { ...current.appearance, ...partial.appearance },
      content: { ...current.content, ...partial.content },
      audio: { ...current.audio, ...partial.audio },
      integrations: { ...current.integrations, ...partial.integrations },
    };
    if (partial.appearance?.accentFromCover === false) {
      set({ dynamicAccent: null });
    }
    await get().updateSettings(next);
  },

  resetSettings: async () => {
    applyAppearanceToDom(DEFAULT_SETTINGS.appearance);
    set({ settings: DEFAULT_SETTINGS });
    try {
      const saved = await invoke<AppSettings>("reset_settings");
      applyAppearanceToDom(saved.appearance);
      set({ settings: saved });
    } catch {
      // Keep default state
    }
  },
}));
