import { test } from "node:test";
import assert from "node:assert/strict";
import { placeDrafts } from "../src/placeDraftState.ts";

function setup(initial = {}) {
  const drafts = new Map();
  let next = 0;
  for (const [place, text] of Object.entries(initial)) {
    drafts.set(place, { id: ++next, title: `${place} window`, text, place, version: 0 });
  }
  const calls = { save: [], remove: [], insert: [], prepare: [] };
  let focused = null;
  let receipt = "inserted";
  let failSave = false;
  const api = {
    focused: async () => focused,
    get: async place => {
      const row = drafts.get(place);
      return row ? { ...row } : null;
    },
    save: async (place, title, text, expectedVersion) => {
      if (failSave) throw "disk";
      calls.save.push([place, title, text, expectedVersion]);
      const existing = drafts.get(place);
      if (!existing) throw "deleted";
      if ((existing.version ?? 0) !== expectedVersion) throw "conflict";
      const row = { ...existing, title, text, version: (existing.version ?? 0) + 1 };
      drafts.set(place, row);
      return row.id;
    },
    remove: async place => {
      calls.remove.push(place);
      drafts.delete(place);
    },
    insert: async (place, text, confirm) => {
      calls.insert.push([place, text, confirm]);
      return receipt;
    },
    prepare: async place => {
      calls.prepare.push(place);
      return true;
    },
    list: async () => [...drafts.values()].map(row => ({ ...row }))
  };
  return {
    api,
    drafts,
    calls,
    focus: place => { focused = place; },
    reply: value => { receipt = value; },
    failSave: value => { failSave = value; }
  };
}

test("returning to a place restores its editable draft without starting the microphone", async () => {
  const io = setup({ telegram: "привет" });
  const controller = placeDrafts(io.api);
  io.focus("telegram");
  await controller.sync();
  const state = controller.state();
  assert.equal(state.place, "telegram");
  assert.equal(state.draft.text, "привет");
  assert.equal(state.ambiguous, false);
  assert.deepEqual(io.calls.prepare, ["telegram"]);
  assert.deepEqual(io.calls.insert, []);
  assert.deepEqual(io.calls.save, []);
});

test("Telegram, browser and Telegram again keep separate texts", async () => {
  const io = setup({ telegram: "первая фраза", browser: "вторая фраза" });
  const controller = placeDrafts(io.api);
  io.focus("telegram");
  await controller.sync();
  assert.equal(controller.state().draft.text, "первая фраза");
  io.focus("browser");
  await controller.sync();
  assert.equal(controller.state().place, "browser");
  assert.equal(controller.state().draft.text, "вторая фраза");
  io.focus("telegram");
  await controller.sync();
  assert.equal(controller.state().draft.text, "первая фраза");
  assert.equal(io.drafts.get("browser").text, "вторая фраза");
});

test("pending edits are saved before switching away and before inserting", async () => {
  const io = setup({ telegram: "привет", browser: "hello" });
  const controller = placeDrafts(io.api);
  io.focus("telegram");
  await controller.sync();
  controller.edit("привет, правка");
  assert.equal(controller.state().dirty, true);
  io.focus("browser");
  await controller.sync();
  assert.deepEqual(io.calls.save, [["telegram", "telegram window", "привет, правка", 0]]);
  assert.equal(controller.state().place, "browser");
  assert.equal(io.drafts.get("telegram").text, "привет, правка");
  controller.edit("hello, edit");
  io.reply("manual");
  await controller.insert();
  assert.deepEqual(io.calls.save.at(-1), ["browser", "browser window", "hello, edit", 0]);
  assert.deepEqual(io.calls.insert, [["browser", "hello, edit", false]]);
});

test("edits survive ambiguity and a newer revision conflicts instead of being overwritten", async () => {
  const io = setup({ telegram: "исходный" });
  const controller = placeDrafts(io.api);
  io.focus("telegram");
  await controller.sync();
  controller.edit("моя правка");
  io.focus(null);
  await controller.sync();
  assert.equal(controller.state().ambiguous, true);
  assert.equal(controller.state().draft.text, "моя правка");
  io.focus("telegram");
  await controller.sync();
  assert.equal(controller.state().ambiguous, false);
  assert.equal(controller.state().draft.text, "моя правка");
  // A late fragment appended a newer revision. Refreshing must not replace
  // the local edit or overwrite the stored revision; it exposes a conflict.
  io.drafts.set("telegram", {
    ...io.drafts.get("telegram"),
    text: "поздний результат",
    version: (io.drafts.get("telegram").version ?? 0) + 1
  });
  await controller.refresh();
  assert.equal(controller.state().draft.text, "моя правка");
  assert.equal(controller.state().status, "conflict");
  assert.equal(controller.state().conflict, "stale");
  assert.equal(controller.state().dirty, true);
  assert.equal(io.drafts.get("telegram").text, "поздний результат");
  // Reload explicitly discards the local edit in favour of the latest row.
  await controller.reload();
  assert.equal(controller.state().draft.text, "поздний результат");
  assert.equal(controller.state().status, "idle");
  assert.equal(controller.state().dirty, false);
  assert.equal(controller.state().conflict, undefined);
});

