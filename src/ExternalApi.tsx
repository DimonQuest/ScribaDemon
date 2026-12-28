import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import {
  OPERATIONS,
  emptyState,
  failureMessage,
  operationLabel,
  type EndpointInput,
  type ExternalState,
  type Operation,
  type SettingsInput,
} from "./external";

type Translate = (ru: string, en: string) => string;

const PLACEHOLDERS: Record<Operation, [string, string]> = {
  speech: [
    "Адрес, например http://127.0.0.1:1234/v1",
    "Address, e.g. http://127.0.0.1:1234/v1",
  ],
  translation: [
    "Адрес, например http://127.0.0.1:11434/v1",
    "Address, e.g. http://127.0.0.1:11434/v1",
  ],
  enhance: [
    "Адрес, например https://api.openai.com/v1",
    "Address, e.g. https://api.openai.com/v1",
  ],
};

const MODELS: Record<Operation, string> = {
  speech: "whisper-1",
  translation: "gpt-4o-mini",
  enhance: "gpt-4o-mini",
};

export function ExternalApi({ t }: { t: Translate }) {
  const desktop = isTauri();
  const [state, setState] = useState<ExternalState>(emptyState);
  const [draft, setDraft] = useState<ExternalState>(emptyState);
  const [keys, setKeys] = useState<Partial<Record<Operation, string>>>({});
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState("");
  const [probe, setProbe] = useState<Record<string, string>>({});

  useEffect(() => {
    if (!desktop) return;
    invoke<ExternalState>("external_state")
      .then(next => {
        setState(next);
        setDraft(next);
      })
      .catch(reason => setError(
        failureMessage(String(reason), t) ?? t("Не удалось загрузить настройки.", "Could not load the settings.")
      ));
  }, [desktop]);

  function update(operation: Operation, patch: Partial<ExternalState[Operation]>) {
    setSaved(false);
    setProbe({});
    setDraft(previous => ({ ...previous, [operation]: { ...previous[operation], ...patch } }));
  }

  function input(operation: Operation): EndpointInput {
    const endpoint = draft[operation];
    const next: EndpointInput = {
      external: endpoint.external,
      base_url: endpoint.base_url,
      model: endpoint.model,
    };
    const typed = keys[operation];
    if (typed !== undefined) next.key = typed;
    return next;
  }

  async function save() {
    setError("");
    setSaved(false);
    const settings = {} as SettingsInput;
    for (const operation of OPERATIONS) {
      settings[operation] = input(operation);
    }
    try {
      await invoke("set_external_settings", { settings });
      const next = await invoke<ExternalState>("external_state");
      setState(next);
      setDraft(next);
      setKeys({});
      setSaved(true);
      window.dispatchEvent(new CustomEvent("external-changed"));
    } catch (reason) {
      setError(failureMessage(String(reason), t) ?? t("Не удалось сохранить настройки.", "Could not save the settings."));
    }
  }

  async function check(operation: Operation) {
    setProbe(previous => ({ ...previous, [operation]: "" }));
    try {
      await invoke("external_probe", { operation, endpoint: input(operation) });
      setProbe(previous => ({ ...previous, [operation]: t("Соединение установлено.", "Connection OK.") }));
    } catch (reason) {
      const code = String(reason);
      setProbe(previous => ({
        ...previous,
        [operation]: failureMessage(code, t) ?? t("Проверка не пройдена.", "Probe failed."),
      }));
    }
  }

  return <>
    <p>{t(
      "Для каждой операции отдельно выберите локальную обработку или внешний сервис. Поддерживаются OpenAI-совместимые API, LM Studio и Ollama: адрес, модель и ключ. Ключ хранится в защищённом хранилище Windows и не попадает в журналы.",
      "Choose local processing or an external service for each operation separately. OpenAI-compatible APIs, LM Studio and Ollama are supported: address, model and key. The key is kept in Windows protected storage and never reaches the logs."
    )}</p>
    {!desktop && <p>{t(
      "Настройки доступны в приложении Windows.",
      "Settings require the Windows application."
    )}</p>}
    {OPERATIONS.map(operation => {
      const endpoint = draft[operation];
      return <section key={operation}>
        <label>
          <span>{operationLabel(operation, t).replace(/^./, letter => letter.toUpperCase())}<small>{t(
            "Внешний сервис вместо локальной обработки.",
            "External service instead of local processing."
          )}</small></span>
          <input type="checkbox" role="switch" disabled={!desktop} checked={endpoint.external}
            onChange={event => update(operation, { external: event.target.checked })} />
        </label>
        {endpoint.external && <>
          <label>{t("Адрес", "Base URL")}
            <input type="text" spellCheck={false} value={endpoint.base_url}
              placeholder={t(PLACEHOLDERS[operation][0], PLACEHOLDERS[operation][1])}
              onChange={event => update(operation, { base_url: event.target.value })} />
          </label>
          <label>{t("Модель", "Model")}
            <input type="text" spellCheck={false} value={endpoint.model}
              placeholder={MODELS[operation]}
              onChange={event => update(operation, { model: event.target.value })} />
          </label>
          <label>{endpoint.has_key
            ? t("Ключ сохранён — введите новый, чтобы заменить", "Key stored — enter a new one to replace")
            : t("Ключ", "API key")}
            <input type="password" autoComplete="off" spellCheck={false}
              value={keys[operation] ?? ""}
              placeholder={endpoint.has_key ? "••••••••" : t("Не требуется для локальных серверов", "Not needed for local servers")}
              onChange={event => setKeys(previous => ({ ...previous, [operation]: event.target.value }))} />
          </label>
          <div className="actions">
            <button disabled={!desktop} onClick={() => check(operation)}>{t("Проверить подключение", "Test connection")}</button>
          </div>
          {probe[operation] && <small role="status">{probe[operation]}</small>}
        </>}
      </section>;
    })}
    <div className="actions">
      <button className="primary" disabled={!desktop} onClick={save}>{t("Сохранить", "Save")}</button>
      {saved && <small role="status">{t("Сохранено.", "Saved.")}</small>}
    </div>
    {error && <p role="alert">{error}</p>}
    <small>{t(
      "Поддерживаемые операции: распознавание речи (audio/transcriptions), перевод и улучшение текста (chat/completions), проверка подключения (models). Только текст уходит переводчику; при сбое локальной обработки данные в сеть не отправляются.",
      "Supported operations: speech recognition (audio/transcriptions), translation and text enhancement (chat/completions), connection probe (models). Only text is sent for translation; a local failure never sends data over the network."
    )}</small>
  </>;
}
