import { useRef, useState, useEffect } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { recording, type Capture } from "./recording";

import {retention} from "./profiles";
import { DeliveryNotice, Unsent } from "./DeliveryNotice";
import { SaveDraft } from "./Drafts";
import { PlaceDrafts } from "./PlaceDrafts";
import { OverlayControl } from "./Floating";
import { Shortcuts } from "./ShortcutsPanel";
import { hotkeyAction, type ShortcutCommand } from "./shortcuts";
import { directionLabel, translationNotice } from "./translation";
import type { TranslationResult } from "./translation";
import { failureMessage, indicatorText, type ExternalState } from "./external";
import { captureError } from "./captureErrors";
import { isBalancedModel } from "./onboarding";

type Translate = (ru: string, en: string) => string;

export function Microphone({t, page, open, format, commands, dictionary, external}: {
  t: Translate;
  page: string;
  open: () => void;
  format: (text: string) => string;
  commands: (text: string) => { text: string; cancel?: boolean };
  dictionary: (text: string) => string;
  external: ExternalState;
}) {
  const held = useRef(false);
  const formatter = useRef(format);
  formatter.current = format;
  const commander = useRef(commands);
  commander.current = commands;
  const dictionaryRules = useRef(dictionary);
  dictionaryRules.current = dictionary;
  const externalState = useRef(external);
  externalState.current = external;
  const [unsent, setUnsent] = useState(new Map<number,string>());
  function dismiss(id:number) {
    setUnsent(previous => {
      const updated = new Map(previous);
      updated.delete(id);
      return updated;
    });
  }
  const visible = page === "mic" || page === "dictation";
  const [snapshot, setSnapshot] = useState<Capture>({phase:"off", level:0});
  const audio = useRef({suppress:false, pause:0});
  const draftTimer = useRef<number | undefined>(undefined);
  function saveEditedDraft(place: string, text: string) {
    if (draftTimer.current !== undefined) window.clearTimeout(draftTimer.current);
    draftTimer.current = window.setTimeout(() => {
      draftTimer.current = undefined;
      void (async () => {
        try {
          const current = await invoke<{title: string; version: number} | null>("place_draft", {place});
          if (!current) return;
          await invoke("save_place_draft", {place, title: current.title, text, expectedVersion: current.version});
        } catch { /* the draft editor reports its own save errors */ }
      })();
    }, 400);
  }
  function editTranscript(text: string) {
    const current = recorder.state();
    if (current.phase !== "off" || current.delivering) return;
    if (current.receipt === "inserted" || current.receipt === "confirm") return;
    setSnapshot(previous => previous.phase === "off" && previous.session === current.session
      ? {...previous, text, rendered: text}
      : previous);
    const session = current.session;
    if (session !== undefined) {
      setUnsent(previous => {
        if (!previous.has(session)) return previous;
        const next = new Map(previous);
        next.set(session, text);
        return next;
      });
    }
    const place = current.draftPlace ?? (current.saved ? current.place : undefined);
    if (place) saveEditedDraft(place, text);
  }
  const [recorder] = useState(() => recording({
    start: (device, model, place) => invoke("start_capture", {device, model, ...audio.current, place: place ?? null}),
    level: id => invoke("capture_level", {id}),
    preview: id => invoke("capture_preview", {id}),
    cancel: id => invoke("cancel_capture", {id}),
    format: text => formatter.current(text),
    dictionary: text => dictionaryRules.current(text),
    // Read the current provider on every dictation so saving the settings
    // takes effect without restarting the app or recreating the recorder.
    get enhance() {
      return externalState.current.enhance.external
        ? (text: string) => invoke<string>("enhance_text", { text })
        : undefined;
    },
    commands: text => commander.current(text),
    translate: (session, text) => invoke<TranslationResult>("translate_text", {session, text}),
    deliver: (id, text, confirm) => invoke("deliver_capture", {id,text,confirm}),
    stop: id => invoke("stop_capture", {id}),
    hold: (id, text) => invoke<string | null>("hold_place_draft", {id, text}),
    record: text => invoke("add_history", {text})
  }, next => {
    setSnapshot(next);
    const {session,receipt,rendered} = next;
    if (session === undefined || !receipt || !rendered || next.delivering) return;
    if (receipt === "inserted") dismiss(session);
    else setUnsent(previous => new Map(previous).set(session, rendered));
  }));
  const [devices, setDevices] = useState<string[]>([]);
  const [listingFailed, setListingFailed] = useState(false);
  const [device, setDevice] = useState(()=>localStorage.getItem("profile.device") || "");
  const [models, setModels] = useState<string[]>([]);
  const [model, setModel] = useState(()=>localStorage.getItem("profile.path") || localStorage.getItem("profile.model") || "");
  const [queued,setQueued]=useState("");
  useEffect(()=>{
    if (!isTauri()) return;
    void invoke("set_retention",{minutes:retention(localStorage.getItem("profile.idle"))}).catch(console.error);
    const apply=()=>{
      const path=localStorage.getItem("profile.path") || "";
      setQueued(path);
      // Balanced (GigaAM) loads its model in a background worker; warming it
      // here hides the cold start behind the user's next dictation.
      if (isBalancedModel(path)) void invoke("gigaam_prewarm").catch(() => {});
    };
    const applyDevice=()=>setDevice(localStorage.getItem("profile.device") || "");
    if (isBalancedModel(localStorage.getItem("profile.path"))) void invoke("gigaam_prewarm").catch(() => {});
    window.addEventListener("lite-ready",apply);
    window.addEventListener("profile-device",applyDevice);
    return ()=>{
      window.removeEventListener("lite-ready",apply);
      window.removeEventListener("profile-device",applyDevice);
    };
  },[]);
  useEffect(()=>{
    if (queued && snapshot.phase==="off") {
      setModel(queued);
      setQueued("");
    }
  },[queued,snapshot.phase]);
  const desktop = isTauri();
  function refresh() {
    if (!desktop) return;
    invoke<string[]>("microphones").then(names => {
      setListingFailed(false);
      setDevices(names);
    }).catch(() => setListingFailed(true));
  }
  useEffect(() => {
    refresh();
    if (desktop) invoke<string[]>("local_speech_models").then(paths => {
      setModels(paths);
      setModel(current => current || paths[0] || "");
    }).catch(() => {});
    return () => { void recorder.cancel(); };
  }, [recorder]);
  const {phase, level, text, preview, error} = snapshot;
  const live = phase === "recording" || phase === "testing";
  const busy = phase !== "off";
  useEffect(() => {
    if (desktop) void invoke("capture_indicator", {live}).catch(() => {});
  }, [live, desktop]);
  useEffect(() => {
    if (phase === "off") held.current = false;
  }, [phase]);
  useEffect(() => {
    if (!live) return;
    const handle = window.setInterval(() => { void recorder.poll(); }, 100);
    return () => window.clearInterval(handle);
  }, [live, recorder]);

  useEffect(() => {
    if (!visible && recorder.state().phase !== "off") void recorder.cancel();
  }, [page]);
  function shortcut(command: ShortcutCommand) {
    const action = hotkeyAction(command, recorder.state().phase, held.current);
    if (action === "start") {
      held.current = command === "start";
      open();
      void recorder.start(device || null, model.trim());
    } else if (action === "cancel" || action === "stop") {
      held.current = false;
      void recorder[action]();
    }
  }
  function continueDraft(place: string) {
    if (recorder.state().phase !== "off") return;
    open();
    void recorder.start(device || null, model.trim(), place);
  }
  const usage = indicatorText(external, t);
  const speechExternal = external.speech.external;
  const shortcuts = <><OverlayControl t={t} visible={visible} usage={usage} snapshot={text === undefined ? snapshot : {...snapshot, text: (snapshot.rendered ?? format(text)) || t("Речь не обнаружена.", "No speech detected.")}} action={shortcut} onEdit={editTranscript}/><Shortcuts key="shortcuts" visible={page === "keys"} t={t} onCommand={shortcut}/></>;
  const placePanel = <PlaceDrafts t={t} snapshot={snapshot} busy={busy}
    visible={page === "home" || page === "dictation" || page === "mic"}
    canContinue={speechExternal || Boolean(model.trim())} onContinue={continueDraft}/>;
  if (!visible) return <>{shortcuts}{placePanel}</>;
  const deviceHelp = t("Подключите микрофон, разрешите доступ для классических приложений в параметрах Windows и обновите список.",
    "Reconnect your microphone, allow desktop microphone access in Windows settings and refresh the list.");
  return <>{shortcuts}{placePanel}<section className="capture">
    {usage && <p className="external-usage" role="status">{usage}</p>}
    <label>{t("Подавлять тихий шум в паузах", "Reduce low noise in pauses")}
      <input type="checkbox" defaultChecked={audio.current.suppress} disabled={busy} onChange={e => {audio.current.suppress=e.target.checked;}} />
    </label>
    <label>{t("Автоостановка после паузы", "Stop after silence")}
      <select defaultValue={audio.current.pause} disabled={busy} onChange={e => {audio.current.pause=Number(e.target.value);}}>
        <option value="0">{t("Выключена", "Off")}</option>
        {[2,5,10].map(s => <option key={s} value={s}>{s} {t("с","s")}</option>)}
      </select>
    </label>
    <label>{t("Устройство ввода", "Input device")}
      <select value={device} disabled={busy || !desktop} onChange={event => {
        const next = event.target.value;
        try { localStorage.setItem("profile.device", next); } catch { /* keep session only */ }
        setDevice(next);
      }}>
        <option value="">{t("По умолчанию в Windows", "Windows default")}</option>
        {device && !devices.includes(device) && <option value={device}>{device} · {t("Недоступен", "Unavailable")}</option>}
        {devices.map((name, i) => <option key={i}>{name}</option>)}
      </select>
    </label>
    <div className="actions">
      <button disabled={busy || !desktop} onClick={refresh}>{t("Обновить список", "Refresh devices")}</button>
      <button disabled={busy || !desktop} onClick={() => recorder.start(device || null, null)}>{t("Проверить микрофон", "Test microphone")}</button>
    </div>
    {listingFailed && <p role="alert">{deviceHelp}</p>}
    <label>{t("Папка модели распознавания", "Speech model folder")}
      <input type="text" list="models" disabled={busy || !desktop} value={model}
        placeholder="C:\Models\vosk-model-small-ru-0.22" spellCheck={false} onChange={e => {
          localStorage.removeItem("profile.path");
          localStorage.setItem("profile.model", e.target.value);
          setModel(e.target.value);
        }}/>
      <datalist id="models">{models.map(path => <option key={path} value={path}/>)}</datalist>
    </label>
    {speechExternal && <small>{t(
      "Распознавание идёт через внешний API; выбранная папка модели задаёт язык речи для перевода и локально не загружается.",
      "Speech recognition uses the external API; the selected model folder only supplies the speech language for translation and is not loaded locally."
    )}</small>}
    <small>{t("Аудио не сохраняется. Остановите запись в течение 30 минут. При выходе из раздела запись отменяется.",
      "Audio stays in memory. Stop within 30 minutes. Leaving this section cancels recording.")}</small>
    <div className="meter">
      <span role="status">{{
        off:t("Микрофон выключен", "Microphone off"), testing:t("Проверка уровня", "Testing level"),
        recording:t("Идёт запись", "Recording"), opening:t("Подключение…", "Opening…"),
        processing:t("Распознавание…", "Transcribing…")
      }[phase]}</span>
      <progress aria-label={t("Уровень", "Input level")} value={level} max={100}/>
    </div>
    <div className="actions">
      {busy ? <>
        {phase === "recording" && <button className="primary" onClick={() => recorder.stop()}>{t("Остановить и распознать", "Stop and transcribe")}</button>}
        <button disabled={snapshot.delivering} onClick={() => recorder.cancel()}>{phase === "testing" ? t("Завершить проверку","End test") : t("Отменить","Cancel")}</button>
      </> : <button className="primary" disabled={!desktop || (!speechExternal && !model.trim())} onClick={() => recorder.start(device || null, model.trim())}>
        {t("Начать диктовку", "Start dictation")}</button>}
    </div>
    {!desktop && <small>{t("Запись доступна в приложении Windows.", "Recording requires the Windows application.")}</small>}
    {error && <p role="alert">{captureError(error, t) || failureMessage(error, t) || deviceHelp}</p>}
    {preview && phase === "recording" && <div className="transcript">{preview}</div>}
    {text !== undefined && <div role="status"><h3>{t("Расшифровка", "Transcript")}</h3>
      <div className="transcript">{(snapshot.rendered ?? format(text)) || t("Речь не обнаружена.", "No speech detected.")}</div>
      {snapshot.enhancement && <small className="translation-notice" role="alert">
        {failureMessage(snapshot.enhancement, t) ?? t("Не удалось улучшить текст — оставлен исходный.", "Text enhancement failed — source text kept.")}
      </small>}
      {snapshot.translation && <>
        <small className="translation-direction">{directionLabel(snapshot.translation, t)}</small>
        {translationNotice(snapshot.translation, t) && <small className="translation-notice">
          {translationNotice(snapshot.translation, t)}
        </small>}
      </>}
      {snapshot.place && (snapshot.conflict ? <small role="status">{t(
        snapshot.conflict === "deleted"
          ? "Черновик этого места удалён. Поздний фрагмент сохранён отдельным черновиком и не восстановил удалённый текст."
          : snapshot.conflict === "stale"
            ? "Черновик этого места изменён вручную. Поздний фрагмент сохранён отдельным черновиком."
            : "Черновик этого места изменился. Поздний фрагмент сохранён отдельным черновиком.",
        snapshot.conflict === "deleted"
          ? "This place's draft was deleted. The late fragment was saved as a separate draft and did not restore the deleted text."
          : snapshot.conflict === "stale"
            ? "This place's draft was edited manually. The late fragment was saved as a separate draft."
            : "This place's draft changed. The late fragment was saved as a separate draft.")}</small>
        : <small role="status">{t(
          "Место ввода изменилось: фрагмент сохранён в черновике этого места, микрофон выключен.",
          "Input place changed: the fragment was saved to that place's draft, microphone is off.")}</small>)}
      {snapshot.saved && !snapshot.place && <small role="status">{t(
        "Место ввода не определено: фрагмент сохранён отдельным черновиком, микрофон выключен.",
        "The input place is unknown: the fragment was saved as a separate draft, microphone is off.")}</small>}
      <DeliveryNotice key={snapshot.session} snapshot={snapshot} confirm={recorder.confirm} t={t}/>
      {!snapshot.saved && !snapshot.place && <SaveDraft key={snapshot.session ?? text} t={t} text={snapshot.rendered ?? format(text)}/>}
    </div>}
    <Unsent items={unsent} dismiss={dismiss} t={t}/>
  </section></>;
}
