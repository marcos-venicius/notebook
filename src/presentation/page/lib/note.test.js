import assert from "node:assert/strict";
import { test } from "node:test";

import { EditorState } from "../vendor/codemirror.js";
import { cellLanguage, codeOf, nodesIn, readBlocks, treeOf } from "./note.js";
import { note, readingClock } from "./support.test.js";

test("the text is read once", () => {
  const state = note("**a**|");
  assert.equal(treeOf(state, 5), treeOf(state, 5));
});

test("a block is read whole, and not much after it", (t) => {
  const stopAfter = readingClock(t);
  const list = "- a\n\n  - b\n\n    c\n- d";
  for (const before of ["", "\n\n\n"]) {
    const doc = `${before}${list}\n\n${"text\n\n".repeat(200)}`;
    const at = before.length;
    for (let steps = 1; steps < 20; steps++) {
      stopAfter(steps);
      const state = note(`|${doc}`);
      readBlocks(state, at);
      const read = treeOf(state, at);
      assert.equal(read.topNode.firstChild.to, at + list.length);
      assert.ok(read.length < doc.length);
      readBlocks(state, doc.length);
      assert.equal(treeOf(state, at).length, doc.length);
    }
  }
});

test("a note of blank lines is read to its end", (t) => {
  readingClock(t)(1);
  const state = note(`|${"\n".repeat(50)}`);
  readBlocks(state, 0);
  assert.equal(treeOf(state, 0).length, 50);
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

test("inline code, with the spaces that are part of its marks", () => {
  const of = (doc) => {
    const state = note(`${doc}|`);
    const { from, innerFrom, innerTo, to } = codeOf(state, nodesIn(state, "InlineCode", 0, 0)[0]);
    return [from, innerFrom, innerTo, to];
  };
  assert.deepEqual(of("`a`"), [0, 1, 2, 3]);
  assert.deepEqual(of("`` `a ``"), [0, 3, 5, 8]);
  assert.deepEqual(of("` a `"), [0, 2, 3, 5]);
  assert.deepEqual(of("`x a `"), [0, 1, 5, 6]);
  assert.deepEqual(of("` a b`"), [0, 1, 5, 6]);
  assert.deepEqual(of("` a`"), [0, 1, 3, 4]);
  assert.deepEqual(of("`a `"), [0, 1, 3, 4]);
  assert.deepEqual(of("`   `"), [0, 1, 4, 5], "only spaces are the code itself");
  assert.deepEqual(of("` a\nb `"), [0, 2, 5, 7]);
});

test("what is in a block of code is no Markdown", () => {
  const state = note("```js\nf(`[a](b)`, /\\*/)\n```|");
  for (const name of ["Link", "Escape", "InlineCode", "Emphasis"]) {
    assert.deepEqual(nodesIn(state, name, 0, state.doc.length), [], name);
  }
});
