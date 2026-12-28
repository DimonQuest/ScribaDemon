import { test } from "node:test";
import assert from "node:assert/strict";
import {
  OPERATIONS,
  emptyState,
  externalOperations,
  failureMessage,
  indicatorText,
  operationLabel,
} from "../src/external.ts";

const ru = (r) => r;
const en = (_r, e) => e;

test("all operations start on local processing and no indicator is shown", () => {
  const state = emptyState();
  assert.deepEqual(OPERATIONS, ["speech", "translation", "enhance"]);
  assert.deepEqual(externalOperations(state), []);
  assert.equal(indicatorText(state, ru), "");
  assert.equal(indicatorText(state, en), "");
  assert.equal(indicatorText(null, ru), "");
  for (const operation of OPERATIONS) {
    assert.equal(state[operation].external, false);
    assert.equal(state[operation].has_key, false);
  }
});

test("the indicator names every operation that leaves the computer", () => {
  const state = emptyState();
  state.speech.external = true;
  state.enhance.external = true;
  assert.deepEqual(externalOperations(state), ["speech", "enhance"]);
  const russian = indicatorText(state, ru);
  assert.match(russian, /внешний API/i);
  assert.match(russian, /распознавание/);
  assert.match(russian, /улучшение текста/);
  assert.doesNotMatch(russian, /перевод/);
  const english = indicatorText(state, en);
  assert.match(english, /external API/i);
  assert.match(english, /speech recognition/);
  assert.match(english, /text enhancement/);
  assert.doesNotMatch(english, /translation/);
  assert.equal(operationLabel("translation", ru), "перевод");
});

test("only explicitly enabled operations are external", () => {
  const state = emptyState();
  state.translation.external = true;
  state.translation.base_url = "http://127.0.0.1:11434/v1";
  state.translation.model = "qwen";
  assert.deepEqual(externalOperations(state), ["translation"]);
  state.translation.external = false;
  assert.deepEqual(externalOperations(state), []);
  assert.equal(indicatorText(state, ru), "");
});

test("failure codes map to fixed bilingual messages without secrets", () => {
  for (const code of [
    "external_config",
    "external_network",
    "external_auth",
    "external_http",
    "external_response",
    "busy",
    "disk",
  ]) {
    const russian = failureMessage(code, ru);
    const english = failureMessage(code, en);
    assert.ok(russian, code);
    assert.ok(english, code);
    assert.equal(failureMessage(code, ru), russian, "messages are deterministic");
  }
  assert.equal(failureMessage("unknown", ru), null);
  assert.equal(failureMessage("local", ru), null);
  for (const code of ["external_network", "external_auth", "external_http", "external_response"]) {
    assert.doesNotMatch(failureMessage(code, ru), /Bearer|sk-|ключ[\s:]+[A-Za-z0-9]/i);
  }
});
