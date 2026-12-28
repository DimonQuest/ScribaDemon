import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { changeSetting } from "./settings";
import type { UpdateStatus, UpdateView } from "./updates";

type Translate = (ru: string, en: string) => string;

export type Updates = ReturnType<typeof useUpdates>;

/** State and actions for GitHub Releases update checks. */
export function useUpdates(t: Translate) {
  const [status, setStatus] = useState<UpdateView>(null);
  const [enabled, setEnabled] = useState<boolean>();
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("");
  // Bumped whenever a newer action starts; a late answer from an older check
  // must not overwrite the state after the user disabled checks or re-checked.
  const generation = useRef(0);

  async function check() {
    if (!isTauri()) {
      setStatus({ state: "error", message: t("Проверка доступна только в приложении Windows.", "Checking is available only in the Windows app.") });
      return;
    }
    const id = ++generation.current;
    setNotice("");
    setStatus({ state: "checking" });
    try {
      const result = await invoke<UpdateStatus>("update_check");
      if (id === generation.current) setStatus(result);
    } catch (error) {
      if (id === generation.current) setStatus({ state: "error", message: String(error) });
    }
  }

  // The startup check is dispatched from the UI after the first paint and runs
  // on a Rust blocking worker, so an offline machine or a slow GitHub answer
  // never delays the window or blocks recording.
  useEffect(() => {
    if (!isTauri()) return;
    invoke<boolean>("update_checks_enabled")
      .then(checked => {
        setEnabled(checked);
        if (checked) return check();
        setStatus({ state: "disabled" });
      })
      .catch(error => setStatus({ state: "error", message: String(error) }));
  }, []);

  async function toggle() {
    if (enabled === undefined || busy) return;
    setBusy(true);
    setNotice("");
    const result = await changeSetting(enabled, next => invoke("set_update_checks", { enabled: next }));
    setEnabled(result.value);
    if (result.error) {
      setNotice(t("Не удалось сохранить настройку.", "Could not save the setting.") + " " + result.error);
    } else if (result.value) {
      await check();
    } else {
      generation.current++;
      setStatus({ state: "disabled" });
    }
    setBusy(false);
  }

  /** Called only from the second, explicit confirmation step in the UI. */
  async function install() {
    if (status?.state !== "update_available" || !status.installer || busy || enabled !== true) return;
    setBusy(true);
    setNotice("");
    try {
      await invoke("install_update", { url: status.url, confirmed: true });
      setNotice(t("Установщик скачан и запущен. Завершите установку и перезапустите приложение.", "The installer was downloaded and started. Finish the installation and restart the app."));
    } catch (error) {
      setNotice(t("Не удалось запустить установщик: ", "Could not start the installer: ") + String(error));
    } finally {
      setBusy(false);
    }
  }

  async function openRelease() {
    if (status?.state !== "update_available" || busy) return;
    setNotice("");
    try {
      await invoke("open_update_page", { url: status.url });
    } catch (error) {
      setNotice(t("Не удалось открыть страницу выпуска: ", "Could not open the release page: ") + String(error));
    }
  }

  return { status, enabled, busy, notice, check, toggle, install, openRelease };
}
