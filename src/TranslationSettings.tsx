import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import {
  directionLabel,
  type LanguageCode,
  type TranslationInfo,
  type TranslationStatus,
} from "./translation";

type Translate = (ru: string, en: string) => string;
type Settings = { enabled: boolean; python: string; worker: string; models: string };
type State = {
  settings: Settings;
  resolved: { python: string; worker: string; models: string };
  available: boolean;
  reason: "python" | "worker" | "models" | null;
  status: TranslationStatus;
  external?: boolean;
  speech: LanguageCode | null;
  layout: LanguageCode | null;
  target: LanguageCode | null;
};

const initial: Settings = { enabled: true, python: "", worker: "", models: "" };

export function TranslationSettings({t}: {t: Translate}) {
  const desktop = isTauri();
  const [form, setForm] = useState<Settings>(initial);
  const [state, setState] = useState<State>();
  const [feedback, setFeedback] = useState<"idle" | "saved" | "error">("idle");
  const [busy, setBusy] = useState(false);

  async function load() {
    if (!desktop) return;
    const model = localStorage.getItem("profile.path") || localStorage.getItem("profile.model") || "";
    const next = await invoke<State>("translation_state", { model });
    setState(next);
    setForm(next.settings);
  }

  useEffect(() => {
    if (!desktop) return;
    void load().catch(() => setFeedback("error"));
    const apply = () => void load().catch(() => setFeedback("error"));
    window.addEventListener("lite-ready", apply);
    return () => window.removeEventListener("lite-ready", apply);
  }, [desktop]);

  async function save() {
    if (!desktop || busy) return;
    setBusy(true);
    setFeedback("idle");
    try {
      await invoke("set_translation_settings", { settings: form });
      await load();
      setFeedback("saved");
    } catch {
      setFeedback("error");
    } finally {
      setBusy(false);
    }
  }

  if (!desktop) {
    return <p>{t("Настройки перевода доступны в приложении Windows.", "Translation settings are available in the Windows app.")}</p>;
  }
  if (!state) {
    return <>
      {feedback === "error" && <p role="alert">{t("Не удалось загрузить настройки перевода.", "Could not load the translation settings.")}</p>}
      <p>{t("Загрузка…", "Loading…")}</p>
    </>;
  }

  function updated(patch: Partial<Settings>) {
    setForm(previous => ({...previous, ...patch}));
    setFeedback("idle");
  }

  const info: TranslationInfo = {
    status: state.status,
    translated: state.status === "translated",
    speech: state.speech,
    layout: state.layout,
    target: state.target,
  };
  const missing = state.reason === "python"
    ? t("Не найден Python. Укажите путь к python.exe.", "Python was not found. Set the python.exe path.")
    : state.reason === "worker"
    ? t("Не найден worker.py. Укажите путь к сценарию перевода.", "worker.py was not found. Set the translation script path.")
    : state.reason === "models"
    ? t("Не найдены модели перевода ru-en и en-ru.", "The ru-en and en-ru translation models were not found.")
    : "";

  return <div className="translation-settings">
    <section>
      <label>
        <span>{t("Перевод по раскладке", "Translate by keyboard layout")}
          <small>{t("Если раскладка поля не совпадает с языком речи, вставляется перевод.",
            "When the field layout differs from the speech language, the translation is inserted.")}</small>
        </span>
        <input type="checkbox" role="switch" disabled={busy} checked={form.enabled}
          onChange={event => updated({enabled: event.target.checked})}/>
      </label>
    </section>
    <section>
      <p>{t("Язык речи (модель)", "Speech language (model)")}: <strong>{state.speech ? state.speech.toUpperCase() : "—"}</strong></p>
      <p>{t("Раскладка этого окна", "Layout of this window")}: <strong>{state.layout ? state.layout.toUpperCase() : "—"}</strong></p>
      <p>{t("Направление", "Direction")}: <strong>{directionLabel(info, t)}</strong></p>
      <small>{t("Направление окончательно определяется по раскладке целевого поля при запуске диктовки.",
        "The direction is determined from the target field's layout when dictation starts.")}</small>
      <p role="status">{state.external
        ? (state.status === "disabled"
            ? t("Перевод выключен.", "Translation is off.")
            : t("Перевод выполняется через внешний API, настроенный в разделе «Внешние API».",
                "Translation uses the external API configured on the External APIs page."))
        : state.available ? t("Локальный переводчик готов.", "The local translator is ready.") : missing}</p>
    </section>
    <section>
      <h3>{t("Локальный переводчик", "Local translator")}</h3>
      <p>{state.external
        ? t("Пока выбран внешний API; локальные пути сохранятся и снова заработают после возврата к локальному переводу.",
            "The external API is currently selected; these local paths are kept and work again after switching back to local translation.")
        : t("Запускается отдельный локальный процесс OPUS-MT; текст не покидает компьютер.",
            "A local OPUS-MT process is used; text never leaves this computer.")}</p>
      <label>{t("Python (пусто — найти автоматически)", "Python (empty — find automatically)")}
        <input value={form.python} placeholder={state.resolved.python || "python.exe"} disabled={busy}
          spellCheck={false} onChange={event => updated({python: event.target.value})}/>
      </label>
      <label>{t("Сценарий worker.py (пусто — найти автоматически)", "worker.py script (empty — find automatically)")}
        <input value={form.worker} placeholder={state.resolved.worker || "tools/translation/worker.py"} disabled={busy}
          spellCheck={false} onChange={event => updated({worker: event.target.value})}/>
      </label>
      <label>{t("Папка моделей перевода (пусто — найти автоматически)", "Translation models folder (empty — find automatically)")}
        <input value={form.models} placeholder={state.resolved.models || "models"} disabled={busy}
          spellCheck={false} onChange={event => updated({models: event.target.value})}/>
      </label>
      <div className="actions">
        <button className="primary" disabled={busy} onClick={() => void save()}>{t("Сохранить", "Save")}</button>
      </div>
      {feedback === "saved" && <p role="status">{t("Настройки перевода сохранены.", "Translation settings saved.")}</p>}
      {feedback === "error" && <p role="alert">{t("Не удалось сохранить настройки перевода.", "Could not save the translation settings.")}</p>}
    </section>
  </div>;
}
