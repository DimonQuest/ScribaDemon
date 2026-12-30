import { Models } from "./Models";
import { useState, useEffect } from "react";
import { Floating } from "./Floating";
import { createRoot } from "react-dom/client";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { changeSetting } from "./settings";
import { Diagnostics } from "./DiagnosticsPanel";
import { Microphone } from "./Microphone";
import { Drafts } from "./Drafts";
import { History, PrivacySettings } from "./History";
import { DictionarySettings, FormatMode, readTranscriptPreferences, saveTranscriptPreferences, type TranscriptPreferences } from "./TranscriptSettings";
import { CommandSettings, readCommandPreferences, saveCommandPreferences } from "./CommandSettings";
import { applyVoiceCommands, type VoiceCommand } from "./commands";
import { TranslationSettings } from "./TranslationSettings";
import { SetupWizard } from "./SetupWizard";
import { readCompletion, saveCompletion, completionFromRecord, onboardingRecord, reconcileCompletion, isBalancedModel, type Completion } from "./onboarding";
import { About } from "./About";
import { useUpdates } from "./useUpdates";
import { ExternalApi } from "./ExternalApi";
import { emptyState, indicatorText, type ExternalState } from "./external";
import { applyDictionary, formatTranscript } from "./transcript";
import logo from "./logo.svg";
import "./style.css";

type ToggleProps = { setting: "autostart" | "start_hidden"; title: string; note: string; unavailable: string };

function Toggle({setting, title, note, unavailable}: ToggleProps) {
  const [value, setValue] = useState<boolean>();
  const [error, setError] = useState("");
  const [pending, setPending] = useState(false);

  useEffect(() => {
    if (!isTauri()) return;
    invoke<boolean>(setting).then(setValue).catch(e => setError(String(e)));
  }, [setting]);

  async function toggle() {
    if (value === undefined || pending) return;
    setPending(true);
    const result = await changeSetting(value, enabled => invoke("set_" + setting, {enabled}));
    setValue(result.value);
    setError(result.error);
    setPending(false);
  }

  return <section>
    <label>
      <span>{title}<small>{note}</small></span>
      <input type="checkbox" role="switch" disabled={pending || value === undefined}
        checked={value ?? false} onChange={toggle} />
    </label>
    {error && <small role="alert">{unavailable} {error}</small>}
  </section>;
}


import { Icon } from "./Icon";
import { locale, readAppearance, type Appearance } from "./appearance";

const pages = {
  home: ["Главная", "Home"], dictation: ["Диктовка", "Dictation"],
  translate: ["Перевод", "Translation"], models: ["Модели", "Models"],
  mic: ["Микрофон", "Microphone"], keys: ["Горячие клавиши", "Shortcuts"],
  dictionary: ["Словарь", "Dictionary"], format: ["Оформление", "Formatting"], drafts: ["Черновики", "Drafts"],
  history: ["История", "History"], api: ["Внешние API", "External APIs"],
  appearance: ["Внешний вид", "Appearance"], privacy: ["Приватность", "Privacy"],
  diagnostics: ["Диагностика", "Diagnostics"], about: ["О программе", "About"]
};
type Page = keyof typeof pages;
const key = "scribademon.appearance";
function load() {
  try { return readAppearance(localStorage.getItem(key)); }
  catch { return readAppearance(null); }
}

function Wave() {
  return <svg className="wave" viewBox="0 0 300 120" aria-hidden="true">
    {Array.from({ length: 60 }, (_, i) => {
      const height = 2 + 50 * Math.sin(i * Math.PI / 60) ** 2 * (.2 + .8 * Math.cos(i * .22) ** 2) * (.6 + .4 * Math.cos(i * 3) ** 2);
      return <path key={i} d={`M${i * 5} ${60-height}v${height*2}`} />;
    })}
  </svg>;
}

