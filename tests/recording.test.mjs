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

test("failed delivery preserves the transcript and never retries automatically", async () => {
  const calls = [];
  const recorder = recording({
    start: async () => 55,
    stop: async () => "one",
    format: text => text + ".",
    deliver: async (id, text) => { calls.push([id, text]); throw "timeout"; }
  });
  await recorder.start(null, "english");
  await recorder.stop();
  await recorder.stop();
  assert.deepEqual(calls, [[55, "one."]]);
  assert.equal(recorder.state().text, "one");
  assert.equal(recorder.state().receipt, "unknown");
});

test("Esc during transcription prevents all insertion attempts", async () => {
  let complete;
  let calls = 0;
  const recorder = recording({
    start: async () => 55,
    stop: () => new Promise(resolve => { complete = resolve; }),
    deliver: async () => { calls++; return "inserted"; }
  });
  await recorder.start(null, "english");
  const pending = recorder.stop();
  await recorder.cancel();
  complete("cancelled");
  await pending;
  assert.equal(calls, 0);
});

test("only explicit confirmation retries a changed selection", async () => {
  const calls = [];
  const recorder = recording({
    start: async () => 52,
    stop: async () => "ready",
    deliver: async (id, text, confirmed) => {
      calls.push(confirmed);
      return confirmed ? "inserted" : "confirm";
    }
  });
  await recorder.start(null, "english");
  await recorder.stop();
  assert.equal(recorder.state().receipt, "confirm");
  await recorder.confirm(52);
  await recorder.confirm(52);
  assert.deepEqual(calls, [false,true]);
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

test("translated text is delivered and reused for confirmation", async () => {
  const deliveries = [];
  const recorder = recording({
    start: async () => 70,
    stop: async () => "private source",
    format: text => text + "!",
    translate: async () => ({ text: "public target", translated: true, status: "translated", speech: "ru", layout: "en", target: "en" }),
    deliver: async (id, text, confirmed) => {
      deliveries.push([id, text, confirmed]);
      return confirmed ? "inserted" : "confirm";
    }
  });
  await recorder.start(null, "russian");
  await recorder.stop();
  assert.deepEqual(deliveries, [[70, "public target", false]]);
  assert.equal(recorder.state().text, "private source");
  assert.equal(recorder.state().translation.status, "translated");
  await recorder.confirm(70);
  assert.deepEqual(deliveries, [[70, "public target", false], [70, "public target", true]]);
  assert.equal(recorder.state().translation.speech, "ru");
});

test("a non-translated or failing translator keeps the formatted source text", async () => {
  const deliveries = [];
  const recorder = recording({
    start: async () => 71,
    stop: async () => "source words",
    format: text => text + "!",
    translate: async () => ({ text: "should never be delivered", translated: false, status: "missing" }),
    deliver: async (id, text) => {
      deliveries.push(text);
      return "manual";
    }
  });
  await recorder.start(null, "russian");
  await recorder.stop();
  assert.deepEqual(deliveries, ["source words!"]);
  assert.equal(recorder.state().rendered, "source words!");
  assert.equal(recorder.state().translation.status, "missing");
  assert.equal(recorder.state().translation.translated, false);
});

test("a thrown translation falls back to the formatted source and still delivers it", async () => {
  const deliveries = [];
  const recorder = recording({
    start: async () => 73,
    stop: async () => "source",
    translate: async () => { throw "unavailable"; },
    deliver: async (id, text) => {
      deliveries.push(text);
      return "manual";
    }
  });
  await recorder.start(null, "russian");
  await recorder.stop();
  assert.deepEqual(deliveries, ["source"]);
  assert.equal(recorder.state().rendered, "source");
  assert.equal(recorder.state().translation.status, "unavailable");
});

test("cancelling during translation prevents a late translated delivery", async () => {
  let release, started;
  const begun = new Promise(resolve => { started = resolve; });
  let deliveries = 0;
  const recorder = recording({
    start: async () => 72,
    stop: async () => "source",
    translate: () => {
      started();
      return new Promise(resolve => { release = resolve; });
    },
    deliver: async () => {
      deliveries++;
      return "inserted";
    },
    cancel: async () => {}
  });
  await recorder.start(null, "russian");
  const pending = recorder.stop();
  await begun;
  await recorder.cancel();
  release({ text: "late translation", translated: true, status: "translated" });
  await pending;
  assert.equal(deliveries, 0);
  assert.equal(recorder.state().phase, "off");
  assert.equal(recorder.state().text, undefined);
  assert.equal(recorder.state().rendered, undefined);
});

test("external enhancement replaces local formatting and receives dictionary-applied text", async () => {
  const enhanced = [];
  const deliveries = [];
  const recorder = recording({
    start: async () => 80,
    stop: async () => "привет мир",
    dictionary: text => text.replace("мир", "Мир"),
    format: () => { throw new Error("local formatting must not run for an external provider"); },
    enhance: async text => {
      enhanced.push(text);
      return "Привет, мир!";
    },
    deliver: async (id, text) => {
      deliveries.push(text);
      return "inserted";
    }
  });
  await recorder.start(null, "russian");
  await recorder.stop();
  assert.deepEqual(enhanced, ["привет Мир"]);
  assert.deepEqual(deliveries, ["Привет, мир!"]);
  assert.equal(recorder.state().rendered, "Привет, мир!");
  assert.equal(recorder.state().enhancement, undefined);
});

test("a failed external enhancement keeps the source text and reports the fixed code", async () => {
  const deliveries = [];
  const recorder = recording({
    start: async () => 81,
    stop: async () => "исходная фраза",
    dictionary: text => text + "!",
    format: () => { throw new Error("local formatting must not run for an external provider"); },
    enhance: async () => { throw "external_network"; },
    deliver: async (id, text) => {
      deliveries.push(text);
      return "manual";
    }
  });
  await recorder.start(null, "russian");
  await recorder.stop();
  assert.deepEqual(deliveries, ["исходная фраза!"]);
  assert.equal(recorder.state().rendered, "исходная фраза!");
  assert.equal(recorder.state().enhancement, "external_network");
  assert.equal(recorder.state().text, "исходная фраза");
});

test("a local dictionary failure never calls external enhancement", async () => {
  let enhanced = 0;
  let deliveries = 0;
  const recorder = recording({
    start: async () => 82,
    stop: async () => "source",
    dictionary: () => { throw "dictionary"; },
    enhance: async () => {
      enhanced++;
      return "should not happen";
    },
    deliver: async () => {
      deliveries++;
      return "inserted";
    }
  });
  await recorder.start(null, "russian");
  await recorder.stop();
  assert.equal(enhanced, 0);
  assert.equal(deliveries, 0);
  assert.equal(recorder.state().receipt, "unknown");
  assert.equal(recorder.state().rendered, "source");
});

test("local enhancement keeps using the local formatter without an external call", async () => {
  const deliveries = [];
  const recorder = recording({
    start: async () => 83,
    stop: async () => "local text",
    dictionary: () => { throw new Error("dictionary helper is only used by the external path"); },
    format: text => text.toUpperCase(),
    deliver: async (id, text) => {
      deliveries.push(text);
      return "inserted";
    }
  });
  await recorder.start(null, "russian");
  await recorder.stop();
  assert.deepEqual(deliveries, ["LOCAL TEXT"]);
  assert.equal(recorder.state().enhancement, undefined);
});

test("translation still runs after a successful external enhancement", async () => {
  const deliveries = [];
  const recorder = recording({
    start: async () => 84,
    stop: async () => "привет",
    enhance: async () => "Привет!",
    translate: async (_session, text) => {
      assert.equal(text, "Привет!");
      return { text: "Hello!", translated: true, status: "translated" };
    },
    deliver: async (id, text) => {
      deliveries.push(text);
      return "inserted";
    }
  });
  await recorder.start(null, "russian");
  await recorder.stop();
  assert.deepEqual(deliveries, ["Hello!"]);
  assert.equal(recorder.state().rendered, "Hello!");
  assert.equal(recorder.state().translation.status, "translated");
});
