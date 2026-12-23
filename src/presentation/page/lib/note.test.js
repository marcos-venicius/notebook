import assert from "node:assert/strict";
import { test } from "node:test";

import { nodesIn, treeOf } from "./note.js";
import { note } from "./support.test.js";

test("the text is read once", () => {
  const state = note("**a**|");
  assert.equal(treeOf(state, 5), treeOf(state, 5));
});

test("nodes that touch a stretch", () => {
  const state = note("**a** *b* **c**|");
  const at = (from, to) => nodesIn(state, "StrongEmphasis", from, to).map((node) => node.from);
  assert.deepEqual(at(0, 15), [0, 10]);
  assert.deepEqual(at(5, 9), [0]);
  assert.deepEqual(at(6, 9), []);
});
