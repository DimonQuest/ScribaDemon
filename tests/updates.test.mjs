import { test } from "node:test";
import assert from "node:assert/strict";
import { describeUpdate, canInstall, canOpenRelease, updateErrorText } from "../src/updates.ts";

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
  assert.match(describeUpdate({ state: "error", code: "unauthorized" }, ru), /токен/);
  assert.match(describeUpdate({ state: "error", code: "unauthorized" }, en), /token/);
  assert.match(describeUpdate({ state: "error", code: "http", status: 500 }, ru), /HTTP 500/);
  assert.match(describeUpdate({ state: "error", code: "http", status: 500 }, en), /HTTP 500/);
  assert.match(describeUpdate({ state: "error", code: "mystery" }, ru), /неизвестная ошибка/);
});

test("error codes are localized; Russian never falls back to English prose", () => {
  const ruOnly = (r) => r;
  const englishWords = /\b(the|this|installation|server|response|failed|could|not|requires|confirmation|token|address|invalid|unknown|error)\b/i;
  for (const code of [
    "unauthorized", "not_found", "http", "offline", "response_too_large", "invalid_url",
    "invalid_response", "invalid_encoding", "unsupported_release", "confirmation_required",
    "untrusted_installer", "not_installer", "insecure_url", "io", "shell", "internal", "desktop_only"
  ]) {
    const message = updateErrorText(code, ruOnly);
    assert.ok(message.length > 0);
    assert.match(message, /[А-Яа-яЁё]/, `message for ${code} must be Russian`);
    assert.doesNotMatch(message, englishWords, `message for ${code} must not leak English prose`);
  }
  assert.equal(updateErrorText("unauthorized", en), "the server rejected the request — a private repository needs a read-only token");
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
