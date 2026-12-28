import { test } from "node:test";
import assert from "node:assert/strict";
import { recording } from "../src/recording.ts";

test("a finished fragment of a changed place is saved as a draft and never delivered", async () => {
  const deliveries = [];
  const recorder = recording({
    start: async () => 91,
    level: async () => 30,
    stop: async () => ({ text: "поздний фрагмент", place: "telegram", saved: true }),
    deliver: async (id, text) => { deliveries.push([id, text]); return "inserted"; },
    cancel: async () => {}
  });
  await recorder.start(null, "english");
  await recorder.poll();
  await recorder.stop();
  assert.deepEqual(deliveries, []);
  const state = recorder.state();
  assert.equal(state.phase, "off");
  assert.equal(state.text, "поздний фрагмент");
  assert.equal(state.place, "telegram");
  assert.equal(state.saved, true);
  // No receipt: the fragment belongs to its own draft, not to an unconfirmed insertion.
  assert.equal(state.receipt, undefined);
});

test("a saved place fragment never retries delivery and leaves the microphone off", async () => {
  let deliveries = 0;
  let stops = 0;
  const recorder = recording({
    start: async () => 92,
    stop: async () => { stops++; return { text: "сохранено", place: "browser", saved: true }; },
    deliver: async () => { deliveries++; return "inserted"; },
    cancel: async () => {}
  });
  await recorder.start(null, "english");
  await recorder.stop();
  await recorder.stop();
  await recorder.poll();
  assert.equal(stops, 1);
  assert.equal(deliveries, 0);
  assert.equal(recorder.state().phase, "off");
  assert.equal(recorder.state().place, "browser");
});

test("a late result of another session cannot overwrite a saved place draft state", async () => {
  let complete;
  const recorder = recording({
    start: async (device, model) => (model === "first" ? 1 : 2),
    stop: () => new Promise(resolve => { complete = resolve; }),
    deliver: async () => "inserted"
  });
  await recorder.start(null, "first");
  const pending = recorder.stop();
  await recorder.cancel();
  await recorder.start(null, "second");
  complete({ text: "late telegram fragment", place: "telegram", saved: true });
  await pending;
  assert.equal(recorder.state().phase, "recording");
  assert.equal(recorder.state().place, undefined);
});

test("a late fragment of an edited or deleted draft keeps its conflict and never gets inserted", async () => {
  let deliveries = 0;
  const recorder = recording({
    start: async () => 93,
    stop: async () => ({
      text: "поздний фрагмент", place: "telegram", saved: true, conflict: "stale"
    }),
    deliver: async () => { deliveries++; return "inserted"; }
  });
  await recorder.start(null, "english");
  await recorder.stop();
  assert.equal(deliveries, 0);
  const state = recorder.state();
  assert.equal(state.phase, "off");
  assert.equal(state.place, "telegram");
  assert.equal(state.conflict, "stale");
  assert.equal(state.saved, true);
});

test("a fragment without an identifiable place is saved as an unassigned draft", async () => {
  let deliveries = 0;
  const recorder = recording({
    start: async () => 94,
    stop: async () => ({ text: "без места", saved: true, conflict: "unplaced" }),
    deliver: async () => { deliveries++; return "inserted"; }
  });
  await recorder.start(null, "english");
  await recorder.stop();
  assert.equal(deliveries, 0);
  const state = recorder.state();
  assert.equal(state.phase, "off");
  assert.equal(state.saved, true);
  assert.equal(state.conflict, "unplaced");
  assert.equal(state.place, undefined);
});

test("Continue binds the new recording to the chosen place explicitly", async () => {
  const starts = [];
  const deliveries = [];
  const recorder = recording({
    start: async (device, model, place) => { starts.push([device, model, place]); return 95; },
    stop: async () => ({ text: "продолжение", place: "telegram", saved: true }),
    deliver: async () => { deliveries.push(1); return "inserted"; }
  });
  await recorder.start(null, "english", "telegram");
  await recorder.stop();
  assert.deepEqual(starts, [[null, "english", "telegram"]]);
  assert.deepEqual(deliveries, []);
  assert.equal(recorder.state().place, "telegram");
});

test("saved place fragments are not recorded to history or rewritten by voice commands", async () => {
  let commands = 0;
  const recorded = [];
  const recorder = recording({
    start: async () => 97,
    stop: async () => ({ text: "черновик", place: "telegram", saved: true }),
    commands: () => { commands++; return { text: "changed" }; },
    record: async text => { recorded.push(text); return true; }
  });
  await recorder.start(null, "english");
  await recorder.stop();
  assert.equal(commands, 0);
  assert.deepEqual(recorded, []);
  assert.equal(recorder.state().text, "черновик");
  assert.equal(recorder.state().saved, true);
});

test("a failed delivery is held in the original place draft, while insertion never holds", async () => {
  const held = [];
  const manual = recording({
    start: async () => 98,
    stop: async () => "поздний результат",
    format: text => text.toUpperCase(),
    deliver: async () => "manual",
    hold: async (id, text) => { held.push([id, text]); return true; }
  });
  await manual.start(null, "english");
  await manual.stop();
  assert.deepEqual(held, [[98, "ПОЗДНИЙ РЕЗУЛЬТАТ"]]);
  assert.equal(manual.state().receipt, "manual");
  assert.equal(manual.state().rendered, "ПОЗДНИЙ РЕЗУЛЬТАТ");

  const inserted = [];
  const delivered = recording({
    start: async () => 99,
    stop: async () => "готово",
    deliver: async () => "inserted",
    hold: async (id, text) => { inserted.push([id, text]); return true; }
  });
  await delivered.start(null, "english");
  await delivered.stop();
  assert.deepEqual(inserted, []);
  assert.equal(delivered.state().receipt, "inserted");
});

test("confirmation that fails to insert keeps the result in the place draft", async () => {
  const held = [];
  const recorder = recording({
    start: async () => 100,
    stop: async () => "replace me",
    deliver: async (id, text, confirmed) => confirmed ? "manual" : "confirm",
    hold: async (id, text) => { held.push([id, text]); return true; }
  });
  await recorder.start(null, "english");
  await recorder.stop();
  assert.deepEqual(held, []);
  assert.equal(recorder.state().receipt, "confirm");
  await recorder.confirm(100);
  assert.deepEqual(held, [[100, "replace me"]]);
  assert.equal(recorder.state().receipt, "manual");
});

test("saved place fragments are not formatted, translated, or delivered", async () => {
  let formatted = 0;
  let translated = 0;
  let deliveries = 0;
  const recorder = recording({
    start: async () => 96,
    stop: async () => ({ text: "as dictated", place: "telegram", saved: true }),
    format: text => { formatted++; return text + "!"; },
    translate: async () => {
      translated++;
      return { text: "translated", translated: true, status: "translated" };
    },
    deliver: async () => { deliveries++; return "inserted"; }
  });
  await recorder.start(null, "english");
  await recorder.stop();
  assert.equal(formatted, 0);
  assert.equal(translated, 0);
  assert.equal(deliveries, 0);
  assert.equal(recorder.state().text, "as dictated");
  assert.equal(recorder.state().rendered, undefined);
  assert.equal(recorder.state().phase, "off");
});
