// Pure update-state helpers shared by the About page and its tests. Network
// access and the persisted toggle live in the Rust commands.

export type UpdateStatus =
  | { state: "disabled" | "up_to_date" | "offline" }
  | { state: "update_available"; version: string; url: string; installer: boolean }
  | { state: "error"; code: string; status?: number };

export type UpdateView = UpdateStatus | { state: "checking" } | null;

type Translate = (ru: string, en: string) => string;

const ERROR_MESSAGES: Record<string, [string, string]> = {
  unauthorized: [
    "сервер отклонил запрос — для закрытого репозитория нужен токен только на чтение",
    "the server rejected the request — a private repository needs a read-only token",
  ],
  not_found: [
    "лента выпусков не найдена — возможно, репозиторий закрыт или нет опубликованного выпуска",
    "release feed not found — the repository may be private or have no published release",
  ],
  http: ["сервер обновлений вернул ошибку", "the update server returned an error"],
  offline: ["нет сети", "offline"],
  response_too_large: ["ответ сервера слишком большой", "the server response is too large"],
  invalid_url: ["недопустимый адрес", "the address is invalid"],
  invalid_response: ["некорректный ответ сервера", "the server response is invalid"],
  invalid_encoding: ["ответ сервера не в кодировке UTF-8", "the server response is not valid UTF-8"],
  unsupported_release: ["неподдерживаемый формат данных о выпуске", "unsupported release payload"],
  confirmation_required: ["требуется явное подтверждение установки", "installation requires explicit confirmation"],
  untrusted_installer: ["установщик не с GitHub Releases", "the installer is not from GitHub Releases"],
  not_installer: ["файл не является установщиком Windows", "the release asset is not a Windows installer"],
  insecure_url: ["небезопасный адрес загрузки", "the download address is not secure"],
  io: ["не удалось записать файл", "could not write the file"],
  shell: ["не удалось запустить программу", "could not start the program"],
  internal: ["внутренняя ошибка", "internal error"],
  desktop_only: [
    "проверка доступна только в приложении Windows",
    "checking is available only in the Windows app",
  ],
};

/** Localized message for a fixed code returned by the update commands. */
export function updateErrorText(code: string, t: Translate, status?: number): string {
  if (code === "http" && status !== undefined) return `HTTP ${status}`;
  const message = ERROR_MESSAGES[code];
  return message
    ? t(message[0], message[1])
    : t("неизвестная ошибка", "unknown error");
}

export function describeUpdate(status: UpdateView, t: Translate): string {
  if (!status) {
    return t("Проверка обновлений ещё не выполнялась.", "Updates have not been checked yet.");
  }
  switch (status.state) {
    case "checking":
      return t("Проверяем обновления…", "Checking for updates…");
    case "disabled":
      return t("Проверка обновлений отключена.", "Update checks are disabled.");
    case "up_to_date":
      return t("У вас последняя версия.", "You have the latest version.");
    case "offline":
      return t("Нет сети. Проверьте подключение и повторите позже.", "Offline. Check your connection and try again later.");
    case "update_available":
      return t(`Доступна версия ${status.version}.`, `Version ${status.version} is available.`);
    case "error":
      return t(
        `Не удалось проверить обновления: ${updateErrorText(status.code, t, status.status)}`,
        `Could not check for updates: ${updateErrorText(status.code, t, status.status)}`
      );
  }
}

/** The install button is offered only when an `.exe` asset can be launched. */
export function canInstall(status: UpdateView): boolean {
  return status?.state === "update_available" && status.installer === true;
}

/** Every offered update has a URL that can be opened in the browser. */
export function canOpenRelease(status: UpdateView): boolean {
  return status?.state === "update_available";
}
