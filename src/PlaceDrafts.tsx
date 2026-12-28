import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import type { Capture } from "./recording";
import { placeDrafts, type PlaceDraft, type PlaceReceipt, type PlaceState } from "./placeDraftState";
import { Copy } from "./DeliveryNotice";

type T = (ru: string, en: string) => string;
type DraftList = [number, PlaceDraft[]];

function label(draft: PlaceDraft, t: T) {
  return draft.title || `${t("Черновик", "Draft")} ${draft.id}`;
}

export function PlaceDrafts({t, visible, snapshot, busy, canContinue, onContinue}: {
  t: T;
  visible: boolean;
  snapshot: Capture;
  busy: boolean;
  canContinue: boolean;
  onContinue: (place: string) => void;
}) {
  const desktop = isTauri();
  const [state, setState] = useState<PlaceState>({
    ambiguous: false, dirty: false, saving: false, busy: false, status: "idle"
  });
  const [waiting, setWaiting] = useState(false);
  const [controller] = useState(() => placeDrafts({
    focused: () => invoke<string | null>("focused_place"),
    get: place => invoke<PlaceDraft | null>("place_draft", {place}),
    save: (place, title, text, expectedVersion) =>
      invoke<number>("save_place_draft", {place, title, text, expectedVersion}),
    remove: place => invoke("delete_place_draft", {place}),
    insert: (place, text, confirm) => invoke<PlaceReceipt>("insert_place_draft", {place, text, confirm}),
    prepare: place => invoke<boolean>("prepare_place_draft", {place}),
    list: () => invoke<DraftList>("list_drafts").then(([, rows]) => rows)
  }, setState));

  const [active, setActive] = useState(() =>
    document.visibilityState === "visible" && document.hasFocus());

  useEffect(() => {
    const update = () => setActive(document.visibilityState === "visible" && document.hasFocus());
    update();
    document.addEventListener("visibilitychange", update);
    window.addEventListener("focus", update);
    window.addEventListener("blur", update);
    return () => {
      document.removeEventListener("visibilitychange", update);
      window.removeEventListener("focus", update);
      window.removeEventListener("blur", update);
    };
  }, []);

  useEffect(() => {
    if (!desktop || !active) return;
    void controller.sync().catch(() => {});
    const timer = window.setInterval(() => { void controller.sync().catch(() => {}); }, 700);
    return () => window.clearInterval(timer);
  }, [desktop, active, controller]);

  useEffect(() => {
    if (!desktop) return;
    if (!state.ambiguous || state.choices !== undefined) return;
    void controller.loadChoices().catch(() => {});
  }, [desktop, state.ambiguous, state.choices, controller]);

  useEffect(() => {
    if (!desktop || snapshot.phase !== "off") return;
    if (snapshot.session === undefined && !snapshot.saved) return;
    void controller.refresh().catch(() => {});
  }, [desktop, snapshot.phase, snapshot.session, snapshot.saved, controller]);

  const text = state.draft?.text;
  useEffect(() => {
    if (!desktop || !state.dirty || state.busy) return;
    const timer = window.setTimeout(() => { void controller.save().catch(() => {}); }, 600);
    return () => window.clearTimeout(timer);
  }, [desktop, state.dirty, state.busy, text, controller]);

  useEffect(() => {
    if (state.receipt !== "confirm") setWaiting(false);
  }, [state.receipt]);

  useEffect(() => {
    if (!waiting || state.receipt !== "confirm") return;
    const timer = window.setTimeout(() => {
      setWaiting(false);
      void controller.insert(true).catch(() => {});
    }, 3500);
    return () => window.clearTimeout(timer);
  }, [waiting, state.receipt, controller]);

  useEffect(() => {
    if (state.receipt !== "inserted") return;
    const timer = window.setTimeout(() => controller.dismiss(), 4500);
    return () => window.clearTimeout(timer);
  }, [state.receipt, controller]);

  if (!visible || !desktop) return null;
  const draft = state.draft;
  const choices = (state.choices ?? []).filter(row => row.place);
  const locked = busy || state.busy;
  const copy = draft?.text ?? "";

  async function choose(next: PlaceDraft) {
    if (next.id === draft?.id) return;
    if (state.dirty) await controller.save();
    controller.choose(next);
  }

  async function resume() {
    if (!state.place || locked || !canContinue) return;
    if (state.dirty) await controller.save();
    onContinue(state.place);
  }

  if (!draft && !choices.length && state.receipt !== "inserted") return null;

  return <section className="capture place-draft">
    <h3>{t("Черновик места ввода", "Draft for this input place")}</h3>
    {state.ambiguous && <small role="status">{t(
      "Текущее место ввода не подтверждено. Выберите черновик вручную; автоматической вставки не будет.",
      "The current input place is not confirmed. Choose a draft manually; nothing is inserted automatically."
    )}</small>}
    {!draft && choices.length > 0 && <small>{t(
      "Место ввода не определено. Выберите сохранённый черновик.",
      "The input place is unknown. Choose a saved draft."
    )}</small>}
    {choices.length > 0 && <label>{t("Выбрать черновик", "Choose a draft")}
      <select value="" disabled={locked} onChange={event => {
        const next = choices.find(row => row.id === Number(event.target.value));
        if (next) void choose(next);
      }}>
        <option value="">{t("Выберите…", "Choose…")}</option>
        {choices.map(row => <option key={row.id} value={row.id}>{label(row, t)}</option>)}
      </select>
    </label>}
    {draft && <>
      {draft.title && <small>{draft.title}</small>}
      <label>{t("Текст черновика", "Draft text")}
        <textarea rows={5} value={draft.text} disabled={busy || state.busy}
          onChange={event => controller.edit(event.target.value)}
          onBlur={() => { if (state.dirty) void controller.save().catch(() => {}); }}/>
      </label>
      <div className="actions">
        <button disabled={locked || !canContinue || !state.place} onClick={() => void resume()}>
          {t("Продолжить", "Continue")}
        </button>
        <button disabled={locked || !draft.text.trim() || !state.place} onClick={() => void controller.insert(false)}>
          {t("Вставить", "Insert")}
        </button>
        <button disabled={locked || !state.place} onClick={() => void controller.remove()}>
          {t("Удалить", "Delete")}
        </button>
        {state.saving && <small role="status">{t("Сохранение…", "Saving…")}</small>}
        {!state.saving && !state.dirty && state.status === "saved" &&
          <small role="status">{t("Сохранено.", "Saved.")}</small>}
        {state.status === "error" &&
          <small role="alert">{t("Не удалось сохранить черновик.", "Could not save the draft.")}</small>}
        {state.status === "conflict" && <>
          <small role="alert">{state.conflict === "deleted"
            ? t("Черновик этого места уже удалён. Сохранение не выполнено — загрузите состояние заново.",
                "This place draft was deleted. The save was not applied — reload the current state.")
            : t("Черновик этого места изменён в другом месте (например, поздним фрагментом). Сохранение не выполнено — загрузите новую версию.",
                "This place draft changed elsewhere (for example a late fragment appended). The save was not applied — reload the latest version.")}</small>
          <button onClick={() => void controller.reload().catch(() => {})}>
            {t("Загрузить последнюю версию", "Reload latest")}
          </button>
        </>}
      </div>
    </>}
    {state.receipt === "confirm" && <>
      <small role="status">{t(
        "Выделение изменилось или поле потеряло фокус. Подтвердите замену и вернитесь в исходное поле в течение 3 секунд.",
        "Selection changed or the field lost focus. Confirm the replacement and return to the original field within 3 seconds."
      )}</small>
      <button onClick={() => setWaiting(!waiting)}>
        {waiting ? t("Отменить вставку", "Cancel insertion") : t("Подтвердить замену", "Confirm replacement")}
      </button>
    </>}
    {state.receipt === "manual" && <small role="status">{t(
      "Поле не подтверждено. Вставьте текст вручную.",
      "Field not verified. Paste the text manually."
    )}</small>}
    {state.receipt === "unknown" && <small role="status">{t(
      "Проверьте поле перед ручной вставкой. Автоматического повтора не будет.",
      "Check the field before pasting. There will be no automatic retry."
    )}</small>}
    {state.receipt === "inserted" && <small role="status">{t(
      "Текст вставлен. Черновик этого места удалён.",
      "Text inserted. This place draft was removed."
    )}</small>}
    {copy && (state.receipt === "manual" || state.receipt === "unknown") && <Copy text={copy} t={t}/>}
  </section>;
}
