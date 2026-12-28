import { test } from "node:test";
import assert from "node:assert/strict";
import { applyVoiceCommands, defaultCommands, mergeCommands, readCommands } from "../src/commands.ts";
import { recording } from "../src/recording.ts";
import { formatTranscript } from "../src/transcript.ts";

function enabled(commands, ...ids) {
  return commands.map(command => ids.includes(command.id) ? command : {...command, enabled: false});
}

test("enabled commands turn spoken phrases into punctuation on both languages", () => {
  const commands = enabled(defaultCommands(), "comma", "period", "question", "exclamation", "bracket-open", "bracket-close", "quotes");
  assert.equal(applyVoiceCommands("привет запятая мир", commands).text, "привет, мир");
  assert.equal(applyVoiceCommands("hello comma world", commands).text, "hello, world");
  assert.equal(applyVoiceCommands("stop точка", commands).text, "stop.");
  assert.equal(applyVoiceCommands("right question mark", commands).text, "right?");
  assert.equal(applyVoiceCommands("wow восклицательный знак", commands).text, "wow!");
  assert.equal(applyVoiceCommands("note открывающая скобка x закрывающая скобка", commands).text, "note (x)");
  assert.equal(applyVoiceCommands("quote кавычки word", commands).text, 'quote"word');
});

test("new line and paragraph commands split the text", () => {
  const commands = enabled(defaultCommands(), "newline", "paragraph");
  assert.equal(applyVoiceCommands("one new line two", commands).text, "one\ntwo");
  assert.equal(applyVoiceCommands("новый абзац конец", commands).text, "\n\nконец");
});

test("delete command removes the last spoken word", () => {
  const commands = enabled(defaultCommands(), "delete");
  assert.equal(applyVoiceCommands("alpha beta удали последнее слово", commands).text, "alpha");
  assert.equal(applyVoiceCommands("alpha beta delete last word", commands).text, "alpha");
});

test("cancel command is reported as an action and drops its phrase", () => {
  const commands = enabled(defaultCommands(), "cancel");
  const result = applyVoiceCommands("keep это отмени запись", commands);
  assert.equal(result.cancel, true);
  assert.equal(result.text, "keep это");
});

test("disabled commands leave their phrases as plain text", () => {
  const commands = defaultCommands().map(command => ({...command, enabled: false}));
  const result = applyVoiceCommands("привет запятая мир отмени запись удали слово", commands);
  assert.equal(result.cancel, false);
  assert.equal(result.text, "привет запятая мир отмени запись удали слово");
});

test("user-defined commands join the defaults and are applied", () => {
  const custom = {id: "custom.dash", kind: "insert", insert: "—", phrases: ["тире"], enabled: true};
  const commands = [...defaultCommands(), custom];
  assert.equal(applyVoiceCommands("слово тире слово", commands).text, "слово — слово");
});

test("phrases match whole words only and ignore case", () => {
  const commands = enabled(defaultCommands(), "comma");
  assert.equal(applyVoiceCommands("ЗАПЯТАЯ середина", commands).text, ", середина");
  assert.equal(applyVoiceCommands("запятаях", commands).text, "запятаях");
});

test("invalid saved commands are rejected and valid state round-trips", () => {
  assert.throws(() => readCommands("not json"));
  assert.throws(() => readCommands("[{}]"));
  assert.throws(() => readCommands('[{"id":"x","kind":"unknown","phrases":["say"],"enabled":true}]'));
  assert.throws(() => readCommands('[{"id":"x","kind":"insert","phrases":["say"],"enabled":true}]'));
  assert.throws(() => readCommands('[{"id":"x","kind":"insert","insert":",","phrases":[],"enabled":true}]'));
  const saved = defaultCommands().map(command =>
    command.id === "comma" ? {...command, enabled: false} : command);
  saved.push({id: "custom.dash", kind: "insert", insert: "—", phrases: ["тире", "dash"], enabled: false, custom: true});
  assert.deepEqual(readCommands(JSON.stringify(saved)), saved);
  assert.deepEqual(readCommands(JSON.stringify(defaultCommands())), defaultCommands());
});

