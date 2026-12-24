// Blocks of code (FR-62): opening and leaving one, and what the keys do inside
// it, so that no edit breaks its fences, the lines of backticks around it.
// Each function takes a state and gives the change to make, or null when
// there is none of its own.

import { nodesIn } from "./note.js";

/** What Tab adds to a line. */
const INDENT = "  ";

/** A key that does nothing. */
const NOTHING = {};

/** A block between fences, or with only the first when nothing closes it. */
class Block {
  constructor(state, node) {
    const { doc } = state;
    const [open, close = null] = node.getChildren("CodeMark");
    const info = node.getChild("CodeInfo");
    this.state = state;
    this.open = open;
    this.close = close;
    this.info = info ? state.sliceDoc(info.from, info.to) : "";
    /** The numbers of its first and last lines, fences included. */
    this.first = doc.lineAt(node.from).number;
    this.last = doc.lineAt(node.to).number;
    // What stands before the first fence: marks of quotes and items, and spaces.
    this.before = state.sliceDoc(doc.line(this.first).from, open.from);
    this.depth = this.before.split(">").length - 1;
    /** How far it is indented, past the quotes. */
    this.indent = this.before.replace(/.*> ?/, "").length;
  }

  /** Where the marks of the quotes end in `line`, one after the first. */
  quotesEnd(line) {
    const quotes = new RegExp(`^(?:\\s*> ?){${this.depth}}`);
    return line.from + line.text.match(quotes)[0].length;
  }

  /** Where the code starts in `line`, one after the first: past the quotes and the indentation. */
  startOf(line) {
    const from = this.quotesEnd(line);
    const blank = line.text.slice(from - line.from).match(/[ \t]*/)[0].length;
    return from + Math.min(blank, this.indent);
  }

  isOpen(line) {
    return line.number === this.first;
  }

  isClose(line) {
    return this.close !== null && line.number === this.last;
  }

  /** The code of `line`. */
  textOf(line) {
    return this.state.sliceDoc(this.startOf(line), line.to);
  }

  /** The lines between the fences. */
  get lines() {
    const count = this.last - this.first - (this.close ? 1 : 0);
    return Array.from({ length: count }, (_, n) => this.state.doc.line(this.first + 1 + n));
  }

  get isEmpty() {
    return this.lines.every((line) => this.textOf(line).trim() === "");
  }

  /** What starts a new line of it. */
  get prefix() {
    return this.before.replace(/[^>\s]/g, " ");
  }

  /** Where the last line of code ends. */
  get end() {
    return this.state.doc.line(this.close ? this.last - 1 : this.last).to;
  }
}

/** The block of code `pos` is in, its fences included, or null. */
export function blockAt(state, pos) {
  const node = nodesIn(state, "FencedCode", pos, pos).at(-1);
  return node ? new Block(state, node) : null;
}

/** The block all of the selection is in, or null. */
function blockSelected(state) {
  const { from, to } = state.selection.main;
  const block = blockAt(state, from);
  return block && state.doc.lineAt(to).number <= block.last ? block : null;
}

/** Whether `pos` is in a block of code, between fences or indented, where marks are only text. */
export const isInBlock = (state, pos) =>
  blockAt(state, pos) !== null || nodesIn(state, "CodeBlock", pos, pos).length > 0;

const insertion = (from, insert) => ({
  changes: { from, insert },
  selection: { anchor: from + insert.length },
  userEvent: "input.type",
});

/**
 * What typing `text` at the caret does besides typing it: the third backtick
 * of a line opens a block, closed below, or goes over the fence that closes
 * the one it is in.
 */
export function typedCode(state, pos, text) {
  const line = state.doc.lineAt(pos);
  const block = blockAt(state, pos);
  if (!block) {
    const opening = line.text.match(/^((?:\s|>|[-+*]\s|\d{1,9}[.)]\s)*)``$/);
    return text === "`" && pos === line.to && opening
      ? {
          changes: { from: pos, insert: `\`\n${opening[1].replace(/[^>\s]/g, " ")}\`\`\`` },
          selection: { anchor: pos + 1 },
          userEvent: "input.type",
        }
      : null;
  }
  if (block.isOpen(line)) {
    // A backtick after the fence would make it text.
    return text === "`" && pos >= block.open.to ? NOTHING : null;
  }
  const code = block.textOf(line);
  const next = block.isClose(line) ? null : state.doc.line(Math.min(line.number + 1, block.last));
  if (text === "`" && code === "``" && pos === line.to && next && block.isClose(next)) {
    return {
      changes: { from: line.from, to: next.from },
      selection: { anchor: line.from + block.close.to - next.from },
      userEvent: "input.type",
    };
  }
  // A blank line may lack the indentation that keeps it in the block's item.
  const lacks = block.indent - (block.startOf(line) - block.quotesEnd(line));
  return code === "" && lacks > 0 && !block.isClose(line)
    ? insertion(pos, " ".repeat(lacks) + text)
    : null;
}

