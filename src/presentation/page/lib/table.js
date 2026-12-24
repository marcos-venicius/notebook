// Tables (FR-15 to FR-19): where they are in a note, and what each change to
// one makes of its text. A table's `source` is its lines in the file. Rows
// count from 0, the header, and leave out the line of dashes under it.

import { EditorState, ensureSyntaxTree, StateField, syntaxTree } from "../vendor/codemirror.js";
import { isNormal } from "./mode.js";
import { replacement } from "./replace.js";

/** How long an edit may wait for the whole note to be read. */
const PATIENCE = 100;

/** The columns and rows of a new table, the header included. */
const COLUMNS = 2;
const ROWS = 2;

/** What a new cell holds, and a new one in the line of dashes. */
const BLANK = "  |";
const DASHES = " --- |";

const SIDES = { left: "---", center: ":---:", right: "---:" };

/**
 * Where the cells of `line` are: `start` to `end` between its pipes, and
 * `from` to `to` the text in it, without the spaces around.
 */
function cellsOf(line) {
  const pipes = [...line.matchAll(/\\.|\|/g)]
    .filter(([found]) => found === "|")
    .map(({ index }) => index);
  const edges = [...pipes];
  if (pipes.length === 0 || line.trimStart() !== line.slice(pipes[0])) {
    edges.unshift(-1);
  }
  if (line.trimEnd().length !== pipes.at(-1) + 1) {
    edges.push(line.length);
  }
  return edges.slice(1).map((end, index) => {
    const start = edges[index] + 1;
    const text = line.slice(start, end);
    if (text.trim() === "") {
      const middle = start + Math.min(1, text.length);
      return { start, end, from: middle, to: middle };
    }
    const from = end - text.trimStart().length;
    return { start, end, from, to: start + text.trimEnd().length };
  });
}

/** `line` with a pipe at both ends and at least `count` cells, the new ones `blank`. */
function filled(line, count, blank = BLANK) {
  const text = line.trim();
  const indent = line.slice(0, line.length - line.trimStart().length);
  const pipes = text.replace(/\\./g, "..");
  const opened = pipes.startsWith("|") ? text : `| ${text}`;
  const closed = pipes.endsWith("|") ? opened : `${opened} |`;
  const missing = count - cellsOf(closed).length;
  return indent + closed + blank.repeat(Math.max(0, missing));
}

const escaped = (text) => text.replace(/\\?\|/g, "\\|");
const unescaped = (text) => text.replaceAll("\\|", "|");

/** The line of `row` among those of the source. */
const lineOf = (row) => (row === 0 ? 0 : row + 1);

/** `lines` with the header and the dashes under it `count` cells wide, as they must match. */
function widened(lines, count) {
  const [header, dashes, ...rows] = lines;
  return cellsOf(header).length < count
    ? [filled(header, count), filled(dashes, count, DASHES), ...rows]
    : lines;
}

/**
 * What a table shows. A row may have more cells in the file than the header:
 * they show too, so that nothing in the file is out of sight.
 * @param {string} source
 * @returns {{ rows: string[][], sides: ("left" | "center" | "right")[] }}
 */
export function read(source) {
  const [header, dashes, ...others] = source.split("\n");
  const lines = [header, ...others].map((line) =>
    cellsOf(line).map(({ from, to }) => unescaped(line.slice(from, to))),
  );
  const columns = Math.max(...lines.map((cells) => cells.length));
  const marks = cellsOf(dashes).map(({ from, to }) => dashes.slice(from, to));
  const sideOf = (mark) =>
    mark?.endsWith(":") ? (mark.startsWith(":") ? "center" : "right") : "left";
  const each = Array.from({ length: columns }, (_, column) => column);
  return {
    rows: lines.map((cells) => each.map((column) => cells[column] ?? "")),
    sides: each.map((column) => sideOf(marks[column])),
  };
}

