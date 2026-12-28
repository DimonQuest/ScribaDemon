// Pure update-state helpers shared by the About page and its tests. Network
// access and the persisted toggle live in the Rust commands.

export type UpdateStatus =
  | { state: "disabled" | "up_to_date" | "offline" }
  | { state: "update_available"; version: string; url: string; installer: boolean }
  | { state: "error"; message: string };

export type UpdateView = UpdateStatus | { state: "checking" } | null;

type Translate = (ru: string, en: string) => string;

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
      return t(`Не удалось проверить обновления: ${status.message}`, `Could not check for updates: ${status.message}`);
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
