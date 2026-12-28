import { useEffect, useState } from "react";
import logo from "./logo.svg";
import { canInstall, canOpenRelease, describeUpdate } from "./updates";
import type { Updates } from "./useUpdates";

type Translate = (ru: string, en: string) => string;

export function About({ t, version, updates }: { t: Translate; version: string; updates: Updates }) {
  const [confirming, setConfirming] = useState(false);
  const { status, enabled, busy } = updates;
  const installable = canInstall(status);
  // Reset the confirmation whenever the offered update changes so agreeing to
  // one release never authorizes installing a different one.
  useEffect(() => setConfirming(false), [status]);

  return <>
    <section>
      <header><img alt="" src={logo} width="40" height="40"/>ScribaDemon</header>
      <p>{version} · Windows x64 · GPL-3.0-only</p>
      <p>{t(
        "Установщик и Portable используют одни и те же настройки в профиле пользователя. Модели распознавания и перевода распространяются отдельно и в сборку не входят.",
        "The installer and Portable use the same settings in the user profile. Speech and translation models are distributed separately and are not part of the build."
      )}</p>
    </section>
    <h3>{t("Обновления", "Updates")}</h3>
    <section>
      <label>
        <span>{t("Проверять обновления", "Check for updates")}
          <small>{t(
            "Необязательный запрос к GitHub Releases при запуске; его можно отключить. Если сети нет, приложение работает как обычно.",
            "An optional GitHub Releases request at startup; it can be disabled. Without a network the app keeps working as usual."
          )}</small>
        </span>
        <input type="checkbox" role="switch" disabled={enabled === undefined || busy}
          checked={enabled ?? false} onChange={() => void updates.toggle()} />
      </label>
    </section>
    <section>
      <p role="status">{describeUpdate(status, t)}</p>
      <div className="actions">
        <button disabled={enabled !== true || busy || status?.state === "checking"}
          onClick={() => void updates.check()}>
          {t("Проверить обновления", "Check for updates")}
        </button>
        {canOpenRelease(status) && <button disabled={busy} onClick={() => void updates.openRelease()}>
          {t("Открыть страницу выпуска", "Open release page")}
        </button>}
        {installable && (confirming ? <>
          <button disabled={busy} onClick={() => { setConfirming(false); void updates.install(); }}>
            {t("Подтвердить установку", "Confirm installation")}
          </button>
          <button disabled={busy} onClick={() => setConfirming(false)}>
            {t("Отмена", "Cancel")}
          </button>
        </> : <button disabled={busy} onClick={() => setConfirming(true)}>
          {t("Скачать и установить", "Download and install")}
        </button>)}
      </div>
      {installable && <p><small>{t(
        "Установщик скачивается с GitHub и запускается с обычным интерфейсом NSIS. Без вашего подтверждения ничего не скачивается и не устанавливается; тихая установка не используется.",
        "The installer is downloaded from GitHub and started with its normal NSIS interface. Nothing is downloaded or installed without your confirmation; silent installation is not used."
      )}</small></p>}
      {updates.notice && <p role="alert">{updates.notice}</p>}
    </section>
    <p><small>{t(
      "Проверка обращается к api.github.com. Для закрытого репозитория нужен токен только на чтение в переменной окружения SCRIBADEMON_UPDATE_TOKEN; токен не входит в сборку и не сохраняется в настройках.",
      "Checks contact api.github.com. A private repository needs a read-only token in the SCRIBADEMON_UPDATE_TOKEN environment variable; the token is not bundled and is not stored in settings."
    )}</small></p>
  </>;
}
