import { test } from "node:test";
import assert from "node:assert/strict";
import { formatTranscript, readDictionary } from "../src/transcript.ts";

test("verbatim keeps punctuation, whitespace and negative words", () => {
  const raw = "  anna don't submit five copies!  ";
  assert.equal(formatTranscript(raw, "verbatim", []), raw);
});

test("standard keeps a negative and formats common Russian and English counts", () => {
  assert.equal(formatTranscript("не отправляй сорок два отчёта", "standard", []), "Не отправляй 42 отчёта.");
  assert.equal(formatTranscript("don't send twenty four copies", "standard", []), "Don't send 24 copies.");
});

test("smart removes explicit hesitation and immediate stutter without changing quotes", () => {
  assert.equal(formatTranscript("um, I I did not send five copies", "smart", []), "I did not send 5 copies.");
  assert.equal(formatTranscript('say "um, stay here"', "smart", []), 'Say "um, stay here".');
});

test("dictionary applies whole phrases in one pass and preserves technical casing", () => {
  const dictionary = [{from:"гит хаб", to:"GitHub"}, {from:"ридми", to:"README"}, {from:"GitHub", to:"changed"}];
  assert.equal(formatTranscript("гит хаб и ридми", "standard", dictionary), "GitHub и README.");
  assert.equal(formatTranscript("ридмишник", "verbatim", dictionary), "ридмишник");
  assert.deepEqual(readDictionary(JSON.stringify(dictionary)), dictionary);
  assert.throws(() => readDictionary('[{"from":"","to":"bad"}]'));
  assert.throws(() => readDictionary('[{"from":"Foo","to":"x"},{"from":"foo","to":"y"}]'));
});
