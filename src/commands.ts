export type CommandKind = "insert" | "newline" | "paragraph" | "delete" | "cancel";
export type VoiceCommand = {
  id: string;
  kind: CommandKind;
  /** Symbol inserted for the "insert" kind, for example "," or "\"". */
  insert?: string;
  /** Phrases recognized in speech; Russian and English phrases live in the same list. */
  phrases: string[];
  enabled: boolean;
  /** Commands created by the user can be removed from the settings. */
  custom?: boolean;
};
export type CommandResult = { text: string; cancel: boolean };

const kinds: CommandKind[] = ["insert", "newline", "paragraph", "delete", "cancel"];

function command(
  id: string, kind: CommandKind, phrases: string[], insert?: string, custom?: boolean
): VoiceCommand {
  return insert === undefined
    ? {id, kind, phrases, enabled: true, ...(custom ? {custom} : {})}
    : {id, kind, insert, phrases, enabled: true, ...(custom ? {custom} : {})};
}

export function defaultCommands(): VoiceCommand[] {
  return [
    command("comma", "insert", ["запятая", "comma"], ","),
    command("period", "insert", ["точка", "period", "full stop"], "."),
    command("exclamation", "insert", ["восклицательный знак", "восклицательный", "exclamation mark", "exclamation"], "!"),
    command("question", "insert", ["вопросительный знак", "question mark"], "?"),
    command("bracket-open", "insert", ["открывающая скобка", "open bracket"], "("),
    command("bracket-close", "insert", ["закрывающая скобка", "close bracket"], ")"),
    command("quotes", "insert", ["кавычки", "quotes"], "\""),
    command("newline", "newline", ["новая строка", "с новой строки", "new line", "newline"]),
    command("paragraph", "paragraph", ["новый абзац", "new paragraph"]),
    command("delete", "delete", ["удали слово", "удали последнее слово", "delete word", "delete last word"]),
    command("cancel", "cancel", ["отмени запись", "отмени диктовку", "cancel dictation", "cancel recording"])
  ];
}

/** Keeps saved choices (including disabled ones) and adds defaults introduced later. */
export function mergeCommands(
  saved: readonly VoiceCommand[], defaults: readonly VoiceCommand[]
): VoiceCommand[] {
  const known = new Set(saved.map(command => command.id));
  return [...saved, ...defaults.filter(command => !known.has(command.id))];
}

export function readCommands(json: string): VoiceCommand[] {
  const values: unknown = JSON.parse(json);
  if (!Array.isArray(values)) throw new Error("Expected an array of voice commands");
  return values.map(value => {
    const saved = value as Record<string, unknown> | null;
    if (typeof saved?.id !== "string" || !saved.id) throw new Error("Command needs an id");
    if (!kinds.includes(saved.kind as CommandKind)) throw new Error("Unknown command kind");
    if (typeof saved.enabled !== "boolean") throw new Error("Command needs an enabled flag");
    if (!Array.isArray(saved.phrases) || !saved.phrases.length ||
      saved.phrases.some(phrase => typeof phrase !== "string" || !phrase.trim())) {
      throw new Error("Command needs at least one phrase");
    }
    if (saved.kind === "insert" && (typeof saved.insert !== "string" || !saved.insert.trim())) {
      throw new Error("Insert command needs a symbol");
    }
    return value as VoiceCommand;
  });
}

function escapePhrase(phrase: string): string {
  return phrase.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/**
 * Replaces recognized command phrases in the dictation text. Disabled commands are
 * not recognized, so their phrases stay in the text as plain words. Returns the
 * rewritten text and the cancel action for the "cancel" kind.
 */
export function applyVoiceCommands(text: string, commands: readonly VoiceCommand[]): CommandResult {
  const byPhrase = new Map<string, VoiceCommand>();
  for (const command of commands) {
    if (!command.enabled) continue;
    for (const phrase of command.phrases) byPhrase.set(phrase.trim().toLowerCase(), command);
  }
  if (!byPhrase.size || !text) return {text, cancel: false};
  const choices = [...byPhrase.keys()].sort((a, b) => b.length - a.length).map(escapePhrase).join("|");
  const pattern = new RegExp(`(?<![\\p{L}\\p{N}_])(?:${choices})(?![\\p{L}\\p{N}_])`, "giu");
  let result = "";
  let last = 0;
  let cancel = false;
  let applied = false;
  for (const match of text.matchAll(pattern)) {
    const matched = byPhrase.get(match[0].toLowerCase());
    if (!matched) continue;
    const start = match.index ?? 0;
    let segment = text.slice(last, start);
    let replacement = "";
    switch (matched.kind) {
      case "insert":
        replacement = matched.insert ?? "";
        break;
      case "newline":
        replacement = "\n";
        break;
      case "paragraph":
        replacement = "\n\n";
        break;
      case "delete":
        segment = segment.replace(/\S+\s*$/, "");
        break;
      case "cancel":
        cancel = true;
        break;
    }
    if (!replacement) segment = segment.replace(/\s+$/, "");
    result += segment + replacement;
    last = start + match[0].length;
    applied = true;
  }
  if (!applied) return {text, cancel: false};
  result += text.slice(last);
  result = result
    .replace(/^[ \t]+/, "")
    .replace(/[ \t]+([,.)!?"»\]])/g, "$1")
    .replace(/([(["«]) +/g, "$1")
    .replace(/[ \t]*\n[ \t]*/g, "\n")
    .replace(/\n{3,}/g, "\n\n");
  return {text: result, cancel};
}
