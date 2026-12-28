export type Operation = "speech" | "translation" | "enhance";

export type EndpointState = {
  external: boolean;
  base_url: string;
  model: string;
  has_key: boolean;
};

export type ExternalState = {
  speech: EndpointState;
  translation: EndpointState;
  enhance: EndpointState;
};

export type EndpointInput = {
  external: boolean;
  base_url: string;
  model: string;
  /** `undefined` keeps the stored key, `""` clears it. */
  key?: string;
};

export type SettingsInput = {
  speech: EndpointInput;
  translation: EndpointInput;
  enhance: EndpointInput;
};

type Translate = (ru: string, en: string) => string;

export const OPERATIONS: Operation[] = ["speech", "translation", "enhance"];

export function emptyState(): ExternalState {
  return {
    speech: { external: false, base_url: "", model: "", has_key: false },
    translation: { external: false, base_url: "", model: "", has_key: false },
    enhance: { external: false, base_url: "", model: "", has_key: false },
  };
}

/** Operations currently configured to leave the computer. */
export function externalOperations(state: ExternalState | null): Operation[] {
  if (!state) return [];
  return OPERATIONS.filter(operation => state[operation].external);
}

export function operationLabel(operation: Operation, t: Translate): string {
  return {
    speech: t("распознавание", "speech recognition"),
    translation: t("перевод", "translation"),
    enhance: t("улучшение текста", "text enhancement"),
  }[operation];
}

/** The dictation indicator: empty while everything stays local. */
export function indicatorText(state: ExternalState | null, t: Translate): string {
  const operations = externalOperations(state);
  if (operations.length === 0) return "";
  const names = operations.map(operation => operationLabel(operation, t)).join(", ");
  return t(
    `Данные уходят во внешний API: ${names}.`,
    `Data leaves this computer via the external API: ${names}.`
  );
}

const FAILURE_MESSAGES: Record<string, [string, string]> = {
  external_config: [
    "Проверьте адрес и модель в разделе «Внешние API»: для удалённого сервиса нужен https://, http:// разрешён только для 127.0.0.1, localhost и [::1].",
    "Check the address and model on the External APIs page: a remote service requires https://, while http:// is allowed only for 127.0.0.1, localhost and [::1].",
  ],
  external_network: [
    "Внешний API недоступен — соединение не установлено.",
    "The external API is unreachable — no connection.",
  ],
  external_auth: [
    "Внешний API отклонил ключ — проверьте ключ в разделе «Внешние API».",
    "The external API rejected the key — check the key on the External APIs page.",
  ],
  external_http: [
    "Внешний API вернул ошибку — оставлен исходный текст.",
    "The external API returned an error — source text kept.",
  ],
  external_response: [
    "Внешний API вернул неожиданный ответ — оставлен исходный текст.",
    "The external API returned an unexpected response — source text kept.",
  ],
  busy: [
    "Приложение занято — повторите попытку.",
    "The application is busy — try again.",
  ],
  disk: [
    "Не удалось сохранить настройки на диск.",
    "Could not save the settings to disk.",
  ],
};

export function failureMessage(code: string, t: Translate): string | null {
  const message = FAILURE_MESSAGES[code];
  return message ? t(message[0], message[1]) : null;
}
