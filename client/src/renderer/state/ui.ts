import { create } from "zustand";

interface UiState {
  announcement: string;
  announce: (message: string) => void;
}

export const useUiStore = create<UiState>((set) => ({
  announcement: "",
  announce: (announcement) => set({ announcement }),
}));
