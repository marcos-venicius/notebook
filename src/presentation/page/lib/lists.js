// Lists (FR-07, FR-09): starting, leaving, indenting and numbering items.
// Every function takes a state and gives the change to make, or null when
// there is none.

import { blockAt } from "./code.js";
import { nodesIn, readBlocks } from "./note.js";

/** The width of a tab, as Markdown counts it. */
const TAB = 4;

/** The column `text` ends at. */
function width(text) {
  let column = 0;
  for (const char of text) {
    column += char === "\t" ? TAB - (column % TAB) : 1;
  }
  return column;
}

/** The marks of the quotes around `line`, at most `depth` of them. */
function quotePrefix(line, depth) {
  return line.match(new RegExp(`^(?: {0,3}> ?){0,${depth}}`))[0].length;
}

function quoteDepth(node) {
  let depth = 0;
  for (let up = node; up; up = up.parent) {
    depth += up.name === "Blockquote" ? 1 : 0;
  }
  return depth;
}

/** How many lists `item` is inside of, besides its own. */
export function depthOf(item) {
  let depth = -1;
  for (let up = item; up; up = up.parent) {
    depth += up.name === "ListItem" ? 1 : 0;
  }
  return depth;
}

/**
 * Where the parts of an item's first line are: its indentation, its mark, its
 * checkbox when it is a task, and its text.
 */
export function partsOf(state, item) {
  const mark = item.getChild("ListMark");
  const line = state.doc.lineAt(mark.from);
  const before = state.sliceDoc(line.from, mark.from);
  const spaces = line.from + before.trimEnd().length;
  const blank = (at) => (/[ \t]/.test(state.sliceDoc(at, at + 1)) ? at + 1 : at);
  const box = item.getChild("Task")?.getChild("TaskMarker") ?? null;
  return {
    line,
    // After another mark, as in `> - a`, the first space goes with that mark.
    indent: spaces === line.from ? spaces : Math.min(mark.from, spaces + 1),
    mark,
    text: state.sliceDoc(mark.from, mark.to),
    ordered: item.parent.name === "OrderedList",
    box,
    content: blank(box ? box.to : mark.to),
  };
}

/** The item whose mark is on the line of `pos`, the innermost one. */
export function itemAt(state, pos) {
  const line = state.doc.lineAt(pos);
  return nodesIn(state, "ListMark", line.from, line.to).at(-1)?.parent ?? null;
}

/** The innermost item the line of `pos` is in, whether or not it starts there. */
function itemAround(state, pos) {
  const line = state.doc.lineAt(pos);
  return nodesIn(state, "ListItem", line.from, line.to).at(-1) ?? null;
}

/** Checks or unchecks the task the line of `pos` is in (FR-07, FR-69). */
export function toggleTask(state, pos) {
  const item = itemAround(state, pos);
  const box = item && partsOf(state, item).box;
  if (!box) {
    return null;
  }
  const on = state.sliceDoc(box.from + 1, box.from + 2) !== " ";
  return {
    changes: { from: box.from + 1, to: box.from + 2, insert: on ? " " : "x" },
    userEvent: "input",
  };
}

/** Collects how much each line moves and each mark changes, and applies both at once. */
class Rewrite {
  constructor(state) {
    this.state = state;
    this.lines = new Map();
    this.marks = new Map();
  }

  /** Moves the lines of `item` after its first by `columns`. */
  shift(item, columns) {
    const { doc } = this.state;
    const quotes = quoteDepth(item);
    for (let n = doc.lineAt(item.from).number + 1; n <= doc.lineAt(item.to).number; n++) {
      const old = this.lines.get(n);
      this.lines.set(n, { quotes, columns: (old?.columns ?? 0) + columns });
    }
  }

  /** Moves the first line of `item` by `columns` and gives it the mark `text`. */
  mark(item, columns, text) {
    const { mark, line } = partsOf(this.state, item);
    this.marks.set(mark.from, { from: mark.from, to: mark.to, insert: text });
    this.lines.set(line.number, { quotes: quoteDepth(item), columns });
    this.shift(item, columns + text.length - (mark.to - mark.from));
  }

