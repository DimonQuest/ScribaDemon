import type {Capture} from "./recording";
export type Mode = "caret" | "pin" | "keys";
export function overlayView(mode: Mode, capture: Capture) {
  if (capture.phase !== "off" || capture.text || capture.error) return "panel";
  return mode === "keys" ? "hidden" : "button";
}
