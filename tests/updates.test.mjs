import { test } from "node:test";
import assert from "node:assert/strict";
import { describeUpdate, canInstall, canOpenRelease } from "../src/updates.ts";

const ru = (r) => r;
const en = (_r, e) => e;

test("no check yet explains that updates were not checked", () => {
  assert.match(describeUpdate(null, (r) => r), /не выполнялась/);
  assert.match(describeUpdate(null, (_r, e) => e), /not been checked/);
});

test("each backend state maps to a bilingual status line", () => {
  assert.match(describeUpdate({ state: "checking" }, ru), /Проверяем/);
  assert.match(describeUpdate({ state: "disabled" }, ru), /отключена/);
  assert.match(describeUpdate({ state: "up_to_date" }, ru), /последняя версия/);
  assert.match(describeUpdate({ state: "offline" }, ru), /Нет сети/);
  assert.match(describeUpdate({ state: "offline" }, en), /Offline/);
  assert.match(describeUpdate({ state: "error", message: "401" }, ru), /401/);
  assert.match(describeUpdate({ state: "error", message: "401" }, en), /401/);
});

test("an available update names the new version", () => {
  const status = { state: "update_available", version: "v0.2.0", url: "https://example.test/r", installer: true };
  assert.match(describeUpdate(status, ru), /v0\.2\.0/);
  assert.match(describeUpdate(status, en), /v0\.2\.0/);
});

test("install is offered only for an update with an installer asset", () => {
  const withInstaller = { state: "update_available", version: "v0.2.0", url: "https://example.test/setup.exe", installer: true };
  const pageOnly = { state: "update_available", version: "v0.2.0", url: "https://example.test/r", installer: false };
  assert.equal(canInstall(withInstaller), true);
  assert.equal(canInstall(pageOnly), false);
  assert.equal(canInstall({ state: "up_to_date" }), false);
  assert.equal(canInstall(null), false);
});

test("the release page is reachable whenever an update is offered", () => {
  const pageOnly = { state: "update_available", version: "v0.2.0", url: "https://example.test/r", installer: false };
  assert.equal(canOpenRelease(pageOnly), true);
  assert.equal(canOpenRelease({ state: "up_to_date" }), false);
  assert.equal(canOpenRelease(null), false);
});
