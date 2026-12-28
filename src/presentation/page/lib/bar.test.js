import assert from "node:assert/strict";
import { test } from "node:test";
import { barOf, isFrozen } from "./bar.js";

const t = (key) => key;

test("nothing to say", () => {
  assert.equal(barOf(t, { notice: null, modified: true }), null);
});

test("a note that changed on disk can be reloaded", () => {
  assert.deepEqual(barOf(t, { notice: "changed", modified: false }), {
    text: "bar.changed",
    buttons: [{ action: "reload", label: "bar.reload" }],
    close: "keep",
  });
});

test("with unsaved changes, the bar has no way out but an answer", () => {
  assert.deepEqual(barOf(t, { notice: "changed", modified: true }), {
    text: "bar.changed_modified",
    buttons: [
      { action: "reload", label: "bar.reload_discard" },
      { action: "keep", label: "bar.keep" },
    ],
    close: null,
  });
});

test("a file that is gone", () => {
  assert.deepEqual(barOf(t, { notice: "gone", modified: true }), {
    text: "bar.gone",
    buttons: [],
    close: "keep",
  });
});

test("a note that changed on another computer is only reloaded", () => {
  for (const modified of [false, true]) {
    assert.deepEqual(barOf(t, { notice: "elsewhere", modified }), {
      text: "bar.elsewhere",
      buttons: [{ action: "take", label: "bar.reload" }],
      close: null,
    });
    const coming = { text: "bar.coming", buttons: [], close: null };
    assert.deepEqual(barOf(t, { notice: "coming", modified }), coming);
  }
  const frozen = [null, "changed", "gone", "elsewhere", "coming"].filter((notice) =>
    isFrozen({ notice }),
  );
  assert.deepEqual(frozen, ["elsewhere", "coming"]);
});

test("what failed comes first", () => {
  assert.deepEqual(barOf(t, { notice: "changed", modified: true }, "It failed"), {
    text: "It failed",
    buttons: [],
    close: "forget",
  });
});
