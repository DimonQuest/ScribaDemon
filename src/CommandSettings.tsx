import { useState } from "react";
import { defaultCommands, mergeCommands, readCommands, type CommandKind, type VoiceCommand } from "./commands";

type Translate = (ru: string, en: string) => string;
const key = "scribademon.commands";
let sequence = 0;

export function readCommandPreferences(): VoiceCommand[] {
  try {
    return mergeCommands(readCommands(localStorage.getItem(key) ?? "[]"), defaultCommands());
  } catch {
    return defaultCommands();
  }
}

export function saveCommandPreferences(commands: readonly VoiceCommand[]) {
  localStorage.setItem(key, JSON.stringify(commands));
}

const kinds: Record<CommandKind, [string, string]> = {
  insert: ["Вставить символ", "Insert symbol"],
  newline: ["Новая строка", "New line"],
  paragraph: ["Новый абзац", "New paragraph"],
  delete: ["Удалить последнее слово", "Delete last word"],
  cancel: ["Отмена диктовки", "Cancel dictation"]
};

export function CommandSettings({t, commands, onChange}: {
  t: Translate;
  commands: readonly VoiceCommand[];
  onChange: (commands: VoiceCommand[]) => void;
}) {
  const [kind, setKind] = useState<CommandKind>("insert");
  const [insert, setInsert] = useState("");
  const [phrases, setPhrases] = useState("");
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  const [feedback, setFeedback] = useState("");

  function splitPhrases(value: string) {
    return value.split(",").map(phrase => phrase.trim()).filter(Boolean);
  }

  function clearDraft(id: string) {
    setDrafts(previous => {
      const next = {...previous};
      delete next[id];
      return next;
    });
  }

  function update(command: VoiceCommand, patch: Partial<VoiceCommand>) {
    onChange(commands.map(item => item.id === command.id ? {...item, ...patch} : item));
  }

  function commitPhrases(command: VoiceCommand) {
    const draft = drafts[command.id];
    if (draft === undefined) return;
    const list = splitPhrases(draft);
    clearDraft(command.id);
    if (list.length) update(command, {phrases: list});
  }

  function toggle(command: VoiceCommand, enabled: boolean) {
    // A switch can be clicked straight from a phrase input, before its blur commits.
    const draft = drafts[command.id];
    const list = draft === undefined ? [] : splitPhrases(draft);
    if (draft !== undefined) clearDraft(command.id);
    update(command, {...(list.length ? {phrases: list} : {}), enabled});
  }

  function add(event: React.FormEvent) {
    event.preventDefault();
    const list = splitPhrases(phrases);
    if (!list.length) {
      setFeedback(t("Укажите хотя бы одну фразу.", "Enter at least one phrase."));
      return;
    }
    if (kind === "insert" && !insert.trim()) {
      setFeedback(t("Укажите символ для вставки.", "Enter the symbol to insert."));
      return;
    }
    sequence++;
    const command: VoiceCommand = {
      id: `custom.${Date.now().toString(36)}.${sequence.toString(36)}`,
      kind, phrases: list, enabled: true, custom: true,
      ...(kind === "insert" ? {insert} : {})
    };
    onChange([...commands, command]);
    setPhrases("");
    setInsert("");
    setFeedback("");
  }

  return <>
    <h3>{t("Голосовые команды", "Voice commands")}</h3>
    <p><small>{t(
      "Отключённые команды не распознаются: их фразы остаются обычным текстом. Сообщение голосом не отправляется автоматически.",
      "Disabled commands are not recognized: their phrases stay plain text. Messages are never sent automatically."
    )}</small></p>
    <ul>{commands.map(command => <li key={command.id}>
      <label>
        <input type="checkbox" role="switch" checked={command.enabled}
          onChange={event => toggle(command, event.target.checked)} />
        <span>{t(kinds[command.kind][0], kinds[command.kind][1])}{command.insert ? ` · ${command.insert}` : ""}</span>
      </label>
      <input aria-label={t("Фразы через запятую", "Comma-separated phrases")}
        value={drafts[command.id] ?? command.phrases.join(", ")}
        onChange={event => setDrafts(previous => ({...previous, [command.id]: event.target.value}))}
        onBlur={() => commitPhrases(command)} />
      {command.custom && (
        <button type="button" onClick={() => onChange(commands.filter(item => item.id !== command.id))}>
          {t("Удалить", "Delete")}
        </button>
      )}
    </li>)}</ul>
    <form onSubmit={add}>
      <label>{t("Действие", "Action")}
        <select value={kind} onChange={event => setKind(event.target.value as CommandKind)}>
          {(Object.keys(kinds) as CommandKind[]).map(id =>
            <option key={id} value={id}>{t(kinds[id][0], kinds[id][1])}</option>)}
        </select>
      </label>
      {kind === "insert" && <label>{t("Символ", "Symbol")}
        <input maxLength={4} value={insert} onChange={event => setInsert(event.target.value)} />
      </label>}
      <label>{t("Фразы через запятую", "Comma-separated phrases")}
        <input required value={phrases} placeholder={t("скажи, command", "say, command")}
          onChange={event => setPhrases(event.target.value)} />
      </label>
      <button type="submit">{t("Добавить команду", "Add command")}</button>
    </form>
    {feedback && <p role="status">{feedback}</p>}
  </>;
}
