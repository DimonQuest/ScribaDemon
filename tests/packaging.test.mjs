import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const conf = JSON.parse(readFileSync(join(root, "src-tauri", "tauri.conf.json"), "utf8"));
const workflow = readFileSync(join(root, ".github", "workflows", "windows.yml"), "utf8");

test("the Windows bundle produces an NSIS installer for current users", () => {
  assert.equal(conf.bundle.active, true);
  assert.deepEqual(conf.bundle.targets, ["nsis"]);
  assert.equal(conf.bundle.windows?.nsis?.installMode, "currentUser");
});

test("the bundle ships no models, resources or signing-dependent updater artifacts", () => {
  assert.equal(conf.bundle.resources, undefined);
  assert.notEqual(conf.bundle.createUpdaterArtifacts, true);
  const serialized = JSON.stringify(conf.bundle).toLowerCase();
  assert.ok(!serialized.includes("vosk"), "model weights must stay out of the bundle");
  assert.ok(!serialized.includes("opus"), "translation model weights must stay out of the bundle");
  assert.ok(!serialized.includes("api_key") && !serialized.includes("secret"), "no secrets in the bundle");
});

test("the bundle does not change the stable per-user data location", () => {
  assert.equal(conf.identifier, "io.github.dimonquest.scribademon");
});

test("CI builds the installer and a portable archive from the locked build", () => {
  assert.match(workflow, /npm run tauri -- build --bundles nsis -- --locked/);
  assert.match(workflow, /Compress-Archive/);
  assert.match(workflow, /ScribaDemon-installer-x64/);
  assert.match(workflow, /ScribaDemon-portable-x64/);
  assert.match(workflow, /git diff --exit-code -- package-lock\.json src-tauri\/Cargo\.lock/);
});