  changes() {
    const changes = [...this.marks.values()].filter(
      ({ from, to, insert }) => this.state.sliceDoc(from, to) !== insert,
    );
    for (const [number, { quotes, columns }] of this.lines) {
      const line = this.state.doc.line(number);
      const start = quotePrefix(line.text, quotes);
      const blank = line.text.slice(start).match(/[ \t]*/)[0];
      const have = width(blank);
      const hasMark = this.marks.has(line.from + start);
      // A line of text with no indentation goes with the item as it is.
      if (columns !== 0 && start + blank.length < line.length && (have > 0 || hasMark)) {
        const from = line.from + start;
        const insert = " ".repeat(Math.max(0, have + columns));
        changes.push({ from, to: from + blank.length, insert });
      }
    }
    return changes;
  }
}

/** The items the selection is on, without those inside another of them. */
function selectedItems(state) {
  readBlocks(state, state.selection.ranges.at(-1).to);
  const items = new Map();
  for (const { from, to } of state.selection.ranges) {
    for (let pos = from; pos <= to; pos = state.doc.lineAt(pos).to + 1) {
      const item = itemAround(state, pos);
      if (item) {
        items.set(item.from, item);
      }
    }
  }
  const all = [...items.values()];
  return all.filter((item) => !all.some((other) => other.from < item.from && other.to >= item.to));
}

/** The column of `item`'s mark, from where the quotes around it end. */
function column(state, item) {
  const { line, mark } = partsOf(state, item);
  return width(line.text.slice(quotePrefix(line.text, quoteDepth(item)), mark.from - line.from));
}

/** `node`, or the first before it that is not the mark of a quote around it. */
function skipQuotes(node) {
  let at = node;
  while (at?.name === "QuoteMark") {
    at = at.prevSibling;
  }
  return at;
}

const numberOf = (text) => Number.parseInt(text, 10);

/** The change `move` makes to the selected items, or null when none can move. */
function moveItems(state, move) {
  const rewrite = new Rewrite(state);
  const items = selectedItems(state);
  for (const item of items) {
    move(rewrite, item, items);
  }
  const changes = rewrite.changes();
  return changes.length > 0 ? { changes, userEvent: "input.list" } : null;
}

/** Puts the selected items inside the one before them (FR-09). */
export function indentItems(state) {
  return moveItems(state, (rewrite, item, items) => {
    let before = skipQuotes(item.prevSibling);
    while (items.some((other) => other.from === before?.from)) {
      before = skipQuotes(before.prevSibling);
    }
    if (!before) {
      return;
    }
    const last = skipQuotes(before.lastChild);
    const inside = last.name.endsWith("List") ? last.lastChild : null;
    const { text, ordered } = partsOf(state, item);
    const target = inside
      ? column(state, inside)
      : column(state, before) + partsOf(state, before).text.length + 1;
    const alone = ordered ? `1${text.at(-1)}` : text;
    rewrite.mark(item, target - column(state, item), inside ? partsOf(state, inside).text : alone);
  });
}

/** Takes the selected items out of the one they are inside of (FR-09). */
export function outdentItems(state) {
  return moveItems(state, (rewrite, item) => {
    const outer = item.parent.parent;
    if (outer.name === "ListItem") {
      const columns = column(state, outer) - column(state, item);
      rewrite.mark(item, columns, partsOf(state, outer).text);
    }
  });
}

/**
 * Enter in an empty item (FR-09): one inside another goes out of it, and any
 * other leaves the list. Blank lines keep what is typed next from joining the
 * items around it.
 */
