import { report, type Metrics } from "./diagnostics.ts";

export type Language = "ru" | "en";
export type Profile = "lite" | "balanced" | "quality";

/** Lite speech models shipped by the catalog. */
export const MODELS: Record<Language, string> = {
  ru: "vosk-model-small-ru-0.22",
  en: "vosk-model-small-en-us-0.15"
};

/** Profiles this build can run: Lite (Vosk) and Balanced (GigaAM v3 CTC, Russian). */
export const SUPPORTED_PROFILES: readonly Profile[] = ["lite", "balanced"];
export const ALL_PROFILES: readonly Profile[] = ["lite", "balanced", "quality"];

/** Memory budget of the Lite profile (up to 1 GiB). */
export const LITE_RAM_BUDGET_MIB = 1024;

/** GigaAM v3 CTC understands Russian only; Balanced is offered for that language. */
export const BALANCED_LANGUAGE: Language = "ru";

/** The Balanced profile model folder is the GigaAM cache (`.../giga`). */
export function isBalancedModel(path: string | null | undefined) {
  return !!path && /(^|[\\/])(giga|gigaam)$/i.test(path);
}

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

export type RecommendationReason = "measured" | "estimating" | "unavailable" | "memory";

export type Recommendation = {
  profile: Profile | null;
  model: string;
  reason: RecommendationReason;
};

/**
 * Recommend a profile from a real test recording. The wizard records its test
 * with the Lite model, so only Lite can be recommended from its measured
 * memory; Balanced (GigaAM) is a manual choice and needs its model installed.
 */
export function recommendProfile(measurement: Measurement | null, language: Language): Recommendation {
  const model = MODELS[language];
  if (!measurement) return { profile: null, model, reason: "unavailable" };
  if (measurement.state === "estimating") return { profile: null, model, reason: "estimating" };
  if (measurement.state === "unavailable") return { profile: null, model, reason: "unavailable" };
  if (measurement.ramMiB === null || measurement.ramMiB > LITE_RAM_BUDGET_MIB) {
    return { profile: null, model, reason: "memory" };
  }
  return { profile: "lite", model, reason: "measured" };
}

export type Choice = { profile: Profile; manual: boolean } | { error: "unsupported" };

/** Manual override: only profiles the app really supports may be selected. */
export function chooseProfile(choice: string, recommended: Profile | null): Choice {
  if (!(SUPPORTED_PROFILES as readonly string[]).includes(choice)) return { error: "unsupported" };
  return { profile: choice as Profile, manual: choice !== recommended };
}

/** The installed model path (or an already configured one) for the chosen profile and language. */
export function modelPathFor(models: readonly string[], language: Language, configured = "", profile: Profile = "lite", balancedModel = ""): string {
  if (profile === "balanced") {
    if (language !== BALANCED_LANGUAGE) return "";
    return isBalancedModel(balancedModel) ? balancedModel : (isBalancedModel(configured) ? configured : "");
  }
  const name = MODELS[language];
  return models.find(path => path.includes(name))
    ?? (configured.includes(name) ? configured : "");
}

/** Recover the speech language from a model path, if it is recognizable. */
export function languageFromModel(path: string | null | undefined): Language | null {
  if (!path) return null;
  if (isBalancedModel(path)) return BALANCED_LANGUAGE;
  if (path.includes(MODELS.en)) return "en";
  if (path.includes(MODELS.ru)) return "ru";
  return null;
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
  /** The profile was picked by the user rather than accepted from a recommendation. */
  manual: boolean;
  done: boolean;
};

export function initialWizard(language: Language = "ru"): WizardState {
  return {
    step: 0, device: "", language, translation: false,
    measurement: null, profile: null, recommended: null, manual: false, done: false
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
  // An automatic profile always follows the latest measurement; a manual choice survives it.
  const profile = state.manual ? state.profile : recommended;
  return { ...state, measurement, recommended, profile };
}

export function selectProfile(state: WizardState, choice: string): WizardState {
  const picked = chooseProfile(choice, state.recommended);
  return "error" in picked ? state : { ...state, profile: picked.profile, manual: picked.manual };
}

export function setLanguage(state: WizardState, language: Language): WizardState {
  if (state.language === language) return state;
  // A measurement belongs to one model/language; require an honest fresh one.
  return {
    ...state, language,
    measurement: null, recommended: null,
    profile: state.manual ? state.profile : null
  };
}

export type Storage = { getItem(key: string): string | null; setItem(key: string, value: string): void };
export const ONBOARDING_KEY = "scribademon.onboarding";
export type Completion = { done: boolean; profile: Profile | null; language: Language | null };

const EMPTY_COMPLETION: Completion = { done: false, profile: null, language: null };

export function completionFromRecord(record: unknown): Completion {
  if (!record || typeof record !== "object") return { ...EMPTY_COMPLETION };
  const value = record as { done?: unknown; profile?: unknown; language?: unknown };
  return {
    done: value.done === true,
    profile: typeof value.profile === "string" && (SUPPORTED_PROFILES as readonly string[]).includes(value.profile)
      ? value.profile as Profile : null,
    language: value.language === "ru" || value.language === "en" ? value.language : null
  };
}

export function readCompletion(storage: Storage): Completion {
  try {
    const raw = storage.getItem(ONBOARDING_KEY);
    if (!raw) return { ...EMPTY_COMPLETION };
    return completionFromRecord(JSON.parse(raw));
  } catch {
    return { ...EMPTY_COMPLETION };
  }
}

export function saveCompletion(storage: Storage, value: Completion): void {
  storage.setItem(ONBOARDING_KEY, JSON.stringify(value));
}

/** Payload accepted by the Rust `set_onboarding` command. */
export function onboardingRecord(completion: Completion): { done: boolean; profile: string; language: string } {
  return {
    done: completion.done,
    profile: completion.profile ?? "",
    language: completion.language ?? ""
  };
}

export type CompletionMerge = {
  completion: Completion;
  saveLocal: boolean;
  saveRemote: boolean;
};

/**
 * Reconcile the localStorage mirror with the desktop SQLite record. A stored
 * completion is authoritative; a local completion is migrated into SQLite so
 * clearing WebView storage does not start the wizard again.
 */
export function reconcileCompletion(local: Completion, remote: Completion): CompletionMerge {
  if (remote.done) {
    const same = local.done === remote.done
      && local.profile === remote.profile
      && local.language === remote.language;
    return { completion: remote, saveLocal: !same, saveRemote: false };
  }
  if (local.done) return { completion: local, saveLocal: false, saveRemote: true };
  return { completion: local, saveLocal: false, saveRemote: false };
}
