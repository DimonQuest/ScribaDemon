import { test } from "node:test";
import assert from "node:assert/strict";
import { recording } from "../src/recording.ts";

test("explicit dictation shows level and returns the transcript on stop", async () => {
  const recorder = recording({
    start: async () => 1,
    level: async () => 64,
    stop: async () => "hello",
    cancel: async () => {}
  });
  assert.equal(recorder.state().phase, "off");
  await recorder.start(null, "english");
  await recorder.poll();
  assert.equal(recorder.state().level, 64);
  await recorder.stop();
  assert.deepEqual(recorder.state(), { phase: "off", level: 0, text: "hello" });
});

test("cancelling while the device opens releases the late session", async () => {
  const closed = [];
  const recorder = recording({
    start: async () => 3,
    cancel: async id => closed.push(id)
  });
  const opening = recorder.start(null, null);
  await recorder.cancel();
  await opening;
  assert.equal(recorder.state().phase, "off");
  assert.deepEqual(closed, [3]);
});

test("disconnect clears the level and offers recovery", async () => {
  const recorder = recording({
    start: async () => 2,
    level: async () => { throw "device"; },
    cancel: async () => {}
  });
  await recorder.start(null, null);
  await recorder.poll();
  assert.deepEqual(recorder.state(), { phase: "off", level: 0, error: "device" });
});

test("late recognition cannot overwrite another session after cancellation", async () => {
  let complete;
  let next = 0;
  const recorder = recording({
    start: async () => ++next,
    stop: () => new Promise(resolve => { complete = resolve; })
  });
  await recorder.start(null, "english");
  const pending = recorder.stop();
  await recorder.cancel();
  await recorder.start(null, "russian");
  complete("previous session");
  await pending;
  assert.deepEqual(recorder.state(), { phase: "recording", level: 0 });
});

test("permissions error returns to idle and allows a second attempt", async () => {
  let available = false;
  const recorder = recording({
    start: async () => {
      if (!available) throw "device";
      return 1;
    }
  });
  await recorder.start(null, "english");
  assert.equal(recorder.state().error, "device");
  available = true;
  await recorder.start(null, null);
  assert.equal(recorder.state().phase, "testing");
});

test("automatic end of speech finalizes once even with overlapping polls", async () => {
  let calls = 0;
  const recorder = recording({
    start: async () => 1,
    level: async () => null,
    stop: async () => { calls++; return "done"; },
    cancel: async () => {}
  });
  await recorder.start(null, "english");
  await Promise.all([recorder.poll(), recorder.poll()]);
  assert.equal(calls, 1);
  assert.equal(recorder.state().text, "done");
});

test("streaming preview cannot update a new recording after cancellation", async () => {
  let release, requested;
  const ready = new Promise(resolve => { requested = resolve; });
  let next = 0;
  const recorder = recording({
    start: async () => ++next,
    level: async () => 10,
    preview: async () => {
      requested();
      return new Promise(resolve => { release = resolve; });
    },
    cancel: async () => {}
  });
  await recorder.start(null, "english");
  const poll = recorder.poll();
  await ready;
  await recorder.cancel();
  await recorder.start(null, "russian");
  release("stale English preview");
  await poll;
  assert.equal(recorder.state().phase, "recording");
  assert.equal(recorder.state().preview, undefined);
});
