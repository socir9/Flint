import { create } from "zustand";

export type Theme = "dark" | "light";
export type Accent = "mint" | "sky" | "violet" | "amber";

interface PreferenceState {
  theme: Theme;
  accent: Accent;
  reducedMotion: boolean;
  extraContrast: boolean;
  textScale: number;
  desktopNotifications: boolean;
  mentionNotifications: boolean;
  applicationSounds: boolean;
  setTheme: (theme: Theme) => void;
  setAccent: (accent: Accent) => void;
  setReducedMotion: (value: boolean) => void;
  setExtraContrast: (value: boolean) => void;
  setTextScale: (value: number) => void;
  setDesktopNotifications: (value: boolean) => void;
  setMentionNotifications: (value: boolean) => void;
  setApplicationSounds: (value: boolean) => void;
}

const prefersReducedMotion =
  typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

export const usePreferences = create<PreferenceState>((set) => ({
  theme: "dark",
  accent: "mint",
  reducedMotion: prefersReducedMotion,
  extraContrast: false,
  textScale: 1,
  desktopNotifications: false,
  mentionNotifications: true,
  applicationSounds: false,
  setTheme: (theme) => set({ theme }),
  setAccent: (accent) => set({ accent }),
  setReducedMotion: (reducedMotion) => set({ reducedMotion }),
  setExtraContrast: (extraContrast) => set({ extraContrast }),
  setTextScale: (textScale) => set({ textScale: Math.min(1.35, Math.max(0.9, textScale)) }),
  setDesktopNotifications: (desktopNotifications) => set({ desktopNotifications }),
  setMentionNotifications: (mentionNotifications) => set({ mentionNotifications }),
  setApplicationSounds: (applicationSounds) => set({ applicationSounds }),
}));
