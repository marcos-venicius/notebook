import assert from "node:assert/strict";
import { test } from "node:test";
import { frozen, isRefused, setFrozen } from "./frozen.js";
import { note } from "./support.test.js";

const insert = { changes: { from: 0, insert: "x" } };

test("a frozen note takes no change", () => {
  const free = note("a|", frozen);
  assert.equal(free.readOnly, false);
  assert.equal(isRefused(free.update(insert)), false);
  const held = free.update({ effects: setFrozen.of(true) }).state;
  assert.equal(held.readOnly, true);
  assert.equal(isRefused(held.update(insert)), true);
  assert.equal(isRefused(held.update({ selection: { anchor: 0 } })), false);
  // It stays so through what does not say otherwise.
  assert.equal(held.update({ selection: { anchor: 0 } }).state.readOnly, true);
});

test("it is free again with the text that takes its place", () => {
  const held = note("a|", frozen).update({ effects: setFrozen.of(true) }).state;
  const comes = held.update({ ...insert, effects: setFrozen.of(false) });
  assert.equal(isRefused(comes), false);
  assert.equal(comes.state.readOnly, false);
});