/** Where the text of each cell is in `source`. */
export function cellPlaces(source) {
  let start = 0;
  return source.split("\n").flatMap((line, index) => {
    const at = start;
    start += line.length + 1;
    // The dashes are no text.
    const cells = index === 1 ? [] : cellsOf(line);
    return cells.map(({ from, to }) => ({ from: at + from, to: at + to }));
  });
}

/** The cell that `at`, a place in `source`, is in, and how far into its text. */
export function locate(source, at) {
  const lines = source.split("\n");
  let start = 0;
  let index = 0;
  while (at > start + lines[index].length) {
    start += lines[index].length + 1;
    index++;
  }
  const line = lines[index];
  const cells = cellsOf(line);
  const found = cells.findIndex(({ end }) => at - start <= end);
  const column = found < 0 ? Math.max(0, cells.length - 1) : found;
  const row = Math.max(0, index - 1);
  if (index === 1 || cells.length === 0) {
    return { row, column, offset: 0 };
  }
  const { from, to } = cells[column];
  const before = line.slice(from, Math.min(to, Math.max(from, at - start)));
  return { row, column, offset: unescaped(before).length };
}

/** The place in `source` that is `offset` into the text of a cell. The cell must be there. */
export function placeOf(source, { row, column, offset }) {
  const lines = source.split("\n");
  const index = lineOf(row);
  const start = lines.slice(0, index).join("\n").length + (index === 0 ? 0 : 1);
  const { from, to } = cellsOf(lines[index])[column];
  const text = unescaped(lines[index].slice(from, to));
  return start + from + escaped(text.slice(0, offset)).length;
}

/** `source` with the cell there, even if the file had none. */
export function reach(source, row, column) {
  const lines = widened(source.split("\n"), row === 0 ? column + 1 : 0);
  const index = lineOf(row);
  if (cellsOf(lines[index]).length <= column) {
    lines[index] = filled(lines[index], column + 1);
  }
  return lines.join("\n");
}

/** `source` with `text` in a cell. */
export function write(source, row, column, text) {
  const lines = reach(source, row, column).split("\n");
  const index = lineOf(row);
  const line = filled(lines[index], 0);
  const { start, end, from, to } = cellsOf(line)[column];
  const insert = escaped(text.replace(/\s*\n\s*/g, " ").trim());
  if (insert === "" || from === to) {
    lines[index] = `${line.slice(0, start)} ${insert} ${line.slice(end)}`;
  } else {
    // A backslash at its end would hide the pipe right after it.
    const gap = to === end && insert.endsWith("\\") ? " " : "";
    lines[index] = line.slice(0, from) + insert + gap + line.slice(to);
  }
  return lines.join("\n");
}

/** `source` with an empty row put before `row`. The first is always the header. */
export function insertRow(source, row) {
  const [header, dashes, ...rows] = source.split("\n");
  const indent = header.slice(0, header.length - header.trimStart().length);
  const all = [header, ...rows];
  all.splice(row, 0, `${indent}|${BLANK.repeat(cellsOf(dashes).length)}`);
  return [all[0], dashes, ...all.slice(1)].join("\n");
}

/**
 * `source` without `row`, or null when no other is left. The one under the
 * header takes its place.
 */
export function removeRow(source, row) {
  const lines = source.split("\n");
  if (row > 0) {
    lines.splice(lineOf(row), 1);
    return lines.join("\n");
  }
  const [, dashes, next, ...rows] = lines;
  if (next === undefined) {
    return null;
  }
  const count = Math.max(cellsOf(next).length, cellsOf(dashes).length);
  return [filled(next, count), filled(dashes, count, DASHES), ...rows].join("\n");
}

/** `source` with an empty column put before `column`. */
export function insertColumn(source, column) {
  return widened(source.split("\n"), column)
    .map((line, index) => {
      const count = cellsOf(line).length;
      // A row that ends before the new column has nothing to move aside.
      if (count < column) {
        return line;
      }
      const closed = filled(line, 0);
      const at = cellsOf(closed)[column]?.start ?? closed.length;
      return closed.slice(0, at) + (index === 1 ? DASHES : BLANK) + closed.slice(at);
    })
    .join("\n");
}