test("saved disabled state survives reload and new defaults are merged in", () => {
  const defaults = defaultCommands();
  const saved = defaults.filter(command => command.id !== "cancel").map(command =>
    command.id === "comma" ? {...command, enabled: false} : command);
  saved.push({id: "custom.dash", kind: "insert", insert: "—", phrases: ["тире"], enabled: true, custom: true});
  const merged = mergeCommands(saved, defaults);
  assert.equal(merged.find(command => command.id === "comma").enabled, false);
  assert.equal(merged.find(command => command.id === "comma").phrases.length, 2);
  assert.ok(merged.find(command => command.id === "cancel"));
  assert.equal(merged.filter(command => command.id === "comma").length, 1);
  assert.equal(merged.filter(command => command.id === "custom.dash").length, 1);
  assert.deepEqual(merged.find(command => command.id === "custom.dash").phrases, ["тире"]);
  assert.equal(merged.length, defaults.length + 1);
});

test("empty input and disabled commands never rewrite speech", () => {
  const commands = enabled(defaultCommands(), "comma", "delete", "cancel");
  assert.deepEqual(applyVoiceCommands("", commands), {text: "", cancel: false});
  assert.deepEqual(applyVoiceCommands("   ", commands), {text: "   ", cancel: false});
  assert.deepEqual(applyVoiceCommands("hello comma", []), {text: "hello comma", cancel: false});
});

test("delete removes one preceding word at the start, middle and end", () => {
  const commands = enabled(defaultCommands(), "delete");
  assert.equal(applyVoiceCommands("alpha beta удали слово gamma", commands).text, "alpha gamma");
  assert.equal(applyVoiceCommands("delete word", commands).text, "");
  assert.equal(applyVoiceCommands("delete word tail", commands).text, "tail");
  assert.equal(applyVoiceCommands("alpha beta delete word", commands).text, "alpha");
});

test("punctuation, newline and paragraph cleanup work at text boundaries", () => {
  const commands = enabled(defaultCommands(), "comma", "period", "newline", "paragraph");
  assert.equal(applyVoiceCommands("hello comma world period", commands).text, "hello, world.");
  assert.equal(applyVoiceCommands("comma hello", commands).text, ", hello");
  assert.equal(applyVoiceCommands("first новый абзац second", commands).text, "first\n\nsecond");
  assert.equal(applyVoiceCommands("one new line two", commands).text, "one\ntwo");
});

test("a disabled custom command leaves its phrase in the text", () => {
  const custom = {id: "custom.dash", kind: "insert", insert: "—", phrases: ["тире"], enabled: false};
  assert.equal(
    applyVoiceCommands("слово тире слово", [...defaultCommands(), custom]).text,
    "слово тире слово"
  );
});

test("no voice command sends a message by default", () => {
  const commands = defaultCommands();
  const raw = "send message отправь сообщение";
  assert.deepEqual(applyVoiceCommands(raw, commands), {text: raw, cancel: false});
});

test("commands in the preview are applied while recording", async () => {
  const recorder = recording({
    start: async () => 1,
    level: async () => 10,
    preview: async () => "hello comma world",
    cancel: async () => {},
    commands: text => applyVoiceCommands(text, enabled(defaultCommands(), "comma"))
  });
  await recorder.start(null, "english");
  await recorder.poll();
  assert.equal(recorder.state().preview, "hello, world");
});

test("a cancel phrase in the preview cancels the active recording without history", async () => {
  let cancelled = 0;
  let stopped = 0;
  const recorded = [];
  const recorder = recording({
    start: async () => 2,
    level: async () => 10,
    preview: async () => "keep это отмени запись",
    cancel: async () => { cancelled++; },
    stop: async () => { stopped++; return "never"; },
    record: async text => { recorded.push(text); },
    commands: text => applyVoiceCommands(text, enabled(defaultCommands(), "cancel"))
  });
  await recorder.start(null, "russian");
  await recorder.poll();
  assert.equal(recorder.state().phase, "off");
  assert.equal(cancelled, 1);
  assert.equal(stopped, 0);
  assert.deepEqual(recorded, []);
});

test("a delete-word phrase updates the preview", async () => {
  const recorder = recording({
    start: async () => 8,
    level: async () => 10,
    preview: async () => "alpha beta delete last word",
    cancel: async () => {},
    commands: text => applyVoiceCommands(text, enabled(defaultCommands(), "delete"))
  });
  await recorder.start(null, "english");
  await recorder.poll();
  assert.equal(recorder.state().preview, "alpha");
});

