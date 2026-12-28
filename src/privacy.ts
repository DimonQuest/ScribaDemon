export type HistoryEntry = { id: number; text: string; created: number };
export type Privacy = { historyEnabled: boolean; incognito: boolean; telemetry: boolean };
export type T = (ru: string, en: string) => string;

/** The store keeps only the newest results; the limit is enforced server-side too. */
export const HISTORY_LIMIT = 50;

export const defaultPrivacy: Privacy = { historyEnabled: true, incognito: false, telemetry: false };

/** Localized banner for the history and privacy pages, empty when nothing to warn about. */
export function privacyNotice(privacy: Privacy, t: T): string {
  if (privacy.incognito) {
    return t("Инкогнито включено: новые диктовки не сохраняются в историю, черновики и на диск.",
      "Incognito is on: new dictations are not saved to history, drafts, or disk.");
  }
  if (!privacy.historyEnabled) {
    return t("История выключена.", "History is off.");
  }
  return "";
}

export function historyLimitNote(t: T, limit: number = HISTORY_LIMIT): string {
  return t(`Сохраняются последние ${limit} результатов.`, `The last ${limit} results are kept.`);
}
