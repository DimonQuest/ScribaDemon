import { report, type Metrics } from "./diagnostics.ts";

export type Language = "ru" | "en";
export type Profile = "lite" | "balanced" | "quality";

/** The only speech models shipped by the catalog. */
export const MODELS: Record<Language, string> = {
  ru: "vosk-model-small-ru-0.22",
  en: "vosk-model-small-en-us-0.15"
};

/** Profiles this build can actually run: Vosk small models on CPU. */
export const SUPPORTED_PROFILES: readonly Profile[] = ["lite"];
export const ALL_PROFILES: readonly Profile[] = ["lite", "balanced", "quality"];

export type Measurement = {
  state: "measured" | "estimating" | "unavailable";
  /** Transcription ratio (seconds of audio per second of processing), null until measured. */
  speed: number | null;
  ramMiB: number | null;
};

/** Summarize diagnostics from a test recording; memory counts even without GPU data. */
export function measure(metrics: Metrics): Measurement {
  const summary = report(metrics);
  if (summary.speed !== null) return { state: "measured", speed: summary.speed, ramMiB: summary.ramMiB };
  if (summary.ramMiB !== null) return { state: "estimating", speed: null, ramMiB: summary.ramMiB };
  return { state: "unavailable", speed: null, ramMiB: null };
}

export type Recommendation = {
  profile: Profile | null;
  model: string;
  reason: "measured" | "estimating" | "unavailable";
};

export function recommendProfile(measurement: Measurement | null, language: Language): Recommendation {
  const model = MODELS[language];
  if (!measurement) return { profile: null, model, reason: "unavailable" };
  if (measurement.state !== "measured") return { profile: null, model, reason: measurement.state };
  return { profile: "lite", model, reason: "measured" };
}

export type Choice = { profile: Profile; manual: boolean } | { error: "unsupported" };

/** Manual override: only profiles the app really supports may be selected. */
export function chooseProfile(choice: string, recommended: Profile | null): Choice {
  if (!(SUPPORTED_PROFILES as readonly string[]).includes(choice)) return { error: "unsupported" };
  return { profile: choice as Profile, manual: choice !== recommended };
}

export const STEPS = ["microphone", "language", "translation", "measure", "profile"] as const;
export type Step = (typeof STEPS)[number];

export type WizardState = {
  step: number;
  device: string;
  language: Language;
  translation: boolean;
  measurement: Measurement | null;
  profile: Profile | null;
  recommended: Profile | null;
  done: boolean;
};

export function initialWizard(): WizardState {
  return {
    step: 0, device: "", language: "ru", translation: false,
    measurement: null, profile: null, recommended: null, done: false
  };
}

function current(state: WizardState): Step {
  return STEPS[Math.max(0, Math.min(STEPS.length - 1, state.step))];
}

export function canAdvance(state: WizardState): boolean {
  if (state.done) return false;
  switch (current(state)) {
    case "measure": return state.measurement !== null;
    case "profile": return state.profile !== null;
    default: return true;
  }
}

export function advance(state: WizardState): WizardState {
  if (!canAdvance(state)) return state;
  const next = state.step + 1;
  if (next >= STEPS.length) return { ...state, step: STEPS.length - 1, done: true };
  return { ...state, step: next };
}

export function gotoStep(state: WizardState, index: number): WizardState {
  const step = Math.max(0, Math.min(STEPS.length - 1, Math.trunc(index)));
  return { ...state, step, done: false };
}

export function applyMeasurement(state: WizardState, metrics: Metrics): WizardState {
  const measurement = measure(metrics);
  const recommended = recommendProfile(measurement, state.language).profile;
  return { ...state, measurement, recommended, profile: state.profile ?? recommended };
}

export function selectProfile(state: WizardState, choice: string): WizardState {
  const picked = chooseProfile(choice, state.recommended);
  return "error" in picked ? state : { ...state, profile: picked.profile };
}

export function setLanguage(state: WizardState, language: Language): WizardState {
  const recommended = recommendProfile(state.measurement, language).profile;
  return { ...state, language, recommended, profile: state.profile ?? recommended };
}

export type Storage = { getItem(key: string): string | null; setItem(key: string, value: string): void };
export const ONBOARDING_KEY = "scribademon.onboarding";
export type Completion = { done: boolean; profile: Profile | null; language: Language | null };

export function readCompletion(storage: Storage): Completion {
  try {
    const raw = storage.getItem(ONBOARDING_KEY);
    if (!raw) return { done: false, profile: null, language: null };
    const parsed = JSON.parse(raw);
    return {
      done: parsed?.done === true,
      profile: (ALL_PROFILES as readonly string[]).includes(parsed?.profile) ? parsed.profile : null,
      language: parsed?.language === "ru" || parsed?.language === "en" ? parsed.language : null
    };
  } catch {
    return { done: false, profile: null, language: null };
  }
}

export function saveCompletion(storage: Storage, value: Completion): void {
  storage.setItem(ONBOARDING_KEY, JSON.stringify(value));
}
