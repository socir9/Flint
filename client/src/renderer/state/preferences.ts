import { create } from "zustand";

export type Theme = "dark" | "light";
export type Accent = "mint" | "sky" | "violet" | "amber";

interface PreferenceState {
  theme: Theme;
  accent: Accent;
  reducedMotion: boolean;
  textScale: number;
  setTheme: (theme: Theme) => void;
  setAccent: (accent: Accent) => void;
  setReducedMotion: (value: boolean) => void;
  setTextScale: (value: number) => void;
}

const prefersReducedMotion =
  typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

export const usePreferences = create<PreferenceState>((set) => ({
  theme: "dark",
  accent: "mint",
  reducedMotion: prefersReducedMotion,
  textScale: 1,
  setTheme: (theme) => set({ theme }),
  setAccent: (accent) => set({ accent }),
  setReducedMotion: (reducedMotion) => set({ reducedMotion }),
  setTextScale: (textScale) => set({ textScale: Math.min(1.35, Math.max(0.9, textScale)) }),
}));
