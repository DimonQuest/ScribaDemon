export type Mode = "verbatim" | "standard" | "smart";
export type Replacement = { from: string; to: string };

const units = [
  "one two three four five six seven eight nine".split(" "),
  "один два три четыре пять шесть семь восемь девять".split(" "),
];
const teens = [
  "ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split(" "),
  "десять одиннадцать двенадцать тринадцать четырнадцать пятнадцать шестнадцать семнадцать восемнадцать девятнадцать".split(" "),
];
const tens = [
  "twenty thirty forty fifty sixty seventy eighty ninety".split(" "),
  "двадцать тридцать сорок пятьдесят шестьдесят семьдесят восемьдесят девяносто".split(" "),
];
const numbers = new Map<string, number>([["zero", 0], ["ноль", 0]]);
for (let language = 0; language < units.length; language++) {
  units[language].forEach((word, i) => numbers.set(word, i + 1));
  teens[language].forEach((word, i) => numbers.set(word, i + 10));
  tens[language].forEach((word, i) => {
    const tensValue = (i + 2) * 10;
    numbers.set(word, tensValue);
    units[language].forEach((unit, j) => {
      numbers.set(`${word} ${unit}`, tensValue + j + 1);
      if (language === 0) numbers.set(`${word}-${unit}`, tensValue + j + 1);
    });
  });
}

function phrasePattern(phrases: Iterable<string>): RegExp {
  const choices = [...phrases].sort((a, b) => b.length - a.length)
    .map(phrase => phrase.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|");
  return new RegExp(`(?<![\\p{L}\\p{N}_])(?:${choices})(?![\\p{L}\\p{N}_])`, "giu");
}

const numberPattern = phrasePattern(numbers.keys());

export function readDictionary(json: string): Replacement[] {
  const values: unknown = JSON.parse(json);
  if (!Array.isArray(values)) throw new Error("Expected an array of replacements");
  const sources = new Set<string>();
  return values.map(value => {
    if (typeof value?.from !== "string" || typeof value?.to !== "string") {
      throw new Error("Expected source and replacement text");
    }
    const from = value.from.trim();
    const to = value.to.trim();
    if (!from || !to || sources.has(from.toLowerCase())) {
      throw new Error("Empty or duplicate replacement");
    }
    sources.add(from.toLowerCase());
    return {from, to};
  });
}

function clean(text: string, mode: Mode) {
  let result = text;
  if (mode === "smart") {
    result = result
      .replace(/(?<![\p{L}\p{N}])(?:um|uh|эм|э-э)(?:,\s*|\s+|$)/giu, "")
      .replace(/(^|[.!?]\s+)(I|я)\s+\2(?=\s)/giu, "$1$2");
  }
  return result.replace(numberPattern, word => String(numbers.get(word.toLowerCase())));
}

/** Applies the user dictionary only; shared by local and external enhancement. */
export function applyDictionary(text: string, rules: readonly Replacement[]): string {
  const replacements = new Map(rules.map(({from, to}) => [from.toLowerCase(), to]));
  if (!replacements.size) return text;
  return text.replace(phrasePattern(replacements.keys()), from => replacements.get(from.toLowerCase()) ?? from);
}

export function formatTranscript(text: string, mode: Mode, rules: readonly Replacement[]): string {
  if (mode !== "verbatim") {
    // Keep quoted speech and identifiers intact during automatic cleanup.
    text = text.split(/("[^"]*"|«[^»]*»|`[^`]*`)/u)
      .map((part, index) => index % 2 ? part : clean(part, mode)).join("").trim();
  }
  text = applyDictionary(text, rules);
  if (mode === "verbatim" || !text) return text;
  text = text.replace(/^\p{Ll}/u, letter => letter.toUpperCase());
  return /[.!?…]["»]?$/.test(text) ? text : text + ".";
}
