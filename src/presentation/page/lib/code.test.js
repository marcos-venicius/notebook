import assert from "node:assert/strict";
import { test } from "node:test";

import {
  blockAt,
  breakCode,
  eraseCode,
  indentCode,
  isInBlock,
  lineUnder,
  outdentCode,
  skipsFence,
  typedCode,
} from "./code.js";
import { note, shown } from "./support.test.js";

/** Checks what `change` makes of each text; a key that does nothing leaves it as it was. */
function check(change, cases) {
  for (const [text, wanted] of cases) {
    const state = note(text);
    const spec = change(state);
    assert.equal(spec && shown(state.update(spec).state), wanted, JSON.stringify(text));
  }
}
const type = (text) => (state) => typedCode(state, state.selection.main.head, text);
const same = (...texts) => texts.map((text) => [text, text]);
const none = (...texts) => texts.map((text) => [text, null]);

test("what is a block of code", () => {
  const inside = (text) => {
    const state = note(text);
    return isInBlock(state, state.selection.main.head);
  };
  for (const text of ["```|", "```\n|\n```", "```\n```|", "> ```\n> |a", "a\n\n    b|"]) {
    assert.ok(inside(text), text);
  }
  for (const text of ["|", "`a|`", "```\n```\n|", "a|\n```\n```", "- a|"]) {
    assert.ok(!inside(text), text);
  }
  assert.equal(blockAt(note("```js x\n|"), 0).info, "js x");
  assert.equal(blockAt(note("```\n|"), 0).info, "");
});

test("the third backtick opens a block, closed below", () => {
  check(type("`"), [
    ["``|", "```|\n```"],
    ["a\n``|\nb", "a\n```|\n```\nb"],
    ["> ``|", "> ```|\n> ```"],
    ["- ``|", "- ```|\n  ```"],
    ["10. ``|", "10. ```|\n    ```"],
    ["2) ``|", "2) ```|\n   ```"],
    ["> - ``|", "> - ```|\n>   ```"],
    ...none("`|", "a``|", "``|a", "|``", "12``|", "-``|", "``a|"),
  ]);
  check(type("a"), none("``|"));
  assert.equal(type("`")(note("``|")).userEvent, "input.type");
});

test("typing the fence that closes a block goes over the one there", () => {
  check(type("`"), [
    ["```js\na\n``|\n```\nb", "```js\na\n```|\nb"],
    ["- ```\n  ``|\n  ```", "- ```\n  ```|"],
    ...none("```\n``|\na\n```", "```\n`|\n```", "```\n|``\n```", "```\n``|", "```\na``|\n```"),
  ]);
  check(type("a"), none("```\n``|\n```"));
  assert.equal(type("`")(note("```\n``|\n```")).userEvent, "input.type");
});

test("a backtick after the fence would break the block", () => {
  check(type("`"), [
    ...same("```|\n```", "```js|\n```", "```|a"),
    ...none("|```\n```", "```\na|\n```", "```\n|```"),
  ]);
  check(type("j"), none("```|\n```"));
});

test("a blank line gets the indentation that keeps it in the item", () => {
  check(type("a"), [
    ["- ```\n|\n  ```", "- ```\n  a|\n  ```"],
    ["- ```\n |\n  ```", "- ```\n  a|\n  ```"],
    ...none("- ```\n  |\n  ```", "```\n|\n```", "- ```\n  b|\n  ```", "- ```\n  b\n|  ```"),
    ...none("- ```\nb|", "  ```\na|\n  ```", "  ```\n|```"),
  ]);
  assert.equal(type("a")(note("- ```\n|\n  ```")).userEvent, "input.type");
});

test("Enter keeps the indentation", () => {
  check(breakCode, [
    ["```|\n```", "```\n|\n```"],
    ["```j|s\n```", "```j\n|s\n```"],
    ["```\n  a|b\n```", "```\n  a\n  |b\n```"],
    ["```\n\ta|\n```", "```\n\ta\n\t|\n```"],
    ["```\n | a\n```", "```\n \n | a\n```"],
    ["```\n  a|b\nc|d\n```", "```\n  a\n  |d\n```"],
    ["- ```|\n  ```", "- ```\n  |\n  ```"],
    ["- ```\n    a|\n  ```", "- ```\n    a\n    |\n  ```"],
    ["> 1. ```\n>    a|", "> 1. ```\n>    a\n>    |"],
    ["> ```\n> > a|", "> ```\n> > a\n> |"],
    ["```\na\n|```", "```\na\n\n|```"],
    ["```\na|", "```\na\n|"],
    ...none("a|", "|```\n```", "``|`\n```", "```\n```|", "```\n`|``", "- ```\n|  a\n  ```"),
    ...none("    a|", "```\na|\n```\nb|", "a|\n```\nb|\n```"),
  ]);
  assert.equal(breakCode(note("```|")).userEvent, "input.type");
});

