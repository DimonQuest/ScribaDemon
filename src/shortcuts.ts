import type { Capture } from "./recording";

export type ShortcutCommand = "toggle" | "start" | "stop" | "cancel";
export function hotkeyAction(event: ShortcutCommand, phase: Capture["phase"], held: boolean) {
  if (event === "cancel") return phase === "off" ? null : "cancel";
  if (event === "stop" && !held) return null;
  if (event === "start" && phase !== "off") return null;
  if (phase === "opening") return "cancel";
  if (phase === "recording") return "stop";
  if (phase === "off" && event !== "stop") return "start";
  return null;
}

export const alternatives = ["", "Ctrl+", "Alt+", "Shift+"]
  .flatMap(prefix => [6,7,8,9,10,11].map(key => prefix + "F" + key));
export function loadShortcut(stored: string | null) {
  if (stored === null) return {shortcut:"right", hold:false};
  try {
    const value = JSON.parse(stored);
    if (value.shortcut === "right" || alternatives.includes(value.shortcut)) {
      return {shortcut:String(value.shortcut), hold:value.hold === true};
    }
  } catch { /* Invalid settings must not enable an unexpected global shortcut. */ }
  return {shortcut:"off", hold:false};
}
