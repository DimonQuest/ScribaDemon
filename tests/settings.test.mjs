import { test } from "node:test";
import assert from "node:assert/strict";
import { changeSetting } from "../src/settings.ts";

test("failed Windows registration leaves autostart off and reports the error", async () => {
  const result = await changeSetting(false, async () => {
    throw new Error("Access denied");
  });
  assert.equal(result.value, false);
  assert.match(result.error, /Access denied/);
});
