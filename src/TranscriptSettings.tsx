import { useState } from "react";
import { readDictionary, type Mode, type Replacement } from "./transcript";

type Translate = (ru: string, en: string) => string;
export type TranscriptPreferences = { mode: Mode; dictionary: Replacement[] };
const key = "scribademon.transcript";

export function readTranscriptPreferences(): TranscriptPreferences {
  try {
    const saved = JSON.parse(localStorage.getItem(key) ?? "{}");
    const mode = saved.mode === "standard" || saved.mode === "smart" ? saved.mode : "verbatim";
    return {mode, dictionary: readDictionary(JSON.stringify(saved.dictionary ?? []))};
  } catch {
    return {mode: "verbatim", dictionary: []};
  }
}

export function saveTranscriptPreferences(settings: TranscriptPreferences) {
  localStorage.setItem(key, JSON.stringify(settings));
}

export function FormatMode({t, value, onChange}: {
  t: Translate;
  value: Mode;
  onChange: (mode: Mode) => void;
}) {
  return <section>
    <label>{t("Режим оформления", "Formatting mode")}
      <select value={value} onChange={event => {
        const mode = event.target.value;
        if (mode === "verbatim" || mode === "standard" || mode === "smart") onChange(mode);
      }}>
        <option value="verbatim">{t("Дословный", "Verbatim")}</option>
        <option value="standard">{t("Стандартный", "Standard")}</option>
        <option value="smart">{t("Умный", "Smart")}</option>
      </select>
    </label>
  </section>;
}

export function DictionarySettings({t, rules, onChange}: {
  t: Translate;
  rules: readonly Replacement[];
  onChange: (rules: Replacement[]) => void;
}) {
  const [source, setSource] = useState("");
  const [replacement, setReplacement] = useState("");
  const [editing, setEditing] = useState<string>();
  const [feedback, setFeedback] = useState("");

  function update(next: readonly Replacement[]) {
    try {
      onChange(readDictionary(JSON.stringify(next)));
      setFeedback("");
      return true;
    } catch {
      setFeedback(t("Проверьте текст и дублирующиеся правила.", "Check for empty text and duplicate rules."));
      return false;
    }
  }

  async function importRules(file?: File) {
    if (!file) return;
    try {
      onChange(readDictionary(await file.text()));
      setEditing(undefined);
      setSource("");
      setReplacement("");
      setFeedback(t("Словарь импортирован.", "Dictionary imported."));
    } catch {
      setFeedback(t("Импорт не удался. Текущий словарь сохранён.", "Import failed. The current dictionary was preserved."));
    }
  }

  function download() {
    const url = URL.createObjectURL(new Blob([JSON.stringify(rules, null, 2)], {type:"application/json"}));
    const link = document.createElement("a");
    link.href = url;
    link.download = "scribademon-dictionary.json";
    link.click();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  return <>
    <form onSubmit={event => {
      event.preventDefault();
      const rule = {from:source, to:replacement};
      const next = editing === undefined ? [...rules, rule] : rules.map(item => item.from === editing ? rule : item);
      if (update(next)) {
        setSource("");
        setReplacement("");
        setEditing(undefined);
      }
    }}>
      <label>{t("Исходный текст", "Source text")} <input required value={source} onChange={event => setSource(event.target.value)} /></label>
      <label>{t("Замена", "Replacement")} <input required value={replacement} onChange={event => setReplacement(event.target.value)} /></label>
      <button type="submit">{editing === undefined ? t("Добавить", "Add") : t("Сохранить", "Save")}</button>
    </form>
    <ul>{rules.map(rule => <li key={rule.from}>
      <span>{rule.from} → {rule.to}</span>{" "}
      <button type="button" onClick={() => {
        setEditing(rule.from);
        setSource(rule.from);
        setReplacement(rule.to);
      }}>{t("Изменить", "Edit")}</button>{" "}
      <button type="button" onClick={() => {
        if (update(rules.filter(item => item.from !== rule.from)) && editing === rule.from) {
          setEditing(undefined);
          setSource("");
          setReplacement("");
        }
      }}>{t("Удалить", "Delete")}</button>
    </li>)}</ul>
    <label>{t("Заменить словарь из JSON", "Replace dictionary from JSON")}
      <input type="file" accept=".json,application/json" onChange={event => {
        const file = event.target.files?.[0];
        event.target.value = "";
        void importRules(file);
      }} />
    </label>
    <button type="button" onClick={download}>{t("Экспортировать JSON", "Export JSON")}</button>
    {feedback && <p role="status">{feedback}</p>}
  </>;
}
