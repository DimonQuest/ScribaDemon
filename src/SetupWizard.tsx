import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { recording, type Capture } from "./recording";
import {
  STEPS, initialWizard, advance, gotoStep, canAdvance, applyMeasurement, selectProfile,
  setLanguage, saveCompletion, ALL_PROFILES, SUPPORTED_PROFILES, MODELS,
  type WizardState, type Language
} from "./onboarding";
import type { Metrics } from "./diagnostics";

type Translate = (ru: string, en: string) => string;
type TranslationSettings = { enabled: boolean; python: string; worker: string; models: string };
type TranslationState = { settings: TranslationSettings };

const stepTitles: [string, string][] = [
  ["Микрофон", "Microphone"], ["Язык и модель", "Language and model"], ["Перевод", "Translation"],
  ["Проверка скорости", "Speed check"], ["Профиль", "Profile"]
];

export function SetupWizard({ t, onDone }: { t: Translate; onDone: () => void }) {
  const desktop = isTauri();
  const [state, setState] = useState<WizardState>(() => {
    let device = "";
    try { device = localStorage.getItem("profile.device") || ""; } catch { /* no storage */ }
    return { ...initialWizard(), device };
  });
  const [devices, setDevices] = useState<string[]>([]);
  const [models, setModels] = useState<string[]>([]);
  const [settings, setSettings] = useState<TranslationSettings>();
  const [error, setError] = useState("");
  const [pending, setPending] = useState(false);
  const [snapshot, setSnapshot] = useState<Capture>({ phase: "off", level: 0 });
  const stopTimer = useRef<number | undefined>(undefined);

  const recorder = useState(() => recording({
    start: (device, model) => invoke("start_capture", { device, model, suppress: false, pause: 0 }),
    level: id => invoke("capture_level", { id }),
    cancel: id => invoke("cancel_capture", { id }),
    stop: id => invoke("stop_capture", { id })
  }, setSnapshot))[0];
  const { phase, level } = snapshot;
  const busy = phase !== "off";

  useEffect(() => {
    if (!desktop) return;
    void invoke<string[]>("microphones").then(setDevices).catch(() => setDevices([]));
    void invoke<string[]>("local_speech_models").then(setModels).catch(() => setModels(() => []));
    const model = localStorage.getItem("profile.path") || localStorage.getItem("profile.model") || "";
    void invoke<TranslationState>("translation_state", { model })
      .then(next => setSettings(next.settings)).catch(() => setSettings(undefined));
    return () => { void recorder.cancel(); window.clearTimeout(stopTimer.current); };
  }, [desktop, recorder]);

  const live = phase === "testing" || phase === "recording";
  useEffect(() => {
    if (!live) return;
    const handle = window.setInterval(() => { void recorder.poll(); }, 100);
    return () => window.clearInterval(handle);
  }, [live, recorder]);

  function leave(next: WizardState) {
    if (busy) { window.clearTimeout(stopTimer.current); void recorder.cancel(); }
    setState(next);
    setError("");
  }

  async function measureAfterStop() {
    window.clearTimeout(stopTimer.current);
    await recorder.stop().catch(() => {});
    try {
      const metrics = await invoke<Metrics>("diagnostics");
      setState(previous => applyMeasurement(previous, metrics));
    } catch {
      setState(previous => applyMeasurement(previous, { mic: null, ram: null, ms: null, duration: null }));
    }
  }

  async function startTest(model: string | null) {
    setError("");
    try {
      await recorder.start(state.device || null, model);
      if (model !== null) stopTimer.current = window.setTimeout(() => { void measureAfterStop(); }, 5000);
    } catch {
      setError(String(model === null ? "device" : "model"));
    }
  }

  async function toggleTranslation(enabled: boolean) {
    if (!settings) return;
    setPending(true);
    try {
      await invoke("set_translation_settings", { settings: { ...settings, enabled } });
      setSettings({ ...settings, enabled });
      setState(previous => ({ ...previous, translation: enabled }));
      setError("");
    } catch {
      setError("translation");
    } finally {
      setPending(false);
    }
  }

  function finish() {
    if (!state.profile) return;
    const chosen = models.find(path => path.includes(MODELS[state.language])) ?? "";
    if (chosen) {
      localStorage.setItem("profile.path", chosen);
      window.dispatchEvent(new Event("lite-ready"));
    }
    saveCompletion(localStorage, { done: true, profile: state.profile, language: state.language });
    if (desktop) {
      void invoke("set_onboarding", {
        onboarding: { done: true, profile: state.profile, language: state.language }
      }).catch(() => {});
    }
    onDone();
  }

  const recommendation = state.measurement === null ? null : state.measurement;
  const modelReady = models.some(path => path.includes(MODELS[state.language]));
  const step = STEPS[state.step];

  return <section className="capture">
    <nav aria-label={t("Шаги мастера", "Wizard steps")}>
      {stepTitles.map(([ru, en], index) =>
        <button key={ru} aria-current={index === state.step ? "step" : undefined}
          disabled={index > state.step || state.done}
          onClick={() => leave(gotoStep(state, index))}>{index + 1}. {t(ru, en)}</button>)}
    </nav>
    <h2>{t("Мастер первого запуска", "First-run setup")}</h2>

    {step === "microphone" && <>
      <label>{t("Устройство ввода", "Input device")}
        <select value={state.device} disabled={busy || !desktop}
          onChange={event => {
            const device = event.target.value;
            try { localStorage.setItem("profile.device", device); } catch { /* keep session only */ }
            setState(previous => ({ ...previous, device }));
          }}>
          <option value="">{t("По умолчанию в Windows", "Windows default")}</option>
          {devices.map((name, index) => <option key={index}>{name}</option>)}
        </select>
      </label>
      <div className="actions">
        <button disabled={!desktop || busy} onClick={() => void invoke<string[]>("microphones").then(setDevices).catch(() => setDevices([]))}>
          {t("Обновить список", "Refresh devices")}</button>
        <button disabled={!desktop || busy} onClick={() => void startTest(null)}>{t("Проверить микрофон", "Test microphone")}</button>
      </div>
      <div className="meter" role="status">
        <span>{{ off: t("Проверьте уровень голоса", "Check your voice level"),
          opening: t("Подключение…", "Opening…"), testing: t("Проверка уровня", "Testing level"),
          recording: t("Идёт запись", "Recording"), processing: t("Распознавание…", "Transcribing…")
        }[phase]}</span>
        <progress aria-label={t("Уровень", "Input level")} value={level} max={100}/>
      </div>
      <small>{t("Говорите обычным голосом: полоса должна заполняться. Аудио не сохраняется.",
        "Speak normally: the bar should move. Audio is not stored.")}</small>
    </>}

    {step === "language" && <>
      <div className="actions">
        {(["ru", "en"] as Language[]).map(code =>
          <button key={code} aria-pressed={state.language === code}
            onClick={() => leave(setLanguage(state, code))}>{code === "ru" ? "Русский" : "English"}</button>)}
      </div>
      <p>{t("Модель", "Model")}: <strong>{MODELS[state.language]}</strong></p>
      <p role="status">{modelReady
        ? t("Модель доступна локально.", "The model is available locally.")
        : t("Модель ещё не загружена. Скачайте её в разделе «Модели» — мастер сможет измерить скорость после загрузки.",
          "The model is not downloaded yet. Download it in the Models section — the wizard can measure speed afterwards.")}</p>
    </>}

    {step === "translation" && <>
      <label><span>{t("Перевод по раскладке", "Translate by keyboard layout")}
        <small>{t("Текст не покидает компьютер; направление определяется раскладкой поля.",
          "Text never leaves the computer; the direction follows the target field layout.")}</small></span>
        <input type="checkbox" role="switch" disabled={!desktop || !settings || pending}
          checked={settings?.enabled ?? false} onChange={event => void toggleTranslation(event.target.checked)}/>
      </label>
      {!desktop && <small>{t("Настройки перевода доступны в приложении Windows.", "Translation settings are available in the Windows app.")}</small>}
      {settings && !settings.enabled && <small>{t("Перевод можно включить позже в разделе «Перевод».",
        "Translation can be enabled later in the Translation section.")}</small>}
    </>}

    {step === "measure" && <>
      {recommendation === null && <p>{t("Тестовая запись измеряет скорость распознавания и объём памяти даже без GPU.",
        "A test recording measures transcription speed and memory usage even without a GPU.")}</p>}
      {recommendation?.state === "measured" && <p role="status">
        {t("Скорость", "Speed")}: <strong>{recommendation.speed}×</strong> · {t("Память", "Memory")}: <strong>{recommendation.ramMiB} MiB</strong></p>}
      {recommendation?.state === "estimating" && <p role="status">
        {t("Оцениваем время: данных распознавания пока нет, известен объём памяти", "Estimating time: no transcription data yet, memory is known")}
        {recommendation.ramMiB !== null ? ` — ${recommendation.ramMiB} MiB` : ""}.</p>}
      {recommendation?.state === "unavailable" && <p role="status">
        {t("Данные недоступны: выберите профиль вручную.", "No data available: choose a profile manually.")}</p>}
      <div className="actions">
        <button className="primary" disabled={!desktop || busy || !modelReady}
          onClick={() => void startTest(MODELS[state.language])}>{t("Записать тест (5 с)", "Record test (5 s)")}</button>
        {busy && <button onClick={() => void measureAfterStop()}>{t("Остановить и измерить", "Stop and measure")}</button>}
        {recommendation === null && <button onClick={() => leave(applyMeasurement(state, { mic: null, ram: null, ms: null, duration: null }))}>
          {t("Пропустить", "Skip")}</button>}
      </div>
      {!modelReady && <small>{t("Скачайте модель, чтобы записать тест.", "Download the model to record a test.")}</small>}
    </>}

    {step === "profile" && <>
      <p role="status">{state.recommended
        ? t(`Рекомендация: ${state.recommended.toUpperCase()} · ${MODELS[state.language]}`,
            `Recommendation: ${state.recommended.toUpperCase()} · ${MODELS[state.language]}`)
        : t("Оцениваем время: рекомендации нет, выберите профиль вручную.",
            "Estimating time: no recommendation yet, choose a profile manually.")}</p>
      <div className="actions">
        {ALL_PROFILES.map(profile => {
          const supported = (SUPPORTED_PROFILES as readonly string[]).includes(profile);
          return <button key={profile} aria-pressed={state.profile === profile} disabled={!supported}
            title={supported ? undefined : t("Недоступно в этой версии", "Unavailable in this release")}
            onClick={() => leave(selectProfile(state, profile))}>{profile.toUpperCase()}</button>;
        })}
      </div>
      <small>{t("Поддерживается Lite: компактные модели Vosk на CPU. Balanced и Quality появятся вместе с другими движками.",
        "Lite is supported: compact Vosk models on CPU. Balanced and Quality arrive with other engines.")}</small>
      {state.profile && <p role="status">{t("Выбрано", "Selected")}: <strong>{state.profile.toUpperCase()}</strong></p>}
    </>}

    {error && <p role="alert">{{
      device: t("Микрофон недоступен. Проверьте доступ в Windows и обновите список.", "Microphone unavailable. Check Windows permissions and refresh the list."),
      model: t("Не удалось открыть модель Vosk.", "Could not open the Vosk model."),
      translation: t("Не удалось сохранить настройки перевода.", "Could not save the translation settings.")
    }[error] || t("Операция не выполнена.", "Operation failed.")}</p>}

    <div className="actions">
      <button disabled={state.step === 0} onClick={() => leave(gotoStep(state, state.step - 1))}>
        {t("Назад", "Back")}</button>
      {state.step < STEPS.length - 1
        ? <button className="primary" disabled={!canAdvance(state)} onClick={() => leave(advance(state))}>
            {t("Далее", "Next")}</button>
        : <button className="primary" disabled={!state.profile} onClick={finish}>
            {t("Завершить настройку", "Finish setup")}</button>}
      <button onClick={onDone}>{t("Закрыть", "Close")}</button>
    </div>
    <small>{t("Мастер можно открыть позже с главной страницы.",
      "The wizard can be reopened later from the home page.")}</small>
  </section>;
}
