import assert from "node:assert/strict";
import { test } from "node:test";
import { StateEffect } from "../vendor/codemirror.js";
import { isNormal, normal, setNormal } from "./mode.js";
import { note } from "./support.test.js";

test("a note goes to NORMAL and leaves it", () => {
  const other = StateEffect.define();
  let state = note("a|", normal);
  const send = (...effects) => {
    state = state.update({ effects }).state;
    return isNormal(state);
  };
  assert.equal(state.field(normal), false);
  assert.equal(isNormal(state), false);
  assert.equal(send(setNormal.of(true)), true);
  assert.equal(send(), true);
  assert.equal(send(other.of(false)), true);
  assert.equal(send(setNormal.of(false)), false);
  assert.equal(isNormal(note("a|")), false, "what has no modes");
});
