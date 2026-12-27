import { test } from "node:test";
import assert from "node:assert/strict";
import { hotkeyAction, loadShortcut } from "../src/shortcuts.ts";

test("push-to-talk release cannot end an unrelated recording", () => {
  assert.equal(hotkeyAction("stop", "recording", false), null);
  assert.equal(hotkeyAction("stop", "recording", true), "stop");
  assert.equal(hotkeyAction("stop", "opening", true), "cancel");
  assert.equal(hotkeyAction("toggle", "recording", false), "stop");
  assert.equal(hotkeyAction("cancel", "processing", false), "cancel");
});

test("preferences remember opt-out and never activate an invalid binding", () => {
  assert.deepEqual(loadShortcut(null), { shortcut: "right", hold: false });
  assert.deepEqual(loadShortcut('{"shortcut":"off","hold":false}'), {shortcut: "off", hold: false});
  assert.deepEqual(loadShortcut('{"shortcut":"Alt+F8","hold":true}'), {shortcut: "Alt+F8", hold: true});
  for (const invalid of ["Ctrl+C","Ctrl+V","Win+H","Ctrl+Alt+F8"]) {
    assert.equal(loadShortcut(JSON.stringify({shortcut:invalid})).shortcut, "off");
  }
});
