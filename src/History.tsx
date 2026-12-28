import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import {
  defaultPrivacy,
  historyLimitNote,
  privacyNotice,
  type HistoryEntry,
  type Privacy,
  type T
} from "./privacy";

async function load(): Promise<[Privacy, HistoryEntry[]]> {
  return await invoke<[Privacy, HistoryEntry[]]>("list_history");
}

export function PrivacySettings({ t }: { t: T }) {
  const [privacy, setPrivacy] = useState(defaultPrivacy);
  const [feedback, setFeedback] = useState<"ready" | "saved" | "error">("ready");
  const desktop = isTauri();

  useEffect(() => {
    if (!desktop) return;
    load().then(([state]) => setPrivacy(state)).catch(() => setFeedback("error"));
  }, [desktop]);

  async function toggle(field: "historyEnabled" | "incognito" | "telemetry", enabled: boolean) {
    setFeedback("ready");
    const commands = {
      historyEnabled: "set_history_enabled", incognito: "set_incognito", telemetry: "set_telemetry"
    } as const;
    try {
      await invoke(commands[field], { enabled });
      const [state] = await load();
      setPrivacy(state);
      setFeedback("saved");
    } catch {
      setFeedback("error");
    }
  }

  const switches: Array<[keyof Privacy, string, string]> = [
    ["historyEnabled", "История диктовок", "Dictation history"],
    ["incognito", "Инкогнито", "Incognito"],
    ["telemetry", "Телеметрия", "Telemetry"]
  ];
  const notice = privacyNotice(privacy, t);
  return <>
    {!desktop && <small>{t("Настройки приватности доступны в приложении Windows.",
      "Privacy settings require the Windows app.")}</small>}
    {switches.map(([field, ru, en]) => <section key={field}>
      <label>
        <span>{t(ru, en)}<small>{field === "telemetry"
          ? t("По умолчанию выключена, данные никуда не отправляются.",
              "Off by default; no data is ever sent anywhere.")
          : field === "incognito"
            ? t("Текст остаётся только в памяти: без истории, черновиков на диске и журналах.",
                "Text stays in memory only: no history, no drafts on disk, no logs.")
            : t("Последние 50 результатов на диске.", "The last 50 results on disk.")}</small></span>
        <input type="checkbox" role="switch" disabled={!desktop}
          checked={privacy[field]}
          onChange={event => void toggle(field, event.target.checked)} />
      </label>
    </section>)}
    {notice && <p role="status">{notice}</p>}
    {feedback === "error" && <p role="alert">{t("Не удалось сохранить настройку.",
      "Could not save the setting.")}</p>}
  </>;
}

export function History({ t }: { t: T }) {
  const [privacy, setPrivacy] = useState(defaultPrivacy);
  const [entries, setEntries] = useState<HistoryEntry[]>([]);
  const [feedback, setFeedback] = useState<"ready" | "saved" | "error">("ready");
  const [saving, setSaving] = useState<number | null>(null);
  const desktop = isTauri();

  async function refresh() {
    const [state, rows] = await load();
    setPrivacy(state);
    setEntries(rows);
  }

  useEffect(() => {
    if (!desktop) return;
    refresh().catch(() => setFeedback("error"));
  }, [desktop]);

  async function perform(action: () => Promise<void>) {
    setFeedback("ready");
    try {
      await action();
      await refresh();
      setFeedback("saved");
    } catch {
      setFeedback("error");
    }
  }

  const notice = privacyNotice(privacy, t);
  return <>
    {!desktop && <small>{t("История доступна в приложении Windows.",
      "History requires the Windows app.")}</small>}
    <section>
      <label>
        <span>{t("Хранить историю диктовок", "Keep dictation history")}<small>{historyLimitNote(t)}</small></span>
        <input type="checkbox" role="switch" disabled={!desktop}
          checked={privacy.historyEnabled}
          onChange={event => void perform(() => invoke("set_history_enabled", { enabled: event.target.checked }))} />
      </label>
      <label>
        <span>{t("Инкогнито", "Incognito")}<small>{t("Ничего не записывать на диск",
          "Write nothing to disk")}</small></span>
        <input type="checkbox" role="switch" disabled={!desktop}
          checked={privacy.incognito}
          onChange={event => void perform(() => invoke("set_incognito", { enabled: event.target.checked }))} />
      </label>
    </section>
    {notice && <p role="status">{notice}</p>}
    {privacy.historyEnabled && !privacy.incognito && <>
      <h3>{t("Последние результаты", "Recent results")}</h3>
      {entries.length === 0 && <small>{t("История пуста.", "History is empty.")}</small>}
      <ul className="history">
        {entries.map(entry => <li key={entry.id}>
          <span>{entry.text}</span>
          <button disabled={saving !== null} onClick={() => void (async () => {
            setSaving(entry.id);
            setFeedback("ready");
            try {
              await invoke("save_draft", { id: null, title: "", text: entry.text, expectedVersion: 0 });
              setFeedback("saved");
            } catch {
              setFeedback("error");
            } finally {
              setSaving(null);
            }
          })()}>{t("В черновик", "To draft")}</button>
        </li>)}
      </ul>
    </>}
    {desktop && <div className="actions">
      <button onClick={() => void perform(() => invoke("clear_history"))}>
        {t("Очистить историю", "Clear history")}
      </button>
      {(!privacy.historyEnabled || privacy.incognito) && <small>
        {t("Сохранённые записи остаются на диске и могут быть удалены этой кнопкой.",
          "Stored rows remain on disk and can still be deleted with this button.")}
      </small>}
    </div>}
    {feedback === "saved" && <p role="status">{t("Изменения сохранены.", "Changes saved.")}</p>}
    {feedback === "error" && <p role="alert">{t("Не удалось выполнить операцию с историей.",
      "History operation failed.")}</p>}
  </>;
}