/** Enter in a block: a new line, indented as the one it leaves. */
export function breakCode(state) {
  const { from, to } = state.selection.main;
  const block = blockSelected(state);
  if (!block) {
    return null;
  }
  const line = state.doc.lineAt(from);
  const start = block.startOf(line);
  if (
    from < (block.isOpen(line) ? block.open.to : start) ||
    (block.isClose(line) && from > start)
  ) {
    return null;
  }
  const blank = block.isOpen(line) ? "" : state.sliceDoc(start, from).match(/[ \t]*/)[0];
  const insert = `\n${block.prefix}${blank}`;
  return {
    changes: { from, to, insert },
    selection: { anchor: from + insert.length },
    userEvent: "input.type",
  };
}

/** The change `change` makes to each line of code selected; nothing else is touched in a block. */
function eachLine(state, change) {
  const { from, to, empty } = state.selection.main;
  const block = blockSelected(state);
  if (!block) {
    return null;
  }
  const lines = block.lines.filter((line) => line.to >= from && line.from <= to);
  const changes = state.changes(lines.map((line) => change(block, line, lines.length === 1)));
  // The caret goes with what is after it.
  const selection = empty ? { anchor: changes.mapPos(from, 1) } : undefined;
  return { changes, selection, userEvent: "input.indent" };
}

/** Tab in a block. A blank line among others stays blank. */
export const indentCode = (state) =>
  eachLine(state, (block, line, alone) => ({
    from: block.startOf(line),
    insert: alone || block.textOf(line) !== "" ? INDENT : "",
  }));

/** Shift+Tab in a block. */
export const outdentCode = (state) =>
  eachLine(state, (block, line) => {
    const from = block.startOf(line);
    const [blank] = block.textOf(line).match(/(?: {1,2}|\t)?/);
    return { from, to: from + blank.length };
  });

const erased = (from, to) => ({ changes: { from, to }, userEvent: "delete" });

/** Takes the fences away, and all of the block when it has no code. */
function unfenced({ state, open, close, isEmpty, end }) {
  if (isEmpty) {
    return erased(open.from, close?.to ?? end);
  }
  const changes = [{ from: open.from, to: open.to }];
  if (close) {
    changes.push({ from: end, to: close.to });
  }
  return { changes: state.changes(changes), userEvent: "delete" };
}

/** Joins line `above` with the one under it, unless that puts code beside a fence. */
function joined(block, above, under) {
  const isOver = block.isOpen(above);
  if (isOver && block.isEmpty && (block.isClose(under) || block.lines.length === 1)) {
    return unfenced(block);
  }
  if (block.isClose(under)) {
    return block.textOf(above) === "" ? erased(block.startOf(above), block.close.from) : null;
  }
  return isOver && block.textOf(under) !== "" ? null : erased(above.to, block.startOf(under));
}

/**
 * Backspace, or Delete when `forward`, in a block or beside one. It never joins
 * a line that has text with a fence, and takes a block with no code away whole.
 */
export function eraseCode(state, forward) {
  const { empty, head } = state.selection.main;
  if (!empty) {
    return null;
  }
  const block = blockAt(state, head);
  const line = state.doc.lineAt(head);
  if (!block) {
    return eraseBesideBlock(state, line, head, forward);
  }
  return forward ? eraseAfter(state, block, line, head) : eraseBefore(state, block, line, head);
}

function eraseBesideBlock(state, line, head, forward) {
  const next = line.number + (forward ? 1 : -1);
  const isEdge = head === (forward ? line.to : line.from);
  if (!isEdge || line.text.trim() === "" || next < 1 || next > state.doc.lines) {
    return null;
  }
  const block = blockAt(state, state.doc.line(next).to);
  if (!block) {
    return null;
  }
  return forward ? NOTHING : { selection: { anchor: block.end }, userEvent: "select" };
}

function eraseBefore(state, block, line, head) {
  const { open, end } = block;
  if (block.isOpen(line)) {
    return head > open.from && head <= open.to ? unfenced(block) : null;
  }
  const toEnd = { selection: { anchor: end }, userEvent: "select" };
  if (head > block.startOf(line)) {
    return block.isClose(line) ? toEnd : null;
  }
  const change = joined(block, state.doc.line(line.number - 1), line);
  return change ?? (block.isClose(line) ? toEnd : NOTHING);
}

function eraseAfter(state, block, line, head) {
  const { open } = block;
  if (head < line.to) {
    const isMark = block.isOpen(line) ? head < open.to : block.isClose(line);
    return isMark ? NOTHING : null;
  }
  if (line.number < block.last) {
    return joined(block, line, state.doc.line(line.number + 1)) ?? NOTHING;
  }
  const isText =
    line.number < state.doc.lines && state.doc.line(line.number + 1).text.trim() !== "";
  return isText ? NOTHING : null;
}

/**
 * Whether the caret, on its way up or down, goes over the line it would land
 * on, at `pos`: the fence that closes a block.
 */
export function skipsFence(state, pos) {
  const line = state.doc.lineAt(pos);
  const from = state.doc.lineAt(state.selection.main.head);
  return from.number !== line.number && Boolean(blockAt(state, pos)?.isClose(line));
}

/** Down from the last line of a block, to `pos`, makes a line under it when the note ends there. */
export function lineUnder(state, pos) {
  const { doc } = state;
  const line = doc.lineAt(pos);
  return line.number === doc.lines && blockAt(state, pos)?.isClose(line)
    ? { ...insertion(doc.length, "\n"), userEvent: "input" }
    : null;
}
