import assert from "node:assert/strict";
import { test } from "node:test";

import { FORMATS, KEYS } from "./keys.js";
import { after } from "./support.test.js";

test("what each key does", () => {
  const cases = {
    Tab: ["- a\n- b|", "- a\n  - b|"],
    "Shift-Tab": ["- a\n  - b|", "- a\n- b|"],
    Enter: ["- a\n- |", "- a\n\n|"],
  };
  assert.deepEqual(
    KEYS.map(({ key }) => key),
    Object.keys(cases),
  );
  for (const { key, change } of KEYS) {
    assert.equal(after(cases[key][0], change), cases[key][1], key);
  }
  const enter = KEYS.find(({ key }) => key === "Enter");
  assert.equal(after("> a\n> |", enter.change), "> a\n\n|");
});

test("only Enter goes on to type when it means nothing here", () => {
  assert.deepEqual(
    KEYS.filter(({ pass }) => pass).map(({ key }) => key),
    ["Enter"],
  );
});

test("what each format does", () => {
  const cases = {
    bold: "**|a|**",
    italic: "*|a|*",
    underline: "<u>|a|</u>",
    link: "[a](|)",
  };
  assert.deepEqual(Object.keys(FORMATS), Object.keys(cases));
  for (const [id, change] of Object.entries(FORMATS)) {
    assert.equal(after("|a|", change), cases[id], id);
  }
});
