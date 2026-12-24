// The Markdown the editor understands (FR-02), and what the other modules
// ask of its syntax tree.

import {
  commonmarkLanguage,
  ensureSyntaxTree,
  Language,
  parseCode,
  Table,
  TaskList,
} from "../vendor/codemirror.js";
import { parserOf } from "./languages.js";

/**
 * CommonMark with task lists, tables so that they are not taken for text, and
 * the code of each block read in its own language.
 */
export const noteLanguage = new Language(
  commonmarkLanguage.data,
  commonmarkLanguage.parser.configure([Table, TaskList, parseCode({ codeParser: parserOf })]),
);

/** What can be in a table's cell: the same, on one line and with no blocks. */
export const cellLanguage = new Language(
  commonmarkLanguage.data,
  commonmarkLanguage.parser.configure({
    remove: [
      "LinkReference",
      "IndentedCode",
      "FencedCode",
      "Blockquote",
      "HorizontalRule",
      "BulletList",
      "OrderedList",
      "ATXHeading",
      "HTMLBlock",
    ],
  }),
);

/** How long an edit may wait for the text to be read up to where it is. */
const PATIENCE = 100;

/** The syntax tree of `state`, read at least up to `upto`. */
export function treeOf(state, upto) {
  return ensureSyntaxTree(state, upto, PATIENCE) ?? noteLanguage.parser.parse(state.sliceDoc());
}

/** Every node called `name` that touches `from` to `to`, outermost first. */
export function nodesIn(state, name, from, to) {
  const found = [];
  treeOf(state, to).iterate({
    from,
    to,
    enter(node) {
      if (node.name === name) {
        found.push(node.node);
      }
    },
  });
  return found;
}

/** The `<u>…</u>` pairs among the nodes that touch `from` to `to` (FR-05). */
export function underlinesIn(state, from, to) {
  const pairs = new Map();
  for (const tag of nodesIn(state, "HTMLTag", from, to)) {
    const pair = underlineOf(state, tag);
    if (pair) {
      pairs.set(pair.from, pair);
    }
  }
  return [...pairs.values()];
}

/** The pair `tag` opens or closes, among the marks of the same text. */
function underlineOf(state, tag) {
  const own = state.sliceDoc(tag.from, tag.to);
  const opens = own === "<u>";
  if (!opens && own !== "</u>") {
    return null;
  }
  const next = opens ? "nextSibling" : "prevSibling";
  let depth = 1;
  for (let node = tag[next]; node; node = node[next]) {
    const text = state.sliceDoc(node.from, node.to);
    if (text === own) {
      depth++;
    } else if (text === (opens ? "</u>" : "<u>")) {
      depth--;
    }
    if (depth === 0) {
      const [open, close] = opens ? [tag, node] : [node, tag];
      return { from: open.from, innerFrom: open.to, innerTo: close.from, to: close.to };
    }
  }
  return null;
}

/**
 * Where a stretch of inline code (FR-61) is, with and without its marks. A
 * space at each end, which keeps a backtick in the code apart from the mark,
 * goes with the marks.
 */
export function codeOf(state, node) {
  const [open, close] = node.getChildren("CodeMark");
  const text = state.sliceDoc(open.to, close.from);
  const pad = /^ .*[^ ].* $/s.test(text) ? 1 : 0;
  return { from: node.from, innerFrom: open.to + pad, innerTo: close.from - pad, to: node.to };
}
