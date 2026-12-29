import assert from "node:assert/strict";
import { test } from "node:test";
import { cloudView, syncView } from "./sync.js";

const sync = (state, more = {}) =>
  syncView({ state, email: null, kept: true, problem: null, reason: null, ...more });

test("each state says what it is and what can be done", () => {
  const actions = (state) => sync(state).buttons.map(({ key, type }) => [key, type]);
  assert.deepEqual(actions("off"), [["sync.connect", "connect"]]);
  assert.deepEqual(actions("waiting"), [["close.cancel", "cancel_connect"]]);
  assert.deepEqual(actions("asking"), [
    ["sync.accept", "accept"],
    ["close.cancel", "cancel_connect"],
  ]);
  assert.deepEqual(actions("on"), [["sync.disconnect", "disconnect"]]);
  assert.deepEqual(actions("again"), [
    ["sync.connect", "connect"],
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

const same = { state: "same", reason: null };

test("there is no cloud while everything is the same, or with no account", () => {
  assert.equal(cloudView("on", same), null);
  for (const state of ["off", "waiting", "asking"]) {
    assert.equal(cloudView(state, { state: "offline", reason: null }), null);
  }
});

test("the cloud says what is not in Drive and why", () => {
  assert.deepEqual(cloudView("on", { state: "sending", reason: null }), {
    key: "sync.cloud.sending",
    values: { reason: null },
    isProblem: false,
  });
  assert.deepEqual(cloudView("on", { state: "stopped", reason: "why" }), {
    key: "sync.cloud.stopped",
    values: { reason: "why" },
    isProblem: true,
  });
  assert.deepEqual(cloudView("again", same), {
    key: "sync.cloud.again",
    values: {},
    isProblem: true,
  });
});