test("disabled commands keep the phrase in the preview", async () => {
  const recorder = recording({
    start: async () => 3,
    level: async () => 10,
    preview: async () => "hello comma world",
    cancel: async () => {},
    commands: text => applyVoiceCommands(text, defaultCommands().map(command => ({...command, enabled: false})))
  });
  await recorder.start(null, "english");
  await recorder.poll();
  assert.equal(recorder.state().preview, "hello comma world");
});

test("commands run before formatting and delivery of the final text", async () => {
  const delivered = [];
  const recorder = recording({
    start: async () => 4,
    stop: async () => "hello comma world",
    format: text => text.toUpperCase(),
    deliver: async (id, text) => { delivered.push(text); return "inserted"; },
    commands: text => applyVoiceCommands(text, enabled(defaultCommands(), "comma"))
  });
  await recorder.start(null, "english");
  await recorder.stop();
  assert.deepEqual(delivered, ["HELLO, WORLD"]);
  assert.equal(recorder.state().text, "hello, world");
});

test("commands run before dictionary, formatting, translation and history", async () => {
  const calls = [];
  const recorder = recording({
    start: async () => 7,
    stop: async () => "привет запятая гит хаб",
    commands: text => applyVoiceCommands(text, enabled(defaultCommands(), "comma")),
    format: text => formatTranscript(text, "standard", [{from: "гит хаб", to: "GitHub"}]),
    translate: async (session, text) => {
      calls.push(["translate", session, text]);
      return {text: "Hello, GitHub", translated: true, status: "translated"};
    },
    deliver: async (id, text, confirm) => {
      calls.push(["deliver", id, text, confirm]);
      return "inserted";
    },
    record: async text => { calls.push(["record", text]); }
  });
  await recorder.start(null, "russian");
  await recorder.stop();
  assert.deepEqual(calls, [
    ["translate", 7, "Привет, GitHub."],
    ["deliver", 7, "Hello, GitHub", false],
    ["record", "Hello, GitHub"]
  ]);
  assert.equal(recorder.state().text, "привет, гит хаб");
  assert.equal(recorder.state().rendered, "Hello, GitHub");
});

test("a cancel phrase in the final transcript prevents formatting, translation, delivery and history", async () => {
  const calls = [];
  const recorder = recording({
    start: async () => 5,
    stop: async () => "draft это отмени запись",
    format: text => { calls.push(["format", text]); return text; },
    translate: async () => {
      calls.push(["translate"]);
      return {text: "late", translated: true, status: "translated"};
    },
    deliver: async () => { calls.push(["deliver"]); return "inserted"; },
    record: async () => { calls.push(["record"]); },
    commands: text => applyVoiceCommands(text, enabled(defaultCommands(), "cancel"))
  });
  await recorder.start(null, "russian");
  await recorder.stop();
  assert.deepEqual(calls, []);
  assert.deepEqual(recorder.state(), {phase: "off", level: 0});
});

test("disabled commands in the final transcript stay text and are never sent automatically", async () => {
  const delivered = [];
  const recorded = [];
  const recorder = recording({
    start: async () => 9,
    stop: async () => "hello comma world отправь сообщение",
    commands: text => applyVoiceCommands(text, defaultCommands().map(command => ({...command, enabled: false}))),
    deliver: async (id, text, confirm) => { delivered.push([text, confirm]); return "manual"; },
    record: async text => { recorded.push(text); }
  });
  await recorder.start(null, "english");
  await recorder.stop();
  assert.deepEqual(delivered, [["hello comma world отправь сообщение", false]]);
  assert.deepEqual(recorded, ["hello comma world отправь сообщение"]);
  assert.equal(recorder.state().receipt, "manual");
});

test("no automatic sending: without a commands hook the transcript flows unchanged", async () => {
  const delivered = [];
  const recorder = recording({
    start: async () => 6,
    stop: async () => "send message отправь сообщение",
    deliver: async (id, text) => { delivered.push(text); return "manual"; }
  });
  await recorder.start(null, "russian");
  await recorder.stop();
  assert.deepEqual(delivered, ["send message отправь сообщение"]);
  assert.equal(recorder.state().receipt, "manual");
});