test("Tab and Shift+Tab move the code two spaces", () => {
  check(indentCode, [
    ["```\na|b\n```", "```\n  a|b\n```"],
    ["```\n|\n```", "```\n  |\n```"],
    ["```\n|a\n\n b|\nc\n```", "```\n  |a\n\n   b|\nc\n```"],
    ["- ```\n  a|\n  ```", "- ```\n    a|\n  ```"],
    ["> ```\n> a|", "> ```\n>   a|"],
    ["```\na|\nb|\n```", "```\n  a|\n  b|\n```"],
    ["|```\na\n```|", "|```\n  a\n```|"],
    ...same("```|\n```", "```\na\n```|", "```\na\n|```"),
    ...none("- a|", "|a\n```\nb|\n```", "```\n|a\n```\nb|"),
  ]);
  check(outdentCode, [
    ["```\n   a|\n```", "```\n a|\n```"],
    ["```\n a|\n```", "```\na|\n```"],
    [">```\n>   a|", ">```\n> a|"],
    ["- - > ```\n    >   a|", "- - > ```\n    > a|"],
    ["```\n\t\ta|\n```", "```\n\ta|\n```"],
    ["```\n|  a\nb\n    c|\n```", "```\n|a\nb\n  c|\n```"],
    ["- ```\n    a|\n  ```", "- ```\n  a|\n  ```"],
    ...same("```\na  |\n```", "- ```\n  a|\n  ```"),
    ...none("- a|"),
  ]);
  assert.equal(indentCode(note("```\na|\n```")).userEvent, "input.indent");
});

const back = (state) => eraseCode(state, false);
const ahead = (state) => eraseCode(state, true);

test("Backspace never breaks a block", () => {
  check(back, [
    // With no code, the block goes.
    ["```|\n```", "|"],
    ["```js|\n```", null],
    ["a\n```\n|\n```\nb", "a\n|\nb"],
    ["```\n|```", "|"],
    ["```|\n  \n```", "|"],
    ["- ```\n|b", "- ```|\nb"],
    ["```\n|", "|"],
    ["- ```|\n  ```", "- |"],
    // The fences go, and the code stays.
    ["```|js\na\n```\nb", "|js\na\nb"],
    ["``|`\na\n```", "|\na"],
    ["```|\na", "|\na"],
    // Lines join only when that leaves the fences alone.
    ["```\na\n|b\n```", "```\na|b\n```"],
    ["```\n|\na\n```", "```|\na\n```"],
    ["```\na\n\n|```", "```\na\n|```"],
    ["- ```\n  a\n  |b\n  ```", "- ```\n  a|b\n  ```"],
    ["- ```\n  a\n|  b\n  ```", "- ```\n  a|b\n  ```"],
    ["```\n|a\n```", "```\n|a\n```"],
    ["```\na\n|```", "```\na|\n```"],
    ["```\na\n```|", "```\na|\n```"],
    ["```\na\n\n``|`", "```\na\n|\n```"],
    ["```\na\n```\n|b", "```\na|\n```\nb"],
    ["```\n|\n\n```", "```|\n\n```"],
    ...none("```\nab|\n```", "```\na\n```\n|", "```\na\n```\nb|", "a\n|b", "|a", "|```\n```"),
    ...none("```\n|a|\n```", "```\na\n```\n|  ", "\n|b"),
  ]);
  assert.equal(back(note("```\na\n|b\n```")).userEvent, "delete");
  assert.equal(back(note("```|\n```")).userEvent, "delete");
  assert.equal(back(note("```|\na\n```")).userEvent, "delete");
  assert.equal(back(note("```\na\n```|")).userEvent, "select");
  assert.equal(back(note("```\na\n```\n|b")).userEvent, "select");
});

test("Delete never breaks a block", () => {
  check(ahead, [
    ["```|\n```", "|"],
    ["```js|\n\n```", "|"],
    ["```|\n", "|"],
    ["```\na|\nb\n```", "```\na|b\n```"],
    ["- ```\n  a|\n  b\n  ```", "- ```\n  a|b\n  ```"],
    ["```|\n\na\n```", "```|\na\n```"],
    ["```\na\n|\n```", "```\na\n|```"],
    ["- ```\n  a\n  |\n  ```", "- ```\n  a\n  |```"],
    ...same("```|\na\n```", "```\na|\n```", "|```\na\n```", "``|`\na\n```", "```\na\n`|``"),
    ...same("```\na\n```|\nb", "a|\n```", "a|\n```\nb\n```", "a|\n- ```\n  b\n  ```"),
    ...none("```|js\n```", "```\n|a\n```", "```\na\n```|", "```\na\n```|\n \nb", "|\n```\na\n```"),
    ...none("a|\nb", "a|", "|a\n```\n```", "- |```\n  ```".replace("- |", "-| "), "```\n|a|\n```"),
  ]);
});

test("the caret goes over the fence that closes a block", () => {
  const skips = (text, pos) => skipsFence(note(text), pos);
  assert.ok(skips("```\na|\n```", 7));
  assert.ok(skips("```\na\n```\n|b", 6));
  assert.ok(!skips("```\na\n`|``", 6), "it is there already");
  assert.ok(!skips("```\na|\n```", 0));
  assert.ok(!skips("|```\na\n```", 4));
  assert.ok(!skips("a|\nb", 2));
  assert.ok(!skips("```\na|\nb", 6), "nothing closes it");
});

test("down from a block that ends the note makes a line under it", () => {
  const under = (text, pos) => (state) => lineUnder(state, pos ?? state.doc.length) ?? text;
  const make = (text, pos) => {
    const state = note(text);
    const spec = under(null, pos)(state);
    return spec && shown(state.update(spec).state);
  };
  assert.equal(make("```\na|\n```"), "```\na\n```\n|");
  assert.equal(lineUnder(note("```\na|\n```"), 9).userEvent, "input");
  assert.equal(make("```\na|\n```\n"), null);
  assert.equal(make("```\na|\n```\nb", 8), null);
  assert.equal(make("```\na|"), null);
  assert.equal(make("a|"), null);
});
