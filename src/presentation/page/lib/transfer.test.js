import assert from "node:assert/strict";
import { test } from "node:test";
import { CHOICES, FIRST_CHOICE, outcome, sharedChoice } from "./transfer.js";

const t = (key, values) => (values ? `${key} ${JSON.stringify(values)}` : key);

test("each file has three choices, and starts with the one that loses nothing", () => {
  assert.deepEqual(CHOICES, ["replace", "both", "current"]);
  assert.equal(FIRST_CHOICE, "both");
});

test("a choice is of all the files only when they share it", () => {
  assert.equal(sharedChoice(["both", "both"]), "both");
  assert.equal(sharedChoice(["both", "replace"]), null);
  assert.equal(sharedChoice(["replace"]), "replace");
});

test("how it went", () => {
  const said = (reply) => outcome(t, reply);
  assert.deepEqual(said({ type: "exported", path: "~/a.zip" }), {
    title: "exported.title",
    text: 'exported.text {"path":"~/a.zip"}',
    buttons: [{ label: "taken.ok", action: null, primary: true }],
  });
  const cases = [
    [{ type: "not_exported", reason: "full" }, 'not_exported.text {"reason":"full"}'],
    [{ type: "not_imported", why: "failed", reason: "x" }, 'not_imported.failed {"reason":"x"}'],
    [{ type: "not_imported", why: "newer", reason: null }, 'not_imported.newer {"reason":null}'],
    [{ type: "imported", count: 0 }, "imported.0"],
    [{ type: "imported", count: 1 }, "imported.1"],
    [{ type: "imported", count: 2 }, 'imported.many {"count":2}'],
  ];
  for (const [reply, text] of cases) {
    assert.equal(said(reply).title, `${reply.type}.title`);
    assert.equal(said(reply).text, text);
  }
});