export function leaveList(state) {
  const { main } = state.selection;
  const item = itemAt(state, main.head);
  if (!main.empty || !item) {
    return null;
  }
  const { line, indent, content } = partsOf(state, item);
  if (state.sliceDoc(content, line.to).trim() !== "") {
    return null;
  }
  if (item.parent.parent.name === "ListItem") {
    return outdentItems(state);
  }
  return emptied(state, line, state.sliceDoc(line.from, indent));
}

/** Leaves only `prefix` in `line`, between blank lines. */
function emptied(state, line, prefix) {
  const { doc } = state;
  const isBlank = (n) => n < 1 || n > doc.lines || /^[\s>]*$/.test(doc.line(n).text);
  const blank = prefix.trimEnd();
  const above = isBlank(line.number - 1) ? "" : `${blank}\n`;
  const below = isBlank(line.number + 1) ? "" : `\n${blank}`;
  return {
    changes: { from: line.from, to: line.to, insert: above + prefix + below },
    selection: { anchor: line.from + above.length + prefix.length },
    userEvent: "input",
  };
}

/** Enter in an empty line of a quote takes it out of the quote. */
export function leaveQuote(state) {
  const { main } = state.selection;
  const line = state.doc.lineAt(main.head);
  const marks = line.text.match(/^((?: {0,3}> ?)*) {0,3}>\s*$/);
  if (!main.empty || !marks) {
    return null;
  }
  return emptied(state, line, marks[1]);
}

/** Whether `changes` adds or takes away a line. */
function changesLines(state, changes) {
  let found = false;
  changes.iterChanges((from, to, _start, _end, inserted) => {
    found ||= inserted.lines > 1 || state.doc.lineAt(from).to < to;
  });
  return found;
}

/**
 * The change that numbers the lists `transaction` touched, in order (FR-09).
 * A list keeps the number it starts at, even when its first item went away.
 */
export function renumber(transaction) {
  const { startState, changes, state } = transaction;
  const edited = ["input", "delete", "move"].some((event) => transaction.isUserEvent(event));
  if (!edited || !(transaction.isUserEvent("input.list") || changesLines(startState, changes))) {
    return [];
  }
  const rewrite = new Rewrite(state);
  const numbered = (of, from, to) => {
    if (nodesIn(of, "OrderedList", from, to).length > 0) {
      readBlocks(of, to);
    }
    return nodesIn(of, "OrderedList", from, to);
  };
  changes.iterChangedRanges((oldFrom, oldTo, from, to) => {
    const starts = new Map();
    for (const list of numbered(startState, oldFrom, oldTo)) {
      const first = partsOf(startState, list.firstChild).text;
      starts.set(changes.mapPos(list.from, 1), numberOf(first));
    }
    for (const list of numbered(state, from, to)) {
      let number = starts.get(list.from);
      for (const item of list.getChildren("ListItem")) {
        const { mark, text } = partsOf(state, item);
        number ??= numberOf(text);
        const wanted = number + text.at(-1);
        // Seen already when two edits touch the same list.
        if (!rewrite.marks.has(mark.from)) {
          rewrite.marks.set(mark.from, { from: mark.from, to: mark.to, insert: wanted });
          rewrite.shift(item, wanted.length - text.length);
        }
        number++;
      }
    }
  });
  return rewrite.changes();
}

/** The first place in the line of `pos` where the caret may be. */
function startAt(state, pos) {
  const item = itemAt(state, pos);
  if (item) {
    const { ordered, mark, content } = partsOf(state, item);
    return ordered ? mark.from : content;
  }
  const line = state.doc.lineAt(pos);
  const block = blockAt(state, pos);
  return block?.depth === 0 ? block.startOf(line) : line.from;
}

/**
 * Where the caret goes when it lands on `pos`: never before a bullet, which
 * stands for its mark, nor before the code of a block in an item, whose
 * indentation is hidden. Moving left from the text goes to the line above.
 */
export function snap(state, pos, before) {
  const line = state.doc.lineAt(pos);
  const start = startAt(state, pos);
  if (pos >= start) {
    return pos;
  }
  return before === start && line.from > 0 ? line.from - 1 : start;
}
