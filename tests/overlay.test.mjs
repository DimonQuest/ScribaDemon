import {test} from 'node:test';
import assert from 'node:assert/strict';
import {overlayView} from '../src/overlay.ts';

test('keyboard mode hides the idle control but shows capture and processing',()=>{
  assert.equal(overlayView("keys",{phase:"off",level:0}),"hidden");
  assert.equal(overlayView("caret",{phase:"off",level:0}),"button");
  assert.equal(overlayView("pin",{phase:"off",level:0}),"button");
  assert.equal(overlayView("keys",{phase:"recording",level:.5}),"panel");
  assert.equal(overlayView("keys",{phase:"processing",level:0}),"panel");
  assert.equal(overlayView("keys",{phase:"off",level:0,text:"hello"}),"panel");
// An inserted result clears the overlay so the next dictation can start at once.
assert.equal(overlayView("caret",{phase:"off",level:0,text:"hello",receipt:"inserted"}),"button");
assert.equal(overlayView("pin",{phase:"off",level:0,text:"hello",receipt:"inserted"}),"button");
assert.equal(overlayView("keys",{phase:"off",level:0,text:"hello",receipt:"inserted"}),"hidden");
});
