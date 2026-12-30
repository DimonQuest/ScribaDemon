import {test} from 'node:test';
import assert from 'node:assert/strict';
import {
  STEPS, initialWizard, advance, gotoStep, canAdvance,
  measure, recommendProfile, chooseProfile, applyMeasurement, selectProfile, setLanguage,
  readCompletion, saveCompletion, completionFromRecord, onboardingRecord, reconcileCompletion,
  modelPathFor, languageFromModel, isBalancedModel, ONBOARDING_KEY, MODELS, LITE_RAM_BUDGET_MIB,
  BALANCED_LANGUAGE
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
  // Balanced (GigaAM) is a manual choice: the wizard recommends Lite only.
  assert.deepEqual(chooseProfile("balanced", null), {profile: "balanced", manual: true});
  assert.deepEqual(chooseProfile("balanced", "lite"), {profile: "balanced", manual: true});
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

test("memory decides whether the supported Lite profile is recommended", () => {
  const atBudget = measure({mic: "recording", ram: mib(LITE_RAM_BUDGET_MIB), ms: 500, duration: 2000});
  assert.deepEqual(recommendProfile(atBudget, "ru"),
    {profile: "lite", model: MODELS.ru, reason: "measured"});

  const overBudget = measure({mic: "recording", ram: mib(LITE_RAM_BUDGET_MIB + 1), ms: 500, duration: 2000});
  assert.deepEqual(recommendProfile(overBudget, "ru"),
    {profile: null, model: MODELS.ru, reason: "memory"});

  // Speed without memory data is not enough to claim the profile fits.
  const noMemory = measure({mic: "recording", ram: null, ms: 500, duration: 2000});
  assert.equal(noMemory.state, "measured");
  assert.deepEqual(recommendProfile(noMemory, "en"),
    {profile: null, model: MODELS.en, reason: "memory"});

  // A new over-budget measurement drops the previous automatic choice.
  let state = applyMeasurement(initialWizard(), {mic: "recording", ram: mib(512), ms: 400, duration: 2000});
  assert.equal(state.profile, "lite");
  assert.equal(state.manual, false);
  state = applyMeasurement(state, {mic: "recording", ram: mib(2048), ms: 400, duration: 2000});
  assert.equal(state.recommended, null);
  assert.equal(state.profile, null);
  assert.equal(canAdvance({...state, step: 4}), false);
});

test("a manual Lite choice works without a recommendation and survives re-measurement", () => {
  let state = applyMeasurement(initialWizard(), {mic: null, ram: null, ms: null, duration: null});
  state = {...state, step: 4};
  assert.equal(canAdvance(state), false);
  state = selectProfile(state, "lite");
  assert.deepEqual({profile: state.profile, manual: state.manual}, {profile: "lite", manual: true});
  assert.equal(canAdvance(state), true);

  // A later measurement recommends Lite, but the user's manual selection stays manual.
  state = applyMeasurement(state, {mic: "recording", ram: mib(512), ms: 400, duration: 2000});
  assert.equal(state.profile, "lite");
  assert.equal(state.manual, true);
  state = advance(state);
  assert.equal(state.done, true);

  // Accepting the recommendation explicitly is not a manual override.
  const recommended = applyMeasurement(initialWizard(), {mic: "recording", ram: mib(512), ms: 400, duration: 2000});
  assert.equal(selectProfile(recommended, "lite").manual, false);
  // Balanced is supported as a manual choice; Quality stays unavailable.
  assert.equal(selectProfile(recommended, "balanced").profile, "balanced");
  assert.equal(selectProfile(recommended, "quality").profile, "lite");
});

test("changing the speech language invalidates the old measurement", () => {
  let state = applyMeasurement(initialWizard(), {mic: "recording", ram: mib(512), ms: 400, duration: 2000});
  assert.equal(state.profile, "lite");
  state = {...state, step: 1};
  assert.equal(setLanguage(state, "ru"), state);
  state = setLanguage(state, "en");
  assert.equal(state.language, "en");
  assert.equal(state.measurement, null);
  assert.equal(state.recommended, null);
  assert.equal(state.profile, null);

  // A manual profile choice is independent of the measured language and is kept.
  const skipped = applyMeasurement(initialWizard(), {mic: null, ram: null, ms: null, duration: null});
  const manual = selectProfile(skipped, "lite");
  const moved = setLanguage(manual, "en");
  assert.equal(moved.profile, "lite");
  assert.equal(moved.manual, true);
  assert.equal(moved.measurement, null);
});

test("the catalog model for a language maps to a local path", () => {
  const models = ["C:\\m\\vosk-model-small-ru-0.22", "C:\\m\\vosk-model-small-en-us-0.15"];
  assert.equal(modelPathFor(models, "en"), models[1]);
  assert.equal(modelPathFor(models, "ru"), models[0]);
  assert.equal(modelPathFor([], "en"), "");
  assert.equal(modelPathFor([], "en", "D:\\custom\\vosk-model-small-en-us-0.15"),
    "D:\\custom\\vosk-model-small-en-us-0.15");
  assert.equal(modelPathFor([], "ru", "D:\\custom\\vosk-model-small-en-us-0.15"), "");
  assert.equal(languageFromModel("C:\\models\\vosk-model-small-en-us-0.15"), "en");
  assert.equal(languageFromModel("C:\\models\\vosk-model-small-ru-0.22"), "ru");
  assert.equal(languageFromModel(""), null);
  assert.equal(languageFromModel(null), null);
  assert.equal(initialWizard("en").language, "en");
});

test("Balanced maps to the GigaAM model for Russian only", () => {
  const giga = "E:\\ii\\Project\\ScribaDemon\\work\\cache\\giga";
  const models = ["C:\\m\\vosk-model-small-ru-0.22", "C:\\m\\vosk-model-small-en-us-0.15"];
  assert.equal(modelPathFor(models, "ru", "", "balanced", giga), giga);
  // Balanced recognizes Russian; without the GigaAM model it cannot run.
  assert.equal(modelPathFor(models, "en", "", "balanced", giga), "");
  assert.equal(modelPathFor(models, "ru", "", "balanced", ""), "");
  // The Lite profile never picks the GigaAM folder.
  assert.equal(modelPathFor(models, "ru", "", "lite", giga), models[0]);
  assert.equal(isBalancedModel(giga), true);
  assert.equal(isBalancedModel("C:\\Program Files\\ScribaDemon\\gigaam"), true);
  assert.equal(isBalancedModel("C:\\Models\\vosk-model-small-ru-0.22"), false);
  assert.equal(languageFromModel(giga), BALANCED_LANGUAGE);
  assert.equal(BALANCED_LANGUAGE, "ru");
});

test("completion reconciles the local mirror with the SQLite onboarding record", () => {
  const done = {done: true, profile: "lite", language: "en"};
  const empty = {done: false, profile: null, language: null};
  assert.deepEqual(completionFromRecord({done: true, profile: "lite", language: "en"}), done);
  assert.deepEqual(completionFromRecord({done: true, profile: "quality", language: "de"}),
    {done: true, profile: null, language: null});
  assert.deepEqual(completionFromRecord(null), empty);
  assert.deepEqual(onboardingRecord(done), {done: true, profile: "lite", language: "en"});
  assert.deepEqual(onboardingRecord(empty), {done: false, profile: "", language: ""});

  // A stored completion is authoritative and is mirrored into localStorage.
  assert.deepEqual(reconcileCompletion(empty, done),
    {completion: done, saveLocal: true, saveRemote: false});
  assert.deepEqual(reconcileCompletion(done, done),
    {completion: done, saveLocal: false, saveRemote: false});
  // A completion written locally by an older build is migrated into SQLite.
  assert.deepEqual(reconcileCompletion(done, empty),
    {completion: done, saveLocal: false, saveRemote: true});
  assert.deepEqual(reconcileCompletion(empty, empty),
    {completion: empty, saveLocal: false, saveRemote: false});
});