test("a draft deleted elsewhere stays deleted and cannot be recreated by an autosave", async () => {
  const io = setup({ telegram: "исходный" });
  const controller = placeDrafts(io.api);
  io.focus("telegram");
  await controller.sync();
  controller.edit("правка");
  io.drafts.delete("telegram");
  await controller.save();
  assert.equal(controller.state().status, "conflict");
  assert.equal(controller.state().conflict, "deleted");
  assert.equal(controller.state().draft.text, "правка");
  assert.equal(io.drafts.has("telegram"), false);
  // Inserting must not proceed after the failed save.
  await controller.insert();
  assert.deepEqual(io.calls.insert, []);
  await controller.reload();
  assert.equal(controller.state().draft, undefined);
  assert.equal(controller.state().dirty, false);
  assert.equal(io.drafts.has("telegram"), false);
});

test("an unknown place offers only manual choices and never inserts automatically", async () => {
  const io = setup({ telegram: "привет", browser: "hello" });
  io.drafts.set("manual", { id: 99, title: "manual", text: "ручной", place: null });
  const controller = placeDrafts(io.api);
  io.focus(null);
  await controller.sync();
  assert.equal(controller.state().ambiguous, true);
  assert.equal(controller.state().draft, undefined);
  await controller.loadChoices();
  assert.deepEqual(controller.state().choices.map(row => row.place), ["telegram", "browser"]);
  assert.deepEqual(io.calls.insert, []);
  assert.deepEqual(io.calls.prepare, []);
  controller.choose(controller.state().choices[0]);
  assert.equal(controller.state().place, "telegram");
  assert.equal(controller.state().draft.text, "привет");
  assert.equal(controller.state().ambiguous, true);
  assert.deepEqual(io.calls.insert, []);
  io.reply("manual");
  await controller.insert();
  assert.deepEqual(io.calls.insert, [["telegram", "привет", false]]);
  assert.equal(controller.state().receipt, "manual");
  assert.ok(io.drafts.has("telegram"));
});

test("a known place with no draft shows nothing and stays off until an explicit start", async () => {
  const io = setup();
  const controller = placeDrafts(io.api);
  io.focus("browser");
  await controller.sync();
  assert.equal(controller.state().place, "browser");
  assert.equal(controller.state().draft, undefined);
  assert.deepEqual(io.calls.save, []);
  assert.deepEqual(io.calls.prepare, []);
});

test("deleting a draft clears it and returning to the place does not restore it", async () => {
  const io = setup({ telegram: "удалить меня" });
  const controller = placeDrafts(io.api);
  io.focus("telegram");
  await controller.sync();
  await controller.remove();
  assert.equal(controller.state().draft, undefined);
  assert.equal(controller.state().status, "removed");
  assert.deepEqual(io.calls.remove, ["telegram"]);
  io.focus(null);
  await controller.sync();
  io.focus("telegram");
  await controller.sync();
  assert.equal(controller.state().draft, undefined);
  assert.equal(controller.state().status, "idle");
});

test("successful insertion resolves the draft while manual, unknown and confirm keep it", async () => {
  const io = setup({ telegram: "привет" });
  const controller = placeDrafts(io.api);
  io.focus("telegram");
  await controller.sync();
  for (const reply of ["manual", "unknown", "confirm"]) {
    io.reply(reply);
    await controller.insert();
    assert.equal(controller.state().receipt, reply);
    assert.equal(controller.state().draft.text, "привет");
    assert.ok(io.drafts.has("telegram"));
  }
  io.reply("inserted");
  await controller.insert(true);
  assert.deepEqual(io.calls.insert.at(-1), ["telegram", "привет", true]);
  assert.equal(controller.state().draft, undefined);
  assert.equal(controller.state().receipt, "inserted");
  assert.equal(controller.state().status, "saved");
  assert.deepEqual(io.calls.remove, ["telegram"]);
});

test("a blank draft is never inserted and a failed save keeps the edit dirty", async () => {
  const io = setup({ telegram: "привет" });
  const controller = placeDrafts(io.api);
  io.focus("telegram");
  await controller.sync();
  controller.edit("   ");
  await controller.insert();
  assert.deepEqual(io.calls.insert, []);
  io.failSave(true);
  controller.edit("важно");
  await controller.save();
  assert.equal(controller.state().status, "error");
  assert.equal(controller.state().dirty, true);
  assert.equal(controller.state().draft.text, "важно");
});

test("two contexts in one window keep separate drafts and equal titles offer manual choice", async () => {
  const io = setup({ "place:tab-inbox": "письмо", "place:tab-sent": "ответ" });
  const controller = placeDrafts(io.api);
  io.focus("place:tab-inbox");
  await controller.sync();
  assert.equal(controller.state().draft.text, "письмо");
  io.focus("place:tab-sent");
  await controller.sync();
  assert.equal(controller.state().place, "place:tab-sent");
  assert.equal(controller.state().draft.text, "ответ");
  // The backend reports no place when two tabs show the same title.
  io.focus(null);
  await controller.sync();
  assert.equal(controller.state().ambiguous, true);
  await controller.loadChoices();
  assert.equal(controller.state().choices.length, 2);
  assert.deepEqual(io.calls.insert, []);
  controller.choose(controller.state().choices.find(row => row.place === "place:tab-inbox"));
  assert.equal(controller.state().place, "place:tab-inbox");
  assert.equal(controller.state().draft.text, "письмо");
  assert.equal(controller.state().ambiguous, true);
  assert.deepEqual(io.calls.insert, []);
});
