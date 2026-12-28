import assert from "node:assert/strict";
import { test } from "node:test";

import { cleaned, sizeOf, unusedQuestion } from "./unused.js";

/** A translator that shows the key and what goes in it. */
const t = (key, values) => (values ? `${key} ${JSON.stringify(values)}` : key);

const ok = [{ label: "taken.ok", action: null, primary: true }];

test("sizes are in the units of files", () => {
  assert.equal(sizeOf(999, "en-US"), "999 byte");
  assert.equal(sizeOf(1000, "en-US"), "1 kB");
  assert.equal(sizeOf(1_540_000, "pt-BR"), "1,5 MB");
  assert.equal(sizeOf(2.5e12, "en-US"), "2,500 GB");
});

test("cleaning is asked about, when there is something to clean", () => {
  assert.deepEqual(unusedQuestion(t, { count: 0, size: 0 }, "en-US"), {
    title: "clean.title",
    text: "clean.none",
    buttons: ok,
  });
  assert.deepEqual(unusedQuestion(t, { count: 1, size: 2000 }, "en-US"), {
    title: "clean.title",
    text: 'clean.one {"count":1,"size":"2 kB"}',
    buttons: [
      { label: "close.cancel", action: null, primary: false },
      { label: "clean.clean", action: "clean", primary: true },
    ],
  });
  const many = unusedQuestion(t, { count: 2, size: 0 }, "en-US");
  assert.equal(many.text, 'clean.many {"count":2,"size":"0 byte"}');
});

test("how the cleaning went", () => {
  const said = (reply) => {
    const { title, text, buttons } = cleaned(t, reply);
    assert.deepEqual(buttons, ok);
    return [title, text];
  };
  assert.deepEqual(said({ type: "cleaned", count: 1 }), ["cleaned.title", "cleaned.one"]);
  assert.deepEqual(said({ type: "cleaned", count: 2 }), [
    "cleaned.title",
    'cleaned.many {"count":2}',
  ]);
  assert.deepEqual(said({ type: "not_cleaned", note: "a.md", reason: null }), [
    "not_cleaned.title",
    'not_cleaned.note {"note":"a.md"}',
  ]);
  assert.deepEqual(said({ type: "not_cleaned", note: null, reason: "no" }), [
    "not_cleaned.title",
    'not_cleaned.failed {"reason":"no"}',
  ]);
});
