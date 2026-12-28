import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";

type T = (ru: string, en: string) => string;
type Draft = { id: number; title: string; text: string; place?: string | null; version?: number };
const empty = { id: 0, title: "", text: "" };

export function SaveDraft({t, text}: {t: T; text: string}) {
  const [status, setStatus] = useState<"idle" | "saving" | "saved" | "error">("idle");
  if (!isTauri() || !text.trim()) return null;
  return <div className="actions">
    <button disabled={status === "saving" || status === "saved"} onClick={async () => {
      setStatus("saving");
      try {
        await invoke("save_draft", { id: null, title: "", text, expectedVersion: 0 });
        setStatus("saved");
      } catch {
        setStatus("error");
      }
    }}>{t("Сохранить черновик", "Save draft")}</button>
    {status === "saved" && <small role="status">{t("Черновик сохранён.", "Draft saved.")}</small>}
    {status === "error" && <small role="alert">{t("Сохранение не удалось.", "Could not save.")}</small>}
  </div>;
}

export function Drafts({t}: {t: T}) {
  const [rows, setRows] = useState<Draft[]>([]);
  const [selected, setSelected] = useState<Draft>(empty);
  const [days, setDays] = useState(7);
  const [busy, setBusy] = useState(false);
  const [feedback, setFeedback] = useState<"ready" | "error" | "saved">("ready");
  const desktop = isTauri();

  async function refresh() {
    const [retention, available] = await invoke<[number, Draft[]]>("list_drafts");
    setDays(retention);
    setRows(available);
  }

  useEffect(() => {
    if (!desktop) return;
    refresh().catch(() => setFeedback("error"));
  }, [desktop]);

  async function perform(action: () => Promise<void>) {
    setBusy(true);
    setFeedback("ready");
    try {
      await action();
      await refresh();
      setFeedback("saved");
    } catch {
      setFeedback("error");
    } finally {
      setBusy(false);
    }
  }

  return <>
    {!desktop && <small>{t("Черновики доступны в приложении Windows.", "Drafts require the Windows app.")}</small>}
    <label>{t("Сохранённые черновики", "Saved drafts")}
      <select value={selected.id} disabled={busy || !desktop} onChange={event => {
        setSelected(rows.find(row => row.id === Number(event.target.value)) ?? empty);
        setFeedback("ready");
      }}>
        <option value={0}>{t("Новый черновик", "New draft")}</option>
        {rows.map(draft => <option key={draft.id} value={draft.id}>
          {draft.title || (draft.place ? t("Черновик места ввода", "Input place draft") : t("Черновик", "Draft"))} {draft.id}
        </option>)}
      </select>
    </label>
    <form onSubmit={event => {
      event.preventDefault();
      if (busy) return;
      void perform(async () => {
        const id = await invoke<number>("save_draft", {
          id: selected.id || null,
          title: selected.title,
          text: selected.text,
          expectedVersion: selected.id ? (selected.version ?? 0) : 0
        });
        setSelected({
          ...selected,
          id,
          version: selected.id ? (selected.version ?? 0) + 1 : 0
        });
      });
    }}>
      <label>{t("Название", "Title")}
        <input disabled={busy || !desktop} value={selected.title} maxLength={256}
          onChange={event => setSelected({...selected, title: event.target.value})}/>
      </label>
      <label>{t("Текст", "Text")}
        <textarea disabled={busy || !desktop} value={selected.text} rows={8}
          onChange={event => setSelected({...selected, text: event.target.value})}/>
      </label>
      <div className="actions">
        <button disabled={busy || !desktop || !selected.text.trim()}>{t("Сохранить", "Save")}</button>
        <button type="button" disabled={busy || !selected.id} onClick={() => void perform(async () => {
          await invoke("delete_draft", {id:selected.id});
          setSelected(empty);
        })}>{t("Удалить", "Delete")}</button>
      </div>
    </form>
    <form onSubmit={event => {
      event.preventDefault();
      if (busy) return;
      void perform(async () => {
        await invoke("draft_retention", {days});
        setSelected(empty);
      });
    }}>
      <label>{t("Срок хранения в днях", "Retention in days")}
        <input type="number" value={days} min={1} max={365} required disabled={busy || !desktop}
          onChange={event => setDays(Number(event.target.value))}/>
      </label>
      <button disabled={busy || !desktop}>{t("Применить срок хранения", "Apply retention")}</button>
    </form>
    {feedback === "saved" && <p role="status">{t("Изменения сохранены.", "Changes saved.")}</p>}
    {feedback === "error" && <p role="alert">{t("Не удалось выполнить операцию с черновиком.", "Draft operation failed.")}</p>}
  </>;
}