function App() {
  const [prefs, setPrefs] = useState(load);
  const [transcript, setTranscript] = useState(readTranscriptPreferences);
  function updateTranscript(next: TranscriptPreferences) {
    saveTranscriptPreferences(next);
    setTranscript(next);
  }
  const [voiceCommands, setVoiceCommands] = useState(readCommandPreferences);
  function updateVoiceCommands(next: VoiceCommand[]) {
    saveCommandPreferences(next);
    setVoiceCommands(next);
  }
  const [failed, setFailed] = useState(false);
  const [page, setPage] = useState<Page>("home");
  const [wizard, setWizard] = useState(() => {
    try { return !readCompletion(localStorage).done; }
    catch { return true; }
  });
  useEffect(() => {
    if (!isTauri()) return;
    let active = true;
    void invoke<unknown>("onboarding_state").then(raw => {
      if (!active) return;
      let local: Completion = { done: false, profile: null, language: null };
      try { local = readCompletion(localStorage); } catch { /* storage unavailable */ }
      const merged = reconcileCompletion(local, completionFromRecord(raw));
      if (merged.saveLocal) {
        try { saveCompletion(localStorage, merged.completion); } catch { /* keep the SQLite record */ }
      }
      if (merged.saveRemote) {
        void invoke("set_onboarding", { onboarding: onboardingRecord(merged.completion) }).catch(() => {});
      }
      if (merged.completion.done) setWizard(false);
    }).catch(() => {});
    return () => { active = false; };
  }, []);
  // A model path chosen on another machine, in a development build or in a
  // previous installation folder may not work in this build (for example, the
  // Balanced engine is not shipped). Prefer the same catalog model from the
  // current installation, and otherwise fall back to an installed Lite model
  // so dictation works right after install.
  useEffect(() => {
    if (!isTauri()) return;
    let active = true;
    const stored = localStorage.getItem("profile.path") || "";
    if (!stored) return;
    void (async () => {
      try {
        const models = await invoke<string[]>("local_speech_models").catch(() => [] as string[]);
        const leaf = (value: string) => value.split(/[\\/]/).pop() ?? "";
        const sameName = models.find((model) => leaf(model) === leaf(stored));
        if (sameName && sameName !== stored && /^vosk-model-/.test(leaf(stored))) {
          // Bundled models move with the installation folder.
          if (!active) return;
          localStorage.setItem("profile.path", sameName);
          window.dispatchEvent(new Event("lite-ready"));
          return;
        }
        if (isBalancedModel(stored)) {
          const balanced = await invoke<string | null>("gigaam_model").catch(() => null);
          if (typeof balanced === "string" && balanced) return;
        } else {
          const kind = await invoke<string>("speech_model_kind", { path: stored }).catch(() => "");
          if (kind === "lite") return;
          if (kind === "balanced") {
            const balanced = await invoke<string | null>("gigaam_model").catch(() => null);
            if (typeof balanced === "string" && balanced) return;
          }
        }
        const fallback =
          models.find((model) => leaf(model) === "vosk-model-small-ru-0.22") ??
          models.find((model) => model.includes("vosk-model"));
        if (!active || !fallback || fallback === stored) return;
        localStorage.setItem("profile.path", fallback);
        window.dispatchEvent(new Event("lite-ready"));
      } catch {
        /* keep the stored path */
      }
    })();
    return () => { active = false; };
  }, []);
  const [version, setVersion] = useState("1.0.0");
  const [externalState, setExternalState] = useState<ExternalState>(emptyState);
  const language = locale(prefs.language, navigator.language);
  const t = (ru: string, en: string) => language === "ru" ? ru : en;
  const title = (id: Page) => pages[id][language === "ru" ? 0 : 1];
  const unavailable = t("Настройка недоступна.", "Setting unavailable.");
  const updates = useUpdates(t);

  useEffect(() => { document.documentElement.lang = language; }, [language]);
  useEffect(() => {
    if (!isTauri()) return;
    invoke<string>("app_version").then(setVersion).catch(() => {});
    let active = true;
    const load = () => {
      invoke<ExternalState>("external_state")
        .then(next => { if (active) setExternalState(next); })
        .catch(() => {});
    };
    load();
    window.addEventListener("external-changed", load);
    return () => {
      active = false;
      window.removeEventListener("external-changed", load);
    };
  }, []);
  const usage = indicatorText(externalState, t);
  function update(patch: Partial<Appearance>) {
    const next = { ...prefs, ...patch };
    setPrefs(next);
    try { localStorage.setItem(key, JSON.stringify(next)); setFailed(false); }
    catch { setFailed(true); }
  }

  return <div className="shell" data-theme={prefs.theme} style={{ "--alpha": prefs.opacity / 100 } as React.CSSProperties}>
    <aside>
      <header><img src={logo} alt="" width="32" height="32"/><b>ScribaDemon</b></header>
      <nav aria-label={t("Разделы", "Sections")}>
        {(Object.keys(pages) as Page[]).map(id =>
          <button key={id} title={title(id)} aria-label={title(id)}
            aria-current={page === id ? "page" : undefined} onClick={() => setPage(id)}>
            <Icon name={id}/><span>{title(id)}</span>
          </button>)}
      </nav>
    </aside>
    <article>
      <div className="top"><h1>{title(page)}</h1>
        <small title={usage || undefined}><Icon name="privacy"/>{usage || t("Локально", "Local only")}</small>
      </div>
      <Microphone t={t} page={page} open={() => setPage("dictation")}
        format={text => formatTranscript(text, transcript.mode, transcript.dictionary)}
        dictionary={text => applyDictionary(text, transcript.dictionary)}
        commands={text => applyVoiceCommands(text, voiceCommands)}
        external={externalState}/>
      {wizard && page === "home" ? <SetupWizard t={t} onDone={() => setWizard(false)}/> : page === "home" ? <>
        <div className="hero">
          <Wave/>
          <h2>{t("Локальная диктовка", "Local dictation")}</h2>
          <p>{t("Выберите микрофон и папку модели Vosk.", "Select a microphone and Vosk model folder.")}</p>
          <button onClick={() => setPage("dictation")}><Icon name="mic"/>{t("Настроить диктовку", "Set up dictation")}</button>
          <button onClick={() => setWizard(true)}><Icon name="arrow"/>{t("Мастер первого запуска", "First-run setup")}</button>
        </div>
        <h3>{t("Состояние", "Status")}</h3>
        <div className="grid">
          <button onClick={() => setPage("mic")}><Icon name="mic"/><span>{title("mic")}<small>{t("Выключен","Off")}</small></span><Icon name="arrow"/></button>
          <button onClick={() => setPage("models")}><Icon name="models"/><span>{t("Модель","Model")}<small>{t("Не выбрана","None selected")}</small></span><Icon name="arrow"/></button>
          <section><Icon name="chip"/><span>{t("Ускорение","Acceleration")}<small>{t("Не используется","Inactive")}</small></span></section>
          <section><Icon name="translate"/><span>{t("Языки","Languages")}<small>{t("Русский и английский","Russian and English")}</small></span></section>
        </div>
        <details open>
          <summary><Icon name="power"/>{t("Запуск приложения","Startup")}</summary>
          {!isTauri() && <p>{t("Для изменения настроек запустите приложение Windows.", "Launch the Windows app to change these settings.")}</p>}
          <Toggle setting="autostart" unavailable={unavailable} title={t("Запускать вместе с Windows","Start with Windows")}
            note={t("При входе в вашу учётную запись","When you sign in")} />
          <Toggle setting="start_hidden" unavailable={unavailable} title={t("Запускать в трее","Start in tray")}
            note={t("Скрывать окно при запуске","Hide the window at startup")} />
        </details>
        <footer>{t("После закрытия окна приложение остаётся в трее. Для выхода щёлкните правой кнопкой по значку и выберите «Выход».", "Closing the window keeps the app in the system tray. To quit, right-click the icon and select «Выход».")}</footer>
      </> : page === "models" ? <Models t={t}/> : page === "translate" ? <TranslationSettings t={t}/> :
      page === "api" ? <ExternalApi t={t}/> : page === "appearance" ? <>
        <h3>{t("Тема","Theme")}</h3>
        <div className="themes">
          {(["system","light","graphite"] as const).map(theme => <button key={theme} aria-pressed={prefs.theme === theme}
            onClick={() => update({theme})}><i className={theme}/>{{
              system:t("Системная","System"), light:t("Светлая","Light"), graphite:t("Графитовая","Graphite")
            }[theme]}</button>)}
        </div>
        <section>
          <label>{t("Язык интерфейса","Interface language")}
            <select value={prefs.language} onChange={e => update({language: e.target.value as Appearance["language"]})}>
              <option value="system">{t("Как в Windows", "Follow Windows")}</option>
              <option value="ru">Русский</option><option value="en">English</option>
            </select>
          </label>
        </section>
        <section>
          <label>{t("Непрозрачность панелей", "Panel opacity")}
            <input type="range" min="40" max="100" step="5" value={prefs.opacity} onChange={e => update({opacity:e.target.valueAsNumber})}/>
            <output>{prefs.opacity}%</output>
          </label>
        </section>
        {failed && <p role="alert">{t("Не удалось сохранить изменения.","Could not save your changes.")}</p>}
      </> : page === "format" ? <FormatMode t={t} value={transcript.mode}
        onChange={mode => updateTranscript({...transcript, mode})}/> :
      page === "dictionary" ? <DictionarySettings t={t} rules={transcript.dictionary}
        onChange={dictionary => updateTranscript({...transcript, dictionary})}/> :
      page === "drafts" ? <Drafts t={t}/> :
      page === "dictation" ? <CommandSettings t={t} commands={voiceCommands}
        onChange={updateVoiceCommands}/> :
      page === "history" ? <History t={t}/> : page === "privacy" ? <PrivacySettings t={t}/> :
      (page === "mic" || page === "keys") ? null : page === "diagnostics" ? <Diagnostics t={t}/> : page === "about" ?
        <About t={t} version={version} updates={updates}/> :
        <section>
          <h2>{t("Раздел в разработке", "Under development")}</h2>
        </section>}
    </article>
  </div>;
}

createRoot(document.getElementById("root")!).render(location.search === "?overlay" ? <Floating/> : <App />);
