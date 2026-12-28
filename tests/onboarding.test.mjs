import {test} from 'node:test';
import assert from 'node:assert/strict';
import {
  STEPS, initialWizard, advance, gotoStep, canAdvance,
  measure, recommendProfile, chooseProfile, applyMeasurement, selectProfile,
  readCompletion, saveCompletion, ONBOARDING_KEY, MODELS
} from '../src/onboarding.ts';

const mib = n => n * 1048576;

test("a test recording measures speed and reports memory without GPU data", () => {
  assert.deepEqual(
    measure({mic: "recording", ram: mib(400), ms: 500, duration: 2000}),
    {state: "measured", speed: 4, ramMiB: 400}
  );
  // Memory is known but no transcription timing yet: honest estimating state.
  assert.deepEqual(
    measure({mic: "testing", ram: mib(300), ms: null, duration: null}),
    {state: "estimating", speed: null, ramMiB: 300}
  );
  assert.deepEqual(
    measure({mic: null, ram: null, ms: null, duration: null}),
    {state: "unavailable", speed: null, ramMiB: null}
  );
});

test("recommendation maps to the supported Vosk Lite profile and its model", () => {
  const measured = measure({mic: "recording", ram: mib(512), ms: 400, duration: 2000});
  assert.deepEqual(recommendProfile(measured, "ru"),
    {profile: "lite", model: MODELS.ru, reason: "measured"});
  assert.deepEqual(recommendProfile(measured, "en"),
    {profile: "lite", model: MODELS.en, reason: "measured"});
  const estimating = measure({mic: null, ram: mib(512), ms: null, duration: null});
  assert.deepEqual(recommendProfile(estimating, "ru"),
    {profile: null, model: MODELS.ru, reason: "estimating"});
  assert.deepEqual(recommendProfile(null, "en"),
    {profile: null, model: MODELS.en, reason: "unavailable"});
});

test("the recommendation can be changed manually but unsupported profiles are rejected", () => {
  assert.deepEqual(chooseProfile("lite", "lite"), {profile: "lite", manual: false});
  assert.deepEqual(chooseProfile("quality", "lite"), {error: "unsupported"});
  assert.deepEqual(chooseProfile("balanced", null), {error: "unsupported"});
  assert.deepEqual(chooseProfile("whisper", "lite"), {error: "unsupported"});
  // Manual selection sticks even when it differs from the recommendation.
  const state = applyMeasurement(initialWizard(), {mic: "recording", ram: mib(512), ms: 400, duration: 2000});
  const overridden = selectProfile(state, "quality");
  assert.equal(overridden.profile, state.profile); // rejected, unchanged
});

test("wizard steps run in order and gate on measurement and profile", () => {
  let state = initialWizard();
  assert.equal(state.step, 0);
  assert.equal(state.done, false);
  assert.ok(canAdvance(state)); // microphone default device is fine
  state = advance(state); // -> language
  assert.equal(state.step, 1);
  state = advance(state); // -> translation
  state = advance(state); // -> measure
  assert.equal(state.step, 3);
  assert.equal(canAdvance(state), false); // no measurement yet
  state = advance(state);
  assert.equal(state.step, 3);
  state = applyMeasurement(state, {mic: null, ram: mib(256), ms: null, duration: null});
  assert.ok(canAdvance(state));
  state = advance(state); // -> profile
  assert.equal(state.step, 4);
  assert.equal(canAdvance(state), false); // no profile chosen yet
  state = applyMeasurement(state, {mic: "recording", ram: mib(256), ms: 300, duration: 1500});
  assert.equal(state.profile, "lite");
  assert.ok(canAdvance(state));
  state = advance(state);
  assert.equal(state.done, true);
  const finished = advance(state);
  assert.equal(finished.done, true);
  assert.equal(gotoStep(finished, 99).step, STEPS.length - 1);
  assert.equal(gotoStep(finished, -3).step, 0);
});

test("completion state persists and survives corrupt storage", () => {
  const memory = new Map();
  const storage = {getItem: k => memory.get(k) ?? null, setItem: (k, v) => memory.set(k, v)};
  assert.deepEqual(readCompletion(storage), {done: false, profile: null, language: null});
  saveCompletion(storage, {done: true, profile: "lite", language: "en"});
  assert.equal(memory.has(ONBOARDING_KEY), true);
  assert.deepEqual(readCompletion(storage), {done: true, profile: "lite", language: "en"});
  memory.set(ONBOARDING_KEY, "{not json");
  assert.deepEqual(readCompletion(storage), {done: false, profile: null, language: null});
  memory.set(ONBOARDING_KEY, JSON.stringify({done: true, profile: "whisper", language: "de"}));
  assert.deepEqual(readCompletion(storage), {done: true, profile: null, language: null});
});
