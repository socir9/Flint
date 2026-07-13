import { useEffect } from "react";

import { usePreferences } from "../state/preferences";

export function ThemeBridge() {
  const { accent, reducedMotion, textScale, theme } = usePreferences();
  useEffect(() => {
    const root = document.documentElement;
    root.dataset.theme = theme;
    root.dataset.motion = reducedMotion ? "reduced" : "full";
    root.dataset.accent = accent;
    root.dataset.textScale = String(Math.round(textScale * 100));
  }, [accent, reducedMotion, textScale, theme]);
  return null;
}
