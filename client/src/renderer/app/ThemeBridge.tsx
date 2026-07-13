import { useEffect } from "react";

import { usePreferences } from "../state/preferences";

export function ThemeBridge() {
  const { accent, extraContrast, reducedMotion, textScale, theme } = usePreferences();
  useEffect(() => {
    const root = document.documentElement;
    root.dataset.theme = theme;
    root.dataset.motion = reducedMotion ? "reduced" : "full";
    root.dataset.accent = accent;
    root.dataset.contrast = extraContrast ? "extra" : "standard";
    root.dataset.textScale = String(Math.round(textScale * 100));
    root.style.setProperty("--text-scale", String(textScale));
  }, [accent, extraContrast, reducedMotion, textScale, theme]);
  return null;
}
