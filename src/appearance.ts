export function locale(choice: "ru" | "en" | "system", language: string) {
  return choice === "system" ? (/^ru(-|$)/i.test(language) ? "ru" : "en") : choice;
}

export type Appearance = {
  language: "system" | "en" | "ru";
  theme: "system" | "light" | "graphite";
  opacity: number;
};

export function readAppearance(raw: string | null): Appearance {
  let prefs;
  try { prefs = JSON.parse(raw ?? "null"); } catch { prefs = null; }
  return {
    language: prefs?.language === "en" || prefs?.language === "ru" ? prefs.language : "system",
    theme: prefs?.theme === "light" || prefs?.theme === "graphite" ? prefs.theme : "system",
    opacity: Number.isInteger(prefs?.opacity) && prefs.opacity >= 40 && prefs.opacity <= 100 ? prefs.opacity : 90
  };
}
