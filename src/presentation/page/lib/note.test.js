import assert from "node:assert/strict";
import { test } from "node:test";

import { EditorState } from "../vendor/codemirror.js";
import { cellLanguage, nodesIn, treeOf } from "./note.js";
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

test("a table's cell has no blocks", () => {
  const blocks = ["# a", "---", "- a", "1. a", "> a", "    a", "```", "<div>", "[a]: b"];
  for (const doc of blocks) {
    const state = EditorState.create({ doc, extensions: [cellLanguage] });
    const names = [];
    for (let node = treeOf(state, doc.length).topNode.firstChild; node; node = node.nextSibling) {
      names.push(node.name);
    }
    assert.deepEqual(names, ["Paragraph"], doc);
  }
});
