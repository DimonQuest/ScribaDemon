import { test } from "node:test";
import assert from "node:assert/strict";
import { locale } from "../src/appearance.ts";

test("language follows Windows unless manually selected", () => {
  assert.equal(locale("system", "ru-RU"), "ru");
  assert.equal(locale("system", "en-GB"), "en");
  assert.equal(locale("system", "fr-FR"), "en");
  assert.equal(locale("en", "ru"), "en");
  assert.equal(locale("ru", "en-US"), "ru");
});

import { floatingAlpha, readAppearance } from "../src/appearance.ts";

test("floating panel follows opacity but stays translucent", () => {
  assert.equal(floatingAlpha(90), 0.72);
  assert.equal(floatingAlpha(40), 0.32);
  assert.equal(floatingAlpha(100), 0.8);
  assert.equal(floatingAlpha(10), 0.3);
});

test("saved appearance survives restart and invalid data resets to safe defaults", () => {
  const saved = { language: "en", theme: "graphite", opacity: 85 };
  assert.deepEqual(readAppearance(JSON.stringify(saved)), saved);
  for (const raw of ["null", "{", '{"theme":"unsupported","opacity":0,"language":"xx"}']) {
    assert.deepEqual(readAppearance(raw), { language:"system", theme:"system", opacity:90 });
  }
});
