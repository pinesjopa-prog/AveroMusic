export type ThemeId = "apple-dark" | "obsidian" | "slate-light" | "winter-night";
export type BackgroundPattern = "none" | "dots" | "grid" | "diagonal" | "noise";
export type FontFamily = "system" | "inter" | "segoe" | "mono";
export type Density = "compact" | "comfortable";
export type BorderRadius = "sharp" | "medium" | "rounded";
export type AudioQuality = "standard" | "high" | "lossless";

export interface AppearanceSettings {
  theme: ThemeId;
  accentColor: string;
  accentFromCover: boolean;
  backgroundPattern: BackgroundPattern;
  fontFamily: FontFamily;
  density: Density;
  borderRadius: BorderRadius;
  uiScale: number;
  autoScale: boolean;
  snowfall: boolean;
  hiddenNavItems: string[];
}

export interface ContentSettings {
  hidePodcastsAndAudiobooks: boolean;
  audioQuality: AudioQuality;
  cacheLimitMb: number;
}

export interface AudioSettings {
  outputDevice: string | null;
  eqEnabled: boolean;
  eqBands: number[];
  preampDb: number;
  crossfadeMs: number;
  normalizeVolume: boolean;
}

export interface IntegrationSettings {
  discordRpcEnabled: boolean;
  discordClientId: string;
  minimizeToTray: boolean;
  globalHotkeysEnabled: boolean;
}

export interface AppSettings {
  appearance: AppearanceSettings;
  content: ContentSettings;
  audio: AudioSettings;
  integrations: IntegrationSettings;
}

export const DEFAULT_SETTINGS: AppSettings = {
  appearance: {
    theme: "apple-dark",
    accentColor: "#fa2d48",
    accentFromCover: false,
    backgroundPattern: "none",
    fontFamily: "system",
    density: "compact",
    borderRadius: "sharp",
    uiScale: 1.05,
    autoScale: true,
    snowfall: false,
    hiddenNavItems: [],
  },
  content: {
    hidePodcastsAndAudiobooks: true,
    audioQuality: "lossless",
    cacheLimitMb: 1024,
  },
  audio: {
    outputDevice: null,
    eqEnabled: false,
    eqBands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    preampDb: 0,
    crossfadeMs: 0,
    normalizeVolume: false,
  },
  integrations: {
    discordRpcEnabled: true,
    discordClientId: "1587325669983920230",
    minimizeToTray: true,
    globalHotkeysEnabled: true,
  },
};