/** `source` without `column`, or null when no other is left. */
export function removeColumn(source, column) {
  if (read(source).sides.length === 1) {
    return null;
  }
  return source
    .split("\n")
    .map((line, index) => {
      const closed = filled(line, 0);
      const cell = cellsOf(closed)[column];
      return cell
        ? filled(
            closed.slice(0, cell.start) + closed.slice(cell.end + 1),
            1,
            index === 1 ? DASHES : BLANK,
          )
        : line;
    })
    .join("\n");
}

/** `source` with the text of `column` set to a side: "left", "center" or "right". */
export function align(source, column, side) {
  const lines = widened(source.split("\n"), column + 1);
  const { from, to } = cellsOf(lines[1])[column];
  lines[1] = lines[1].slice(0, from) + SIDES[side] + lines[1].slice(to);
  return lines.join("\n");
}

/** A new table, empty. */
export function newTable() {
  const line = (blank) => `|${blank.repeat(COLUMNS)}`;
  return [line(BLANK), line(DASHES), ...Array(ROWS - 1).fill(line(BLANK))].join("\n");
}

const holds = ({ from, to }, pos) => from <= pos && to >= pos;

/** The tables of the note: the lines each takes, and nothing inside a quote or a list. */
function tablesOf(state) {
  const { doc } = state;
  const tree = ensureSyntaxTree(state, doc.length, PATIENCE) ?? syntaxTree(state);
  return tree.topNode
    .getChildren("Table")
    .map((node) => ({ from: doc.lineAt(node.from).from, to: doc.lineAt(node.to).to }));
}

/**
 * The tables of a note, in order. One is a `draft` while it is being typed by
 * hand, or was pasted, and the caret has not left it: it still shows as text.
 */
export const tables = StateField.define({
  create: (state) => tablesOf(state).map((table) => ({ ...table, draft: false })),
  update(before, transaction) {
    const { state, startState } = transaction;
    const { head } = state.selection.main;
    const was = before.find((table) => holds(table, startState.selection.main.head));
    const made = transaction.isUserEvent("input.table");
    const starts = was ? was.draft : transaction.isUserEvent("input");
    const now = tablesOf(state).map((table) => ({
      ...table,
      draft: !made && starts && holds(table, head),
    }));
    // The same ones stay, so that nothing is drawn again for them.
    return JSON.stringify(now) === JSON.stringify(before) ? before : now;
  },
});

/** The table that `pos` is in, unless it still shows as text; or null. */
export function tableAt(state, pos) {
  return state.field(tables).find((table) => !table.draft && holds(table, pos)) ?? null;
}

/**
 * The cell that holds the whole selection: its table, where it is and how far
 * into its text the selection goes; or null.
 */
export function openCell(state) {
  const { anchor, head } = state.selection.main;
  const table = tableAt(state, head);
  if (!table || !holds(table, anchor)) {
    return null;
  }
  const source = state.sliceDoc(table.from, table.to);
  const from = locate(source, anchor - table.from);
  const { row, column, offset } = locate(source, head - table.from);
  return from.row === row && from.column === column
    ? { table, row, column, anchor: from.offset, head: offset }
    : null;
}

/**
 * The change that makes `source` of `table`, with the selection in a cell.
 * @param {{ row: number, column: number, anchor?: number, head: number }} cell
 */
export function change(state, table, source, cell, userEvent = "input") {
  const { from, to, insert } = replacement(state.sliceDoc(table.from, table.to), source);
  const place = (offset) => table.from + placeOf(source, { ...cell, offset });
  const changes =
    from === to && insert === "" ? [] : { from: table.from + from, to: table.from + to, insert };
  return {
    changes,
    selection: { anchor: place(cell.anchor ?? cell.head), head: place(cell.head) },
    userEvent,
    // The rules for what is typed in the note are not for its tables.
    filter: false,
  };
}

/** The change that takes `table` out of the note. */
export function without(table) {
  return { changes: table, selection: { anchor: table.from }, userEvent: "delete" };
}

