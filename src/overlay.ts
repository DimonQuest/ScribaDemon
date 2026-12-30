import type {Capture} from "./recording";
export type Mode = "caret" | "pin" | "keys";
export function overlayView(mode: Mode, capture: Capture) {
  if (capture.phase !== "off" || capture.error) return "panel";
  // A successfully inserted result leaves the overlay clean and ready for the
  // next dictation; undelivered results stay in the panel for editing/copying.
  if (capture.text && capture.receipt !== "inserted") return "panel";
  return mode === "keys" ? "hidden" : "button";
}
