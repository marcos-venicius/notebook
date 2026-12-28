import assert from "node:assert/strict";
import { test } from "node:test";
import { syncView } from "./sync.js";

const sync = (state, more = {}) =>
  syncView({ state, email: null, kept: true, problem: null, reason: null, ...more });

test("each state says what it is and what can be done", () => {
  const actions = (state) => sync(state).buttons.map(({ key, type }) => [key, type]);
  assert.deepEqual(actions("off"), [["sync.connect", "connect"]]);
  assert.deepEqual(actions("waiting"), [["close.cancel", "cancel_connect"]]);
  assert.deepEqual(actions("on"), [["sync.disconnect", "disconnect"]]);
  assert.deepEqual(actions("again"), [
    ["sync.sign_in", "connect"],
    ["sync.disconnect", "disconnect"],
  ]);
});

test("it names the account", () => {
  const { text, note, isProblem } = sync("on", { email: "ana@example.com" });
  assert.deepEqual(text, { key: "sync.on", values: { email: "ana@example.com" } });
  assert.equal(note, null);
  assert.equal(isProblem, false);
});

test("it says when the sign-in will not hold", () => {
  const { note, isProblem } = sync("on", { kept: false });
  assert.deepEqual(note, { key: "sync.not_kept", values: {} });
  assert.equal(isProblem, false);
});

test("a problem comes before anything else", () => {
  const { note, isProblem } = sync("off", { kept: false, problem: "failed", reason: "why" });
  assert.deepEqual(note, { key: "sync.failed", values: { reason: "why" } });
  assert.equal(isProblem, true);
});
