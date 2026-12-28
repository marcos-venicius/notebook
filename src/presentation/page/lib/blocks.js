// The menu of blocks (FR-13, FR-14): when it is open, what it offers and what
// each block puts in the note.

import { StateField } from "../vendor/codemirror.js";
import { nodesIn } from "./note.js";
import { find } from "./search.js";
import { newTable, placeOf } from "./table.js";

/** The blocks, in order. `starts` is the mark that begins one of them. */
export const BLOCKS = [
  { name: "heading", keys: "#", starts: "# " },
  { name: "list", keys: "-", starts: "- " },
  { name: "numbered", keys: "1.", starts: "1. " },
  { name: "tasks", keys: "[ ]", starts: "- [ ] " },
  { name: "table", keys: "/table" },
  { name: "quote", keys: ">", starts: "> " },
  { name: "divider", keys: "---" },
  { name: "code", keys: "```" },
  { name: "link", keys: "[ ]( )" },
  { name: "image", keys: "![ ]( )" },
];

/** What is typed to close the menu, for the library: it changes no text. */
export const CLOSE = "blocks.close";

/** Whether the line of `pos` is a paragraph of the note, not of a quote, a list or code. */
function isPlain(state, line) {
  return nodesIn(state, "Paragraph", line.from, line.to).some(
    (node) => node.parent.name === "Document",
  );
}

/**
 * Where the `/` that opened the menu is, or null while it is closed. It opens
 * by typing, not by going back to a `/` that was there.
 */
export const slash = StateField.define({
  create: () => null,
  update(before, transaction) {
    const { state } = transaction;
    const { head, empty } = state.selection.main;
    const line = state.doc.lineAt(head);
    if (transaction.isUserEvent(CLOSE) || !empty || head !== line.to) {
      return null;
    }
    if (line.text === "/" && transaction.isUserEvent("input.type")) {
      return isPlain(state, line) ? line.from : null;
    }
    const kept = before !== null && transaction.changes.mapPos(before, 1) === line.from;
    return kept && line.text[0] === "/" && line.text[1] !== " " ? line.from : null;
  },
});

/** Whether a word of `name`, and what comes after it, starts with `query`. */
function matches(name, query) {
  return name.split(" ").some((_, index, words) => {
    return find(words.slice(index).join(" "), query)?.from === 0;
  });
}

/**
 * The blocks the menu offers for what is typed after the `/`; none when it is closed.
 * @param {Record<string, string[]>} names each block's names, in every language
 */
export function offered(state, names) {
  const from = state.field(slash);
  if (from === null) {
    return [];
  }
  const query = state.doc.lineAt(from).text.slice(1);
  return BLOCKS.filter(({ name }) => names[name].some((one) => matches(one, query)));
}

/** The change that puts the block called `name` in place of what was typed. */
export function insertBlock(state, name) {
  const { doc } = state;
  const line = doc.lineAt(state.selection.main.head);
  const isText = (n) => n > 0 && doc.line(n).text.trim() !== "";
  // Under a paragraph, a line of dashes is a heading and a table is text to some.
  const above = isText(line.number - 1) ? "\n" : "";
  if (name === "image") {
    // The image comes later, in place of what is selected, as one change (FR-86).
    return { selection: { anchor: line.from, head: line.to } };
  }
  const { starts } = BLOCKS.find((block) => block.name === name);
  let insert = starts;
  let caret = starts?.length;
  if (name === "divider") {
    insert = `${above}---\n`;
    caret = insert.length;
  } else if (name === "code") {
    insert = "```\n\n```";
    caret = 4;
  } else if (name === "link") {
    insert = "[]()";
    caret = 1;
  } else if (name === "table") {
    const table = newTable();
    const last = line.number === doc.lines;
    insert = above + table + (last || isText(line.number + 1) ? "\n" : "");
    caret = above.length + placeOf(table, { row: 0, column: 0, offset: 0 });
  }
  return {
    changes: { from: line.from, to: line.to, insert },
    selection: { anchor: line.from + caret },
    userEvent: "input.table",
  };
}
