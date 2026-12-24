import assert from "node:assert/strict";
import { test } from "node:test";

import { EditorState } from "../vendor/codemirror.js";
import { cellLanguage, codeOf, nodesIn, treeOf } from "./note.js";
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
