import { useState, useEffect } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { changeSetting } from "./settings";
import logo from "./logo.svg";
import "./style.css";

type ToggleProps = { setting: "autostart" | "start_hidden"; title: string; note: string };

function Toggle({setting, title, note}: ToggleProps) {
  const [value, setValue] = useState<boolean>();
  const [error, setError] = useState("");
  const [pending, setPending] = useState(false);

  useEffect(() => {
    invoke<boolean>(setting).then(setValue).catch(e => setError(String(e)));
  }, [setting]);

  async function toggle() {
    if (value === undefined || pending) return;
    setPending(true);
    const result = await changeSetting(value, enabled => invoke("set_" + setting, {enabled}));
    setValue(result.value);
    setError(result.error);
    setPending(false);
  }

  return <section>
    <label>
      <span>{title}<small>{note}</small></span>
      <input type="checkbox" role="switch" disabled={pending || value === undefined}
        checked={value ?? false} onChange={toggle} />
    </label>
    {error && <small role="alert">Настройка недоступна. {error}</small>}
  </section>;
}

function App() {
  return <>
    <header>
      <img src={logo} alt="" width="42" height="42" />
      ScribaDemon
      <small>Микрофон выключен</small>
    </header>
    <h1>Запуск приложения</h1>
    <Toggle setting="autostart" title="Запускать вместе с Windows"
      note="При входе в вашу учётную запись" />
    <Toggle setting="start_hidden" title="Запускать в трее"
      note="Скрывать окно настроек при запуске" />
    <footer>Закрытие окна оставляет приложение в трее. Для выхода нажмите правой кнопкой на значок ScribaDemon и выберите «Выход».</footer>
  </>;
}

createRoot(document.getElementById("root")!).render(<App />);