/** Takes the caret out of `table`, to the line after it or before, a new one if there is none. */
export function leave(state, table, forward) {
  const at = forward ? table.to : table.from;
  if (at !== (forward ? state.doc.length : 0)) {
    return { selection: { anchor: forward ? at + 1 : at - 1 }, userEvent: "select" };
  }
  return {
    changes: { from: at, insert: "\n" },
    selection: { anchor: forward ? at + 1 : at },
    userEvent: "input",
  };
}

/** Enter at the end of a table being typed starts its next row, and it shows as a table. */
export function endDraft(state) {
  const { head, empty } = state.selection.main;
  const table = state.field(tables).find(({ to, draft }) => draft && to === head);
  if (!table || !empty) {
    return null;
  }
  const source = state.sliceDoc(table.from, table.to);
  const { rows } = read(source);
  const next = insertRow(source, rows.length);
  return change(state, table, next, { row: rows.length, column: 0, head: 0 }, "input.table");
}

/**
 * Backspace at the start of the text after a table, and Delete at the end of
 * the one before it, go to the table: joining the two would undo it.
 */
export function eraseBeside(state, forward) {
  const { head, empty } = state.selection.main;
  const line = state.doc.lineAt(head);
  if (!empty) {
    return null;
  }
  const to = (anchor) => ({ selection: { anchor }, userEvent: "select" });
  if (forward) {
    return line.length > 0 && tableAt(state, head + 1)?.from === head + 1 ? to(head + 1) : null;
  }
  // Right under the table, or with an empty line between.
  const under = tableAt(state, head - 1);
  const apart = head === line.from && line.length > 0 && tableAt(state, head - 2);
  return under || apart ? to(head - 1) : null;
}

/** Keeps a selection from holding part of a table, unless it is all in one cell. */
function wholeTables(transaction) {
  const { selection, state } = transaction;
  if (!selection || selection.main.empty || openCell(state)) {
    return transaction;
  }
  const { from, to, anchor } = selection.main;
  const start = tableAt(state, from)?.from ?? from;
  // Whole lines in NORMAL end where the table under them starts.
  const isAbove = isNormal(state) && tableAt(state, to)?.from === to;
  const end = isAbove ? to : (tableAt(state, to)?.to ?? to);
  const whole = anchor === from ? { anchor: start, head: end } : { anchor: end, head: start };
  return [transaction, { selection: whole }];
}

/** The lines to put around `table` when `transaction` would join text to it. */
function breaksAround(transaction, table) {
  const { startState, changes, newDoc, state } = transaction;
  const from = changes.mapPos(table.from, 1);
  const to = changes.mapPos(table.to, -1);
  const same = newDoc.sliceString(from, to) === startState.sliceDoc(table.from, table.to);
  if (table.draft || !same) {
    return null;
  }
  const below = startState.doc.lineAt(Math.min(startState.doc.length, table.to + 1));
  const isJoined = newDoc.lineAt(to).to > to;
  const isLonger =
    changes.touchesRange(table.to, below.to) &&
    state.field(tables).some((now) => now.from === from && now.to > to);
  const above = newDoc.lineAt(from).from < from;
  return [
    above ? { from, insert: "\n" } : null,
    isJoined || isLonger ? { from: to, insert: isJoined ? "\n\n" : "\n" } : null,
  ];
}

/** Keeps what is typed or joined beside a table out of it. */
function apart(transaction) {
  const edits = ["input", "delete", "move"].some((event) => transaction.isUserEvent(event));
  const around = transaction.startState
    .field(tables)
    .flatMap((table) => breaksAround(transaction, table));
  return edits ? [transaction, { changes: around.filter(Boolean), sequential: true }] : transaction;
}

/** What keeps a table whole while the note around it is edited. */
export const tableRules = [
  tables,
  EditorState.transactionFilter.of((transaction) =>
    transaction.docChanged ? apart(transaction) : wholeTables(transaction),
  ),
];
