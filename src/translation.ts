export type LanguageCode = "ru" | "en";
export type TranslationStatus =
  | "translated"
  | "disabled"
  | "same-language"
  | "unknown-language"
  | "unknown-layout"
  | "expired"
  | "missing"
  | "invalid"
  | "unsupported"
  | "empty"
  | "too_long"
  | "incomplete"
  | "bad_request"
  | "external_config"
  | "external_network"
  | "external_auth"
  | "external_http"
  | "external_response"
  | "unavailable";

export type TranslationInfo = {
  status: TranslationStatus;
  translated?: boolean;
  speech?: LanguageCode | null;
  layout?: LanguageCode | null;
  target?: LanguageCode | null;
};

export type TranslationResult = TranslationInfo & { text: string };

type Translate = (ru: string, en: string) => string;

function routeOf(info: TranslationInfo): string {
  const speech = info.speech?.toUpperCase();
  const layout = info.layout?.toUpperCase();
  return speech && layout ? `${speech} → ${layout}` : "";
}

export function directionLabel(info: TranslationInfo, t: Translate): string {
  const route = routeOf(info);
  switch (info.status) {
    case "translated":
      if (info.translated && route) return route;
      return route
        ? `${route} · ${t("перевод недоступен", "translation unavailable")}`
        : t("Без перевода", "No translation");
    case "same-language":
      return route || t("Без перевода", "No translation");
    case "disabled":
      return route
        ? `${route} · ${t("перевод выключен", "translation off")}`
        : t("Перевод выключен", "Translation off");
    case "expired":
      return route
        ? `${route} · ${t("сеанс завершён", "session ended")}`
        : t("Сеанс завершён", "Session ended");
    case "unknown-language":
      return route
        ? `${route} · ${t("язык не определён", "language not detected")}`
        : t("Без перевода", "No translation");
    case "unknown-layout":
      return route
        ? `${route} · ${t("раскладка не определена", "layout not detected")}`
        : t("Без перевода", "No translation");
    default:
      return route
        ? `${route} · ${t("перевод недоступен", "translation unavailable")}`
        : t("Без перевода", "No translation");
  }
}

export function translationNotice(info: TranslationInfo, t: Translate): string {
  switch (info.status) {
    case "translated":
      return "";
    case "disabled":
      return t("Перевод выключен — оставлен исходный текст.", "Translation is off — source text kept.");
    case "same-language":
      return t("Язык речи совпадает с раскладкой — оставлен исходный текст.", "Speech language matches the layout — source text kept.");
    case "unknown-language":
      return t("Язык модели не определён — оставлен исходный текст.", "The model language is unknown — source text kept.");
    case "unknown-layout":
      return t("Раскладка поля не определена — оставлен исходный текст.", "The field layout is unknown — source text kept.");
    case "expired":
      return t("Сеанс уже завершён — оставлен исходный текст.", "The session already ended — source text kept.");
    case "missing":
      return t("Модель перевода не установлена — оставлен исходный текст.", "Translation models are missing — source text kept.");
    case "invalid":
      return t("Файл модели перевода повреждён — оставлен исходный текст.", "A translation model file is invalid — source text kept.");
    case "unsupported":
      return t("Направление перевода не поддерживается — оставлен исходный текст.", "This translation direction is unsupported — source text kept.");
    case "empty":
      return t("Пустой текст — перевод не нужен.", "Empty text — nothing to translate.");
    case "too_long":
      return t("Текст слишком длинный для перевода — оставлен исходный текст.", "The text is too long to translate — source text kept.");
    case "incomplete":
      return t("Перевод не завершён — оставлен исходный текст.", "The translation is incomplete — source text kept.");
    case "bad_request":
      return t("Ошибка запроса перевода — оставлен исходный текст.", "The translation request failed — source text kept.");
    case "external_config":
      return t("Проверьте адрес и модель внешнего API — оставлен исходный текст.", "Check the external API address and model — source text kept.");
    case "external_network":
      return t("Внешний API недоступен — оставлен исходный текст.", "The external API is unreachable — source text kept.");
    case "external_auth":
      return t("Внешний API отклонил ключ — оставлен исходный текст.", "The external API rejected the key — source text kept.");
    case "external_http":
      return t("Внешний API вернул ошибку — оставлен исходный текст.", "The external API returned an error — source text kept.");
    case "external_response":
      return t("Внешний API вернул неожиданный ответ — оставлен исходный текст.", "The external API returned an unexpected response — source text kept.");
    default:
      return t("Переводчик недоступен — оставлен исходный текст.", "The translator is unavailable — source text kept.");
  }
}
