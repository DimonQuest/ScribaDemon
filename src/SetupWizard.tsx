import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { recording, type Capture } from "./recording";
import {
  STEPS, initialWizard, advance, gotoStep, canAdvance, applyMeasurement, selectProfile,
  setLanguage, saveCompletion, ALL_PROFILES, SUPPORTED_PROFILES, MODELS, BALANCED_LANGUAGE,
  LITE_RAM_BUDGET_MIB, modelPathFor, languageFromModel, onboardingRecord, recommendProfile,
  type WizardState, type Language
} from "./onboarding";
import type { Metrics } from "./diagnostics";

type Translate = (ru: string, en: string) => string;
type TranslationSettings = { enabled: boolean; python: string; worker: string; models: string };
type TranslationState = { settings: TranslationSettings; external?: boolean };
type ModelStatus = {
  catalog: { name: string; size: number }[];
  bytes: number[];
  active: string;
  speed: number;
  verifying: boolean;
  error: string | null;
};
type AddonStatus = { active: boolean; bytes: number; total: number; speed: number; verifying: boolean; error: string | null };
const mb = (value: number) => (value / 1048576).toFixed(1);
const modelMessages: Record<string, [string, string]> = {
  network: ["Не удалось скачать модель. Проверьте подключение к интернету и попробуйте снова.",
    "Could not download the model. Check the internet connection and try again."],
  checksum: ["Контрольная сумма модели не совпадает. Повторите загрузку.", "The model checksum does not match. Download it again."],
  disk: ["Проверьте свободное место и доступ к папке.", "Check the free disk space and folder permissions."],
  busy: ["Дождитесь окончания текущей операции.", "Wait for the current operation to finish."],
  model: ["Модель недоступна в каталоге.", "The model is not available in the catalog."],
  runtime: ["Не удалось запустить загрузку. Проверьте curl.exe и tar.exe в Windows.", "Could not start the download. Check curl.exe and tar.exe in Windows."],
  archive: ["Архив модели повреждён. Повторите загрузку.", "The model archive is damaged. Download it again."]
};

const stepTitles: [string, string][] = [
  ["Микрофон", "Microphone"], ["Язык и модель", "Language and model"], ["Перевод", "Translation"],
  ["Проверка скорости", "Speed check"], ["Профиль", "Profile"]
];

function configuredModel(): string {
  try { return localStorage.getItem("profile.path") || localStorage.getItem("profile.model") || ""; }
  catch { return ""; }
}

