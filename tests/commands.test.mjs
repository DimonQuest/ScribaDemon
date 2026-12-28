import { test } from "node:test";
import assert from "node:assert/strict";
import { applyVoiceCommands, defaultCommands, readCommands } from "../src/commands.ts";
import { recording } from "../src/recording.ts";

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

test("invalid saved commands fall back to the defaults", () => {
  assert.throws(() => readCommands("not json"));
  assert.throws(() => readCommands("[{}]"));
  assert.deepEqual(readCommands(JSON.stringify(defaultCommands())), defaultCommands());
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

test("a cancel phrase in the preview cancels the active recording", async () => {
  let cancelled = 0;
  const recorder = recording({
    start: async () => 2,
    level: async () => 10,
    preview: async () => "keep это отмени запись",
    cancel: async () => { cancelled++; },
    commands: text => applyVoiceCommands(text, enabled(defaultCommands(), "cancel"))
  });
  await recorder.start(null, "russian");
  await recorder.poll();
  assert.equal(recorder.state().phase, "off");
  assert.equal(cancelled, 1);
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

test("a cancel phrase in the final transcript discards it without delivery", async () => {
  const delivered = [];
  const recorder = recording({
    start: async () => 5,
    stop: async () => "draft это отмени запись",
    deliver: async (id, text) => { delivered.push(text); return "inserted"; },
    commands: text => applyVoiceCommands(text, enabled(defaultCommands(), "cancel"))
  });
  await recorder.start(null, "russian");
  await recorder.stop();
  assert.deepEqual(delivered, []);
  assert.deepEqual(recorder.state(), {phase: "off", level: 0});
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
