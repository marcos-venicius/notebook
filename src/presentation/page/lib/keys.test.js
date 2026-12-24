import assert from "node:assert/strict";
import { test } from "node:test";

import { FORMATS, KEYS } from "./keys.js";
import { after } from "./support.test.js";

test("what each key does", () => {
  const cases = {
    Tab: ["- a\n- b|", "- a\n  - b|"],
    "Shift-Tab": ["- a\n  - b|", "- a\n- b|"],
    Enter: ["- a\n- |", "- a\n\n|"],
    Backspace: ["```\n|\n```", "|"],
    Delete: ["```\na\n|\n```", "```\na\n|```"],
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
  // Inside a block of code, they are for the code.
  const inCode = {
    Tab: ["- ```\n  a|\n  ```", "- ```\n    a|\n  ```"],
    "Shift-Tab": ["```\n  a|\n```", "```\na|\n```"],
    Enter: ["- ```\n  a|\n  ```", "- ```\n  a\n  |\n  ```"],
  };
  for (const { key, change } of KEYS.filter((one) => inCode[one.key])) {
    assert.equal(after(inCode[key][0], change), inCode[key][1], key);
  }
});

test("only Enter goes on to type when it means nothing here", () => {
  assert.deepEqual(
    KEYS.filter(({ pass }) => pass).map(({ key }) => key),
    ["Enter", "Backspace", "Delete"],
  );
});

test("what each format does", () => {
  const cases = {
    bold: "**|a|**",
    italic: "*|a|*",
    underline: "<u>|a|</u>",
    link: "[a](|)",
    code: "`|a|`",
  };
  assert.deepEqual(Object.keys(FORMATS), Object.keys(cases));
  for (const [id, change] of Object.entries(FORMATS)) {
    assert.equal(after("|a|", change), cases[id], id);
  }
});
