import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { changeSetting } from "./settings";
import { updateErrorText, type UpdateStatus, type UpdateView } from "./updates";

type Translate = (ru: string, en: string) => string;

export type Updates = ReturnType<typeof useUpdates>;

/** Tauri rejects with the fixed Rust error code; anything else is internal. */
function codeOf(error: unknown): string {
  const code = String(error);
  return /^[a-z_]+$/.test(code) ? code : "internal";
}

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
      setStatus({ state: "error", code: "desktop_only" });
      return;
    }
    const id = ++generation.current;
    setNotice("");
    setStatus({ state: "checking" });
    try {
      const result = await invoke<UpdateStatus>("update_check");
      if (id === generation.current) setStatus(result);
    } catch (error) {
      if (id === generation.current) setStatus({ state: "error", code: codeOf(error) });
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
      .catch(error => setStatus({ state: "error", code: codeOf(error) }));
  }, []);

  async function toggle() {
    if (enabled === undefined || busy) return;
    setBusy(true);
    setNotice("");
    const result = await changeSetting(enabled, next => invoke("set_update_checks", { enabled: next }));
    setEnabled(result.value);
    if (result.error) {
      setNotice(t(
        `Не удалось сохранить настройку: ${updateErrorText(codeOf(result.error), t)}`,
        `Could not save the setting: ${updateErrorText(codeOf(result.error), t)}`
      ));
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
      setNotice(t(
        `Не удалось запустить установщик: ${updateErrorText(codeOf(error), t)}`,
        `Could not start the installer: ${updateErrorText(codeOf(error), t)}`
      ));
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
      setNotice(t(
        `Не удалось открыть страницу выпуска: ${updateErrorText(codeOf(error), t)}`,
        `Could not open the release page: ${updateErrorText(codeOf(error), t)}`
      ));
    }
  }

  return { status, enabled, busy, notice, check, toggle, install, openRelease };
}
