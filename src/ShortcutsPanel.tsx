import { useState, useEffect, useRef } from "react";
import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { alternatives, loadShortcut, type ShortcutCommand } from "./shortcuts";

const storage = "scribademon.shortcuts";
type Binding = ReturnType<typeof loadShortcut>;
type Props = {
  onCommand: (command: ShortcutCommand) => void;
  t: (ru:string, en:string) => string;
  visible: boolean;
};

export function Shortcuts({onCommand, t, visible}: Props) {
  const receive = useRef(onCommand);
  receive.current = onCommand;
  const [binding, setBinding] = useState<Binding>(() => {
    try { return loadShortcut(localStorage.getItem(storage)); }
    catch { return {shortcut:"off", hold:false}; }
  });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const desktop = isTauri();
  async function apply(choice: Binding, initial = false) {
    if (!desktop) return;
    const events = new Channel<ShortcutCommand>();
    events.onmessage = command => receive.current(command);
    setBusy(true);
    setError("");
    try {
      await invoke("configure_hotkeys", {...choice, events});
      setBinding(choice);
      if (!initial) {
        try { localStorage.setItem(storage, JSON.stringify(choice)); }
        catch { setError("storage"); }
      }
    } catch {
      if (initial) setBinding({shortcut:"off", hold:false});
      setError("conflict");
    } finally { setBusy(false); }
  }
  useEffect(() => { void apply(binding, true); }, []);
  if (!visible) return null;
  return <>
    <section>
      <label>{t("Начать и остановить", "Start and stop")}
        <select disabled={busy || !desktop} value={binding.shortcut}
          onChange={event => apply({shortcut:event.target.value, hold:event.target.value !== "off" && binding.hold})}>
          <option value="off">{t("Отключено", "Off")}</option>
          <option value="right">{t("Правый Ctrl", "Right Ctrl")}</option>
          {alternatives.map(name => <option key={name}>{name}</option>)}
        </select>
      </label>
      <small>{t("Одно нажатие — начать диктовку, ещё одно — остановить и вставить. Нажмите Esc для отмены записи. Сочетания действуют и в других приложениях.",
        "One press starts dictation, another stops it and inserts the text. Press Esc to cancel recording. Shortcuts work in other applications.")}</small>
      {error && <p role="alert">{error === "storage"
        ? t("Настройка действует до перезапуска.", "Setting applies until restart.")
        : t("Не удалось назначить сочетание. Попробуйте другое.", "Cannot register this shortcut. Try another.")}</p>}
    </section>
    <section>
      <label>{t("Записывать при удержании правого Ctrl", "Record while holding right Ctrl")}
        <input type="checkbox" role="switch" checked={binding.hold} disabled={busy || !desktop || binding.shortcut === "off"}
          onChange={event => apply({...binding, hold:event.target.checked})}/>
      </label>
      <small>{t("Удерживайте 0,4 секунды. Отпустите для распознавания.", "Hold for 0.4 seconds. Release to transcribe.")}</small>
    </section>
  </>;
}

