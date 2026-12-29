export function locale(choice: "ru" | "en" | "system", language: string) {
  return choice === "system" ? (/^ru(-|$)/i.test(language) ? "ru" : "en") : choice;
}

export type Appearance = {
  language: "system" | "en" | "ru";
  theme: "system" | "light" | "graphite";
  opacity: number;
};

/** Floating panel opacity: follows the panel setting but stays translucent. */
export function floatingAlpha(opacity: number) {
  const value = Math.max(0.3, Math.min(1, (opacity / 100) * 0.8));
  return Math.round(value * 100) / 100;
}

export function readAppearance(raw: string | null): Appearance {
  let prefs;
  try { prefs = JSON.parse(raw ?? "null"); } catch { prefs = null; }
  return {
    language: prefs?.language === "en" || prefs?.language === "ru" ? prefs.language : "system",
    theme: prefs?.theme === "light" || prefs?.theme === "graphite" ? prefs.theme : "system",
    opacity: Number.isInteger(prefs?.opacity) && prefs.opacity >= 40 && prefs.opacity <= 100 ? prefs.opacity : 90
  };
}
