import assert from "node:assert/strict";
import { test } from "node:test";

import { FORMATS, KEYS } from "./keys.js";
import { after } from "./support.test.js";

test("what each key does", () => {
  const cases = {
    "Mod-b": ["|a|", "**|a|**"],
    "Mod-i": ["|a|", "*|a|*"],
    "Alt-u": ["|a|", "<u>|a|</u>"],
    "Mod-k": ["|a|", "[a](|)"],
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

test("the formats are the keys that work in a table's cell", () => {
  assert.deepEqual(
    FORMATS.map(({ key }) => key),
    ["Mod-b", "Mod-i", "Alt-u", "Mod-k"],
  );
});