export function SetupWizard({ t, onDone }: { t: Translate; onDone: () => void }) {
  const desktop = isTauri();
  const [state, setState] = useState<WizardState>(() => {
    let device = "";
    try { device = localStorage.getItem("profile.device") || ""; } catch { /* no storage */ }
    const language = languageFromModel(configuredModel()) ?? "ru";
    return { ...initialWizard(language), device };
  });
  const [devices, setDevices] = useState<string[]>([]);
  const [models, setModels] = useState<string[]>([]);
  const [balancedModel, setBalancedModel] = useState("");
  const [settings, setSettings] = useState<TranslationSettings>();
  const [translationExternal, setTranslationExternal] = useState(false);
  const [error, setError] = useState("");
  const [pending, setPending] = useState(false);
  const [finishing, setFinishing] = useState(false);
  const [modelJob, setModelJob] = useState<{ name: string; bytes: number; size: number; speed: number } | null>(null);
  const [modelError, setModelError] = useState("");
  const [addon, setAddon] = useState<AddonStatus | null>(null);
  const [snapshot, setSnapshot] = useState<Capture>({ phase: "off", level: 0 });
  const stopTimer = useRef<number | undefined>(undefined);

  const recorder = useState(() => recording({
    // The wizard only measures speed and level: a test capture must not bind a
    // place or leave a dictation draft/history row behind.
    start: (device, model) => invoke("start_capture", { device, model, suppress: false, pause: 0, measure: true }),
    level: id => invoke("capture_level", { id }),
    cancel: id => invoke("cancel_capture", { id }),
    stop: id => invoke("stop_capture", { id })
  }, setSnapshot))[0];
  const { phase, level } = snapshot;
  const busy = phase !== "off";

  const profile = state.profile ?? "lite";
  const modelPath = modelPathFor(models, state.language, configuredModel(), profile, balancedModel);
  const modelReady = modelPath !== "";
  // The speed/memory test always records with the Lite model; Balanced is a
  // manual choice and its GigaAM worker is not part of that measurement.
  const testModelPath = modelPathFor(models, state.language, configuredModel(), "lite");
  const testReady = testModelPath !== "";
  const measurement = state.measurement;
  const advice = recommendProfile(measurement, state.language);
  const ram = measurement?.ramMiB ?? null;
  const step = STEPS[state.step];

  useEffect(() => {
    if (!desktop) return;
    void invoke<string[]>("microphones").then(setDevices).catch(() => setDevices([]));
    void invoke<string[]>("local_speech_models").then(setModels).catch(() => setModels([]));
    void invoke<string | null>("gigaam_model").then(path => setBalancedModel(path ?? "")).catch(() => setBalancedModel(""));
    const model = configuredModel();
    void invoke<TranslationState>("translation_state", { model })
      .then(next => {
        setSettings(next.settings);
        setTranslationExternal(next.external === true);
      })
      .catch(() => {
        setSettings(undefined);
        setTranslationExternal(false);
      });
    return () => { void recorder.cancel(); window.clearTimeout(stopTimer.current); };
  }, [desktop, recorder]);

  // The installer ships without speech models: the wizard offers to download
  // the model for the chosen language right here and shows the progress.
  async function downloadModel(name: string) {
    setModelError("");
    try {
      await invoke("model_action", { action: "start", value: name });
      setModelJob({ name, bytes: 0, size: 0, speed: 0 });
    } catch (failure) {
      setModelError(String(failure));
    }
  }

  useEffect(() => {
    if (!desktop || !modelJob) return;
    let active = true;
    const name = modelJob.name;
    const tick = async () => {
      try {
        const next = await invoke<ModelStatus>("model_status");
        if (!active) return;
        const index = next.catalog.findIndex(item => item.name === name);
        const size = index >= 0 ? next.catalog[index].size : 0;
        const bytes = index >= 0 ? next.bytes[index] ?? 0 : 0;
        setModelJob({ name, bytes, size, speed: next.speed });
        if (!next.active && !next.verifying) {
          const list = await invoke<string[]>("local_speech_models").catch(() => [] as string[]);
          if (!active) return;
          setModels(list);
          if (next.error) setModelError(next.error);
          setModelJob(null);
        }
      } catch {
        /* retry on the next tick */
      }
    };
    void tick();
    const handle = window.setInterval(() => { void tick(); }, 600);
    return () => { active = false; window.clearInterval(handle); };
  }, [desktop, modelJob?.name]);

  const languageModel = MODELS[state.language];
  const downloadControl = !modelReady && (modelJob
    ? <p role="status" aria-live="polite">
        {t("Скачивание модели", "Downloading model")}: {mb(modelJob.bytes)} / {mb(modelJob.size)} {t("МБ", "MB")} · {mb(modelJob.speed)} {t("МБ/с", "MB/s")}
      </p>
    : <div className="actions">
        <button className="primary" disabled={!desktop} onClick={() => void downloadModel(languageModel)}>
          {t(`Скачать модель ${languageModel}`, `Download model ${languageModel}`)}
        </button>
      </div>);

  // Balanced (GigaAM) is a downloadable add-on (~670 MB): offer to install it
  // right here so a new user can pick either Lite or Balanced.
  useEffect(() => {
    if (!desktop) return;
    void invoke<AddonStatus>("balanced_addon_status").then(setAddon).catch(() => {});
  }, [desktop]);

  useEffect(() => {
    if (!desktop || !addon?.active) return;
    let active = true;
    const handle = window.setInterval(() => {
      void invoke<AddonStatus>("balanced_addon_status").then(next => {
        if (!active) return;
        setAddon(next);
        if (!next.active) {
          if (next.error) setModelError(next.error);
          void invoke<string | null>("gigaam_model").then(path => setBalancedModel(path ?? "")).catch(() => {});
        }
      }).catch(() => {});
    }, 700);
    return () => { active = false; window.clearInterval(handle); };
  }, [desktop, addon?.active]);

  async function downloadBalanced() {
    setModelError("");
    try {
      await invoke("balanced_addon_start");
      setAddon({ active: true, bytes: 0, total: 0, speed: 0, verifying: false, error: null });
    } catch (failure) {
      setModelError(String(failure));
    }
  }

  const live = phase === "testing" || phase === "recording";
  useEffect(() => {
    if (!live) return;
    const handle = window.setInterval(() => { void recorder.poll(); }, 100);
    return () => window.clearInterval(handle);
  }, [live, recorder]);

  useEffect(() => {
    if (snapshot.error) setError(snapshot.error);
  }, [snapshot.error]);

  function leave(next: WizardState) {
    if (busy) { window.clearTimeout(stopTimer.current); void recorder.cancel(); }
    setState(next);
    setError("");
  }

  async function measureAfterStop() {
    window.clearTimeout(stopTimer.current);
    await recorder.stop().catch(() => {});
    const failure = recorder.state().error;
    if (failure) {
      setError(failure);
      setState(previous => applyMeasurement(previous, { mic: null, ram: null, ms: null, duration: null }));
      return;
    }
    try {
      const metrics = await invoke<Metrics>("diagnostics");
      setState(previous => applyMeasurement(previous, metrics));
    } catch {
      setError("diagnostics");
      setState(previous => applyMeasurement(previous, { mic: null, ram: null, ms: null, duration: null }));
    }
  }

  async function startTest(model: string | null) {
    setError("");
    const path = model?.trim() || null;
    await recorder.start(state.device || null, path);
    const current = recorder.state();
    if (current.error) { setError(current.error); return; }
    // A cancelled/late open leaves the recorder off; never arm a timer for it.
    if (path !== null && current.phase === "recording") {
      stopTimer.current = window.setTimeout(() => { void measureAfterStop(); }, 5000);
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

  async function finish() {
    if (!state.profile || !modelReady || finishing) return;
    setFinishing(true);
    setError("");
    const completion = { done: true, profile: state.profile, language: state.language };
    try {
      localStorage.setItem("profile.path", modelPath);
      saveCompletion(localStorage, completion);
    } catch {
      setFinishing(false);
      setError("save");
      return;
    }
    window.dispatchEvent(new Event("lite-ready"));
    if (desktop) {
      try {
        await invoke("set_onboarding", { onboarding: onboardingRecord(completion) });
      } catch {
        // The local mirror is enough for this launch; startup migrates it into SQLite.
      }
    }
    setFinishing(false);
    onDone();
  }

  const errors: Record<string, string> = {
    device: t("Микрофон недоступен. Проверьте доступ в Windows и обновите список.", "Microphone unavailable. Check Windows permissions and refresh the list."),
    duplicate: t("Несколько микрофонов с одним именем. Переименуйте устройство в Windows.", "Duplicate microphone name. Rename the device in Windows."),
    busy: t("Микрофон уже используется. Повторите попытку.", "Microphone busy. Try again."),
    format: t("Микрофон отдаёт неподдерживаемый формат. Проверьте настройки Windows.", "The microphone format is unsupported. Check Windows settings."),
    expired: t("Сеанс записи завершён. Начните проверку заново.", "The recording session ended. Start the check again."),
    limit: t("Превышен лимит записи. Начните проверку заново.", "The recording limit was exceeded. Start the check again."),
    model: t("Не удалось открыть модель Vosk. Проверьте папку модели в разделе «Модели».", "Could not open the Vosk model. Check the model folder in Models."),
    runtime: t("Не найдены библиотеки Vosk рядом с приложением.", "Vosk libraries were not found next to the application."),
    recognition: t("Не удалось распознать тестовую запись. Проверьте модель и микрофон.", "Could not transcribe the test recording. Check the model and microphone."),
    engine: t("Не удалось запустить локальный движок распознавания. Проверьте Python и воркер GigaAM.", "Could not start the local speech engine. Check the GigaAM Python environment and worker."),
    diagnostics: t("Не удалось получить данные диагностики.", "Could not read the diagnostics."),
    translation: t("Не удалось сохранить настройки перевода.", "Could not save the translation settings."),
    save: t("Не удалось сохранить настройки мастера.", "Could not save the wizard settings.")
  };

  const profileStatus = state.recommended
    ? t(`Рекомендация: ${state.recommended.toUpperCase()} · ${MODELS[state.language]}`,
        `Recommendation: ${state.recommended.toUpperCase()} · ${MODELS[state.language]}`)
    : advice.reason === "estimating"
      ? t("Оцениваем время: рекомендации нет — выберите профиль вручную.",
          "Estimating time: no recommendation yet — choose a profile manually.")
      : advice.reason === "memory"
        ? ram === null
          ? t("Нет данных о памяти для рекомендации — выберите профиль вручную.",
              "No memory data for a recommendation — choose a profile manually.")
          : t(`Память ${ram} MiB выше бюджета Lite (${LITE_RAM_BUDGET_MIB} MiB): рекомендации нет — выберите профиль вручную.`,
              `Memory ${ram} MiB exceeds the Lite budget (${LITE_RAM_BUDGET_MIB} MiB): no recommendation — choose a profile manually.`)
        : t("Данные недоступны: рекомендации нет — выберите профиль вручную.",
            "No data available: no recommendation — choose a profile manually.");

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
            window.dispatchEvent(new Event("profile-device"));
            setState(previous => ({ ...previous, device }));
          }}>
          <option value="">{t("По умолчанию в Windows", "Windows default")}</option>
          {state.device && !devices.includes(state.device) &&
            <option value={state.device}>{state.device} · {t("Недоступен", "Unavailable")}</option>}
          {devices.map((name, index) => <option key={index}>{name}</option>)}
        </select>
      </label>
      <div className="actions">
        <button disabled={!desktop || busy} onClick={() => void invoke<string[]>("microphones").then(setDevices).catch(() => setDevices([]))}>
          {t("Обновить список", "Refresh devices")}</button>
        <button disabled={!desktop || busy} onClick={() => void startTest(null)}>{t("Проверить микрофон", "Test microphone")}</button>
        {busy && <button onClick={() => leave(state)}>{t("Остановить проверку", "Stop check")}</button>}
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
        : t("Модель ещё не скачана. Нажмите «Скачать» — она загрузится (около 44 МБ) и появится в «Моделях».",
          "The model is not downloaded yet. Press Download — it will be fetched (about 44 MB) and appear in Models.")}</p>
      {downloadControl}
    </>}

    {step === "translation" && <>
      <label><span>{t("Перевод по раскладке", "Translate by keyboard layout")}
        <small>{translationExternal
          ? t("Перевод выполняется через внешний API, настроенный в разделе «Внешние API»; текст расшифровки будет отправлен этому сервису.",
              "Translation uses the external API configured on the External APIs page; transcript text will be sent to that service.")
          : t("Текст не покидает компьютер; направление определяется раскладкой поля.",
              "Text never leaves the computer; the direction follows the target field layout.")}</small></span>
        <input type="checkbox" role="switch" disabled={!desktop || !settings || pending}
          checked={settings?.enabled ?? false} onChange={event => void toggleTranslation(event.target.checked)}/>
      </label>
      {translationExternal && <p role="status">{t(
        "Внешний перевод отправляет текст расшифровки выбранному провайдеру. Локальные файлы модели при этом не используются.",
        "External translation sends transcript text to the selected provider. Local model files are not used.")}</p>}
      {!desktop && <small>{t("Настройки перевода доступны в приложении Windows.", "Translation settings are available in the Windows app.")}</small>}
      {desktop && !settings && <small>{t("Настройки перевода пока не загружены.", "The translation settings are not loaded yet.")}</small>}
      {settings && !settings.enabled && <small>{t("Перевод можно включить позже в разделе «Перевод».",
        "Translation can be enabled later in the Translation section.")}</small>}
    </>}

    {step === "measure" && <>
      {measurement === null && <p>{t("Тестовая запись измеряет скорость распознавания и объём памяти даже без GPU.",
        "A test recording measures transcription speed and memory usage even without a GPU.")}</p>}
      {measurement?.state === "measured" && <p role="status">
        {t("Скорость", "Speed")}: <strong>{measurement.speed ?? "—"}×</strong> · {t("Память", "Memory")}: <strong>{measurement.ramMiB === null ? t("нет данных", "unavailable") : `${measurement.ramMiB} MiB`}</strong></p>}
      {measurement?.state === "estimating" && <p role="status">
        {t("Оцениваем время: данных распознавания пока нет, известен объём памяти", "Estimating time: no transcription data yet, memory is known")}
        {measurement.ramMiB !== null ? ` — ${measurement.ramMiB} MiB` : ""}.</p>}
      {measurement?.state === "unavailable" && <p role="status">
        {t("Данные недоступны: выберите профиль вручную.", "No data available: choose a profile manually.")}</p>}
      <div className="actions">
        <button className="primary" disabled={!desktop || busy || !testReady}
          onClick={() => void startTest(testModelPath)}>{t("Записать тест (5 с)", "Record test (5 s)")}</button>
        {phase === "recording" && <button onClick={() => void measureAfterStop()}>{t("Остановить и измерить", "Stop and measure")}</button>}
        {measurement === null && <button onClick={() => leave(applyMeasurement(state, { mic: null, ram: null, ms: null, duration: null }))}>
          {t("Пропустить", "Skip")}</button>}
      </div>
      {!testReady && <small>{t("Скачайте модель, чтобы записать тест.", "Download the model to record a test.")}</small>}
    </>}

    {step === "profile" && <>
      <p role="status">{profileStatus}</p>
      <div className="actions">
        {ALL_PROFILES.map(profile => {
          const supported = (SUPPORTED_PROFILES as readonly string[]).includes(profile);
          const available = supported && (profile !== "balanced"
            || (state.language === BALANCED_LANGUAGE && balancedModel !== ""));
          const reason = !supported ? t("Недоступно в этой версии", "Unavailable in this release")
            : profile === "balanced" && state.language !== BALANCED_LANGUAGE
              ? t("Balanced распознаёт только русскую речь", "Balanced recognizes Russian speech only")
              : profile === "balanced" && !balancedModel
                ? t("GigaAM не найден на этом компьютере", "GigaAM was not found on this computer")
                : undefined;
          return <button key={profile} aria-pressed={state.profile === profile} disabled={!available}
            title={reason}
            onClick={() => leave(selectProfile(state, profile))}>{profile.toUpperCase()}</button>;
        })}
      </div>
      <small>{t("Lite — компактные модели Vosk на CPU. Balanced — GigaAM v3 CTC для русского языка (около 1,5 ГБ RAM, локальный Python-воркер; без потокового предпросмотра). Quality недоступна в этой версии.",
        "Lite uses compact Vosk models on CPU. Balanced uses GigaAM v3 CTC for Russian (about 1.5 GB RAM, a local Python worker; no streaming preview). Quality is unavailable in this release.")}</small>
      {state.language === BALANCED_LANGUAGE && !balancedModel && (addon?.active
        ? <p role="status" aria-live="polite">
            Balanced: {mb(addon.bytes)} / {mb(addon.total)} {t("МБ", "MB")} · {mb(addon.speed)} {t("МБ/с", "MB/s")}
          </p>
        : <div className="actions">
            <button className="primary" disabled={!desktop} onClick={() => void downloadBalanced()}>
              {t("Скачать Balanced (GigaAM, ≈670 МБ)", "Download Balanced (GigaAM, ≈670 MB)")}
            </button>
          </div>)}
      {state.profile && <p role="status">{state.manual ? t("Выбрано вручную", "Chosen manually") : t("Выбрано", "Selected")}: <strong>{state.profile.toUpperCase()}</strong></p>}
      {!modelReady && <p role="status">{state.profile === "balanced"
        ? t("Для Balanced нужна локальная модель GigaAM и Python-воркер (work/cache/giga).",
            "Balanced needs the local GigaAM model and Python worker (work/cache/giga).")
        : t(`Для завершения нужна локальная модель ${MODELS[state.language]}.`,
            `Finishing requires the local model ${MODELS[state.language]}.`)}</p>}
      {state.profile !== "balanced" && downloadControl}
    </>}

    {modelError && <p role="alert">{(() => { const message = modelMessages[modelError]; return message ? t(message[0], message[1]) : t("Не удалось скачать модель.", "Could not download the model."); })()}</p>}
    {error && <p role="alert">{errors[error] || t("Операция не выполнена.", "Operation failed.")}</p>}

    <div className="actions">
      <button disabled={state.step === 0} onClick={() => leave(gotoStep(state, state.step - 1))}>
        {t("Назад", "Back")}</button>
      {state.step < STEPS.length - 1
        ? <button className="primary" disabled={!canAdvance(state)} onClick={() => leave(advance(state))}>
            {t("Далее", "Next")}</button>
        : <button className="primary" disabled={!state.profile || !modelReady || finishing} onClick={() => void finish()}>
            {t("Завершить настройку", "Finish setup")}</button>}
      <button onClick={onDone}>{t("Закрыть", "Close")}</button>
    </div>
    <small>{t("Мастер можно открыть позже с главной страницы.",
      "The wizard can be reopened later from the home page.")}</small>
  </section>;
}
