import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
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

test("the bundle ships the Vosk runtime and the small RU/EN models, never the translation models or secrets", () => {
  assert.deepEqual(conf.bundle.resources, { "resources/vosk": "vosk", "resources/models": "models" });
  assert.notEqual(conf.bundle.createUpdaterArtifacts, true);
  const serialized = JSON.stringify(conf.bundle).toLowerCase();
  assert.ok(!serialized.includes("opus"), "translation model weights must stay out of the bundle");
  assert.ok(!serialized.includes("giga"), "the large Balanced model must stay out of the bundle");
  assert.ok(!serialized.includes("api_key") && !serialized.includes("secret"), "no secrets in the bundle");
  const runtimeFiles = readdirSync(join(root, "src-tauri", "resources", "vosk"));
  assert.ok(runtimeFiles.length >= 4 && runtimeFiles.every(file => file.endsWith(".dll")));
  assert.ok(runtimeFiles.includes("libvosk.dll"));
  for (const name of ["vosk-model-small-ru-0.22", "vosk-model-small-en-us-0.15"]) {
    assert.ok(existsSync(join(root, "src-tauri", "resources", "models", name, "am", "final.mdl")), `${name} must be bundled`);
    assert.ok(existsSync(join(root, "src-tauri", "resources", "models", name, "conf", "model.conf")), `${name} config must be bundled`);
  }
});

test("the bundle does not change the stable per-user data location", () => {
  assert.equal(conf.identifier, "io.github.dimonquest.scribademon");
});

test("CI builds the installer and a portable archive from the locked build", () => {
  assert.match(workflow, /npm run tauri -- build --bundles nsis -- --locked/);
  assert.match(workflow, /Compress-Archive/);
  assert.match(workflow, /Copy-Item -Recurse src-tauri\/resources\/vosk portable\/vosk/);
  assert.match(workflow, /Copy-Item -Recurse src-tauri\/resources\/models portable\/models/);
  assert.match(workflow, /ScribaDemon-installer-x64/);
  assert.match(workflow, /ScribaDemon-portable-x64/);
  assert.match(workflow, /git diff --exit-code -- package-lock\.json src-tauri\/Cargo\.lock/);
});

test("the release version is 1.0.0 across package, Cargo, lockfiles and UI fallback", () => {
  const pkg = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
  const lock = JSON.parse(readFileSync(join(root, "package-lock.json"), "utf8"));
  const cargo = readFileSync(join(root, "src-tauri", "Cargo.toml"), "utf8");
  const speech = readFileSync(join(root, "src-tauri", "speech", "Cargo.toml"), "utf8");
  const cargoLock = readFileSync(join(root, "src-tauri", "Cargo.lock"), "utf8").replaceAll("\r\n", "\n");
  const ui = readFileSync(join(root, "src", "main.tsx"), "utf8");
  const version = pkg.version;
  assert.equal(version, "1.0.0");
  assert.equal(conf.version, version);
  assert.equal(lock.version, version);
  assert.equal(lock.packages[""].version, version);
  assert.match(cargo, new RegExp(`^version = "${version.replaceAll(".", "\\.")}"$`, "m"));
  assert.match(speech, new RegExp(`^version = "${version.replaceAll(".", "\\.")}"$`, "m"));
  for (const name of ["scribademon", "scriba-speech"]) {
    assert.match(cargoLock, new RegExp(`name = "${name}"\\nversion = "${version.replaceAll(".", "\\.")}"`));
  }
  assert.match(ui, new RegExp(`useState\\("${version.replaceAll(".", "\\.")}"\\)`));
});
