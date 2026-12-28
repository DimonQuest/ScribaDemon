import { useEffect, useState } from "react";
import type { Capture } from "./recording";

type T = (ru:string, en:string) => string;

export function Copy({text,t}: {text:string; t:T}) {
  const [status, setStatus] = useState<"idle" | "ok" | "failed">("idle");
  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
      setStatus("ok");
    } catch { setStatus("failed"); }
  }
  return <div className="actions">
    <button onClick={copy}>{t("Копировать", "Copy")}</button>
    {status === "ok" && <small>{t("Скопировано.", "Copied.")}</small>}
    {status === "failed" && <small>{t("Выделите текст и нажмите Ctrl+C.", "Select text and press Ctrl+C.")}</small>}
  </div>;
}

export function DeliveryNotice({snapshot, confirm, t}: {
  snapshot: Capture;
  confirm: (id:number) => void;
  t:T;
}) {
  const {receipt, rendered, session} = snapshot;
  const [waiting, setWaiting] = useState(false);
  useEffect(() => {
    if (!waiting || session === undefined || receipt !== "confirm") return;
    const timeout = window.setTimeout(() => {
      setWaiting(false);
      confirm(session);
    }, 3500);
    return () => window.clearTimeout(timeout);
  }, [waiting, session, receipt, confirm]);
  if (!receipt || !rendered || session === undefined) return null;
  const label = {
    manual: t("Поле не подтверждено. Вставьте текст вручную.", "Field not verified. Paste the text manually."),
    unknown: t("Проверьте поле перед ручной вставкой. Автоматического повтора не будет.", "Check the field before pasting. There will be no automatic retry."),
    inserted: t("Текст вставлен.", "Text inserted."),
    confirm: t("Выделение изменилось. Заменить новое выделение? После подтверждения вернитесь к исходному полю за 3 секунды.",
      "Selection changed. Replace the new selection? Return to the original field within 3 seconds of confirmation.")
  }[receipt];
  return <>
    <small role="status">{label}</small>
    {receipt === "confirm" && <button onClick={() => setWaiting(!waiting)}>
      {waiting ? t("Отменить вставку", "Cancel insertion") : t("Подтвердить замену", "Confirm replacement")}
    </button>}
    <Copy text={rendered} t={t}/>
  </>;
}

export function Unsent({items, dismiss, t}: {
  items: Map<number,string>;
  dismiss: (id:number) => void;
  t:T;
}) {
  if (!items.size) return null;
  return <details>
    <summary>{t("Тексты без подтверждения вставки", "Unconfirmed insertions")} ({items.size})</summary>
    <small>{t("Хранятся в памяти до выхода.", "Kept in memory until exit.")}</small>
    {[...items].map(([id,text]) => <section key={id}>
      <div className="transcript">{text}</div>
      <Copy text={text} t={t}/>
      <button onClick={() => dismiss(id)}>{t("Удалить", "Delete")}</button>
    </section>)}
  </details>;
}
