import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const version = JSON.parse(readFileSync(join(root, "package.json"), "utf8")).version;
const html = readFileSync(join(root, "site", "index.html"), "utf8");
const sitemap = readFileSync(join(root, "site", "sitemap.xml"), "utf8");

test("the landing page advertises the current release version", () => {
  assert.match(html, new RegExp(`"softwareVersion":\\s*"${version.replaceAll(".", "\\.")}"`));
  assert.match(html, new RegExp(`badge"><span class="dot"></span> v${version.replaceAll(".", "\\.")}`));
  assert.match(html, new RegExp(`Скачайте ScribaDemon ${version.replaceAll(".", "\\.")}`));
  assert.match(html, new RegExp(`Download ScribaDemon ${version.replaceAll(".", "\\.")}`));
  assert.ok(!html.includes(`releases/download/v1.0.0/ScribaDemon_1.0.0`), "no stale 1.0.0 installer links");
});

test("the landing page download links point at the release assets", () => {
  const installer = `https://github.com/DimonQuest/ScribaDemon/releases/download/v${version}/ScribaDemon_${version}_x64-setup.exe`;
  assert.ok(html.includes(installer), `installer link ${installer} must be present`);
  assert.ok(
    html.includes("https://github.com/DimonQuest/ScribaDemon/releases/latest/download/ScribaDemon-portable-x64.zip"),
    "portable link should use the stable latest/download path"
  );
});

test("the landing page has the SEO essentials", () => {
  assert.match(html, /<link rel="canonical" href="https:\/\/dimonquest\.github\.io\/ScribaDemon\/">/);
  assert.match(html, /<meta property="og:image" content="https:\/\/dimonquest\.github\.io\/ScribaDemon\/assets\/og\.png">/);
  assert.match(html, /<script type="application\/ld\+json">/);
  assert.match(sitemap, /<loc>https:\/\/dimonquest\.github\.io\/ScribaDemon\/<\/loc>/);
  assert.ok(html.includes('rel="sitemap"'));
});
