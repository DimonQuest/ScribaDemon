// Synchronises the landing page (site/) with the release version in
// package.json: the badge, the JSON-LD softwareVersion, the download links
// and the call-to-action heading. Run it after a version bump:
//   node tools/site-version.mjs
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const { version } = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
if (!/^\d+\.\d+\.\d+$/.test(version)) {
  throw new Error(`package.json version is not SemVer: ${version}`);
}
const page = join(root, "site", "index.html");
let html = readFileSync(page, "utf8");
const before = html;

html = html.replace(/("softwareVersion":\s*)"[^"]+"/, `$1"${version}"`);
html = html.replace(/(<p class="badge"><span class="dot"><\/span> )v\d+\.\d+\.\d+( · Windows)/, `$1v${version}$2`);
html = html.replace(
  /https:\/\/github\.com\/DimonQuest\/ScribaDemon\/releases\/download\/v\d+\.\d+\.\d+\/ScribaDemon_\d+\.\d+\.\d+_x64-setup\.exe/g,
  `https://github.com/DimonQuest/ScribaDemon/releases/download/v${version}/ScribaDemon_${version}_x64-setup.exe`
);
html = html.replace(
  /https:\/\/github\.com\/DimonQuest\/ScribaDemon\/releases\/download\/v\d+\.\d+\.\d+\/ScribaDemon-portable-x64\.zip/g,
  "https://github.com/DimonQuest/ScribaDemon/releases/latest/download/ScribaDemon-portable-x64.zip"
);
html = html.replace(/Скачайте ScribaDemon \d+\.\d+\.\d+/g, `Скачайте ScribaDemon ${version}`);
html = html.replace(/Download ScribaDemon \d+\.\d+\.\d+/g, `Download ScribaDemon ${version}`);
// Cache busters for the stylesheet and the script follow the version too.
html = html.replace(/styles\.css\?v=[^"]+/, `styles.css?v=${version}`);
html = html.replace(/main\.js\?v=[^"]+/, `main.js?v=${version}`);

if (html !== before) {
  writeFileSync(page, html, "utf8");
  console.log(`site/index.html updated for ${version}`);
} else {
  console.log(`site/index.html is already at ${version}`);
}
