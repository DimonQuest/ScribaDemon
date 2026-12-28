import { test } from "node:test";
import assert from "node:assert/strict";
import { recording } from "../src/recording.ts";
import { HISTORY_LIMIT, privacyNotice, historyLimitNote } from "../src/privacy.ts";

const t = (ru, en) => ru;

test("a finished dictation is recorded once with the final rendered text", async () => {
  const recorded = [];
  const recorder = recording({
    start: async () => 1,
    stop: async () => "слова",
    format: text => text + "!",
    deliver: async () => "inserted",
    record: async text => { recorded.push(text); return true; }
  });
  await recorder.start(null, "russian");
  await recorder.stop();
  assert.deepEqual(recorded, ["слова!"]);
  assert.equal(recorder.state().text, "слова");
});

test("an empty or whitespace transcript is never recorded", async () => {
  const recorded = [];
  const recorder = recording({
    start: async () => 2,
    stop: async () => "   \n  ",
    deliver: async () => "inserted",
    record: async text => { recorded.push(text); return true; }
  });
  await recorder.start(null, "russian");
  await recorder.stop();
  assert.deepEqual(recorded, []);
  assert.equal(recorder.state().text, "   \n  ");
});

test("a failing history write never loses the finished transcript", async () => {
  const recorder = recording({
    start: async () => 3,
    stop: async () => "private words",
    deliver: async () => "inserted",
    record: async () => { throw "disk full"; }
  });
  await recorder.start(null, "russian");
  await recorder.stop();
  assert.equal(recorder.state().text, "private words");
  assert.equal(recorder.state().rendered, "private words");
  assert.equal(recorder.state().phase, "off");
});

test("a cancelled session after transcription is not recorded", async () => {
  const recorded = [];
  const recorder = recording({
    start: async () => 4,
    stop: async () => "late text",
    deliver: async () => "inserted",
    record: async text => { recorded.push(text); return true; }
  });
  await recorder.start(null, "russian");
  const pending = recorder.stop();
  await recorder.cancel();
  await pending;
  assert.deepEqual(recorded, []);
  assert.equal(recorder.state().text, undefined);
});

test("history keeps at most fifty results and explains privacy limits", () => {
  assert.equal(HISTORY_LIMIT, 50);
  assert.match(
    historyLimitNote(t, HISTORY_LIMIT),
    /50/,
    "the limit must be visible to the user"
  );
  const off = privacyNotice({ historyEnabled: false, incognito: false, telemetry: false }, t);
  assert.match(off, /выключена/i);
  const incognito = privacyNotice({ historyEnabled: true, incognito: true, telemetry: false }, t);
  assert.match(incognito, /Инкогнито/);
  assert.match(incognito, /не сохраня/i);
  const normal = privacyNotice({ historyEnabled: true, incognito: false, telemetry: false }, t);
  assert.equal(normal, "");
});
