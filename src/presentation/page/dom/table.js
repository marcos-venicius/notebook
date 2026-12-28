// Tables on screen (FR-15 to FR-19), each in place of its lines in the note.
// The note's selection says which cell is open: that one holds a small editor
// of its own, which writes to the note, and the others are drawn as text.
// What each change makes of the note is in ../lib/table.js.

import { currentMatch, finding } from "../lib/find.js";
import { linkAt } from "../lib/format.js";
import { CHANGES } from "../lib/helix.js";
import { piecesOf } from "../lib/look.js";
import { alignMenuOf, tableMenuOf } from "../lib/menu.js";
import { isNormal } from "../lib/mode.js";
import { cellLanguage } from "../lib/note.js";
import { replacement } from "../lib/replace.js";
import {
  align,
  change,
  insertColumn,
  insertRow,
  leave,
  locate,
  openCell,
  reach,
  read,
  removeColumn,
  removeRow,
  tableAt,
  tables,
  without,
  write,
} from "../lib/table.js";
import {
  Decoration,
  EditorState,
  EditorView,
  keymap,
  Prec,
  redo,
  standardKeymap,
  undo,
  ViewPlugin,
  WidgetType,
} from "../vendor/codemirror.js";
import { collapse, runKey } from "./helix.js";

/** About how tall a row is, in pixels, before it is drawn. */
const ROW = 46;

/** The tables on screen in each note's view, and whether one had the focus. */
const drawn = new WeakMap();
const drawnIn = (view) => {
  if (!drawn.has(view)) {
    drawn.set(view, { tables: new Set(), focus: false });
  }
  return drawn.get(view);
};

/** Whether the focus is in the note, or in a cell of it. */
export const hasFocus = (view) => view.contentDOM.contains(document.activeElement);

/** The table with the open cell, if one is. */
const openIn = (view) => [...drawnIn(view).tables].find((table) => table.inner);

/** Opens the cell the selection is in, and closes any other; `focus` puts the focus there. */
export function syncTables(view, focus = false) {
  // While the search has the focus, what it goes to is only marked.
  const isFinding = document.activeElement.closest("#find") !== null;
  const cell = view.state.readOnly || isFinding ? null : openCell(view.state);
  for (const table of drawnIn(view).tables) {
    const here = cell !== null && table.from === cell.table.from;
    table.show(here ? cell : null);
    table.mark();
    table.select(view.state.selection.main);
  }
  if (focus) {
    (openIn(view)?.inner ?? view).focus();
  }
}

/** Where the caret is on screen, or the match the search is at; null when it is not drawn. */
export function caretIn(view) {
  const { head, assoc } = view.state.selection.main;
  const inner = openIn(view)?.inner;
  const match = view.contentDOM.querySelector(".table .current");
  if (inner) {
    return inner.coordsAtPos(inner.state.selection.main.head);
  }
  return match ? match.getBoundingClientRect() : view.coordsAtPos(head, assoc || 1);
}

/** Where each row of the table at `from` is on screen, or null when none is drawn there. */
export function rowsAt(view, from) {
  const table = [...drawnIn(view).tables].find((one) => one.from === from);
  return table ? [...table.body.rows].map((row) => row.getBoundingClientRect()) : null;
}

/** Up or down from a line beside a table goes into it, in the column under the caret. */
export function enterTable(view, forward) {
  const { state } = view;
  const { main } = state.selection;
  const line = state.doc.lineAt(main.head);
  const next = line.number + (forward ? 1 : -1);
  if (!main.empty || next < 1 || next > state.doc.lines) {
    return false;
  }
  const table = tableAt(state, state.doc.line(next).from);
  const from = view.coordsAtPos(main.head);
  const { head } = view.moveVertically(main, forward);
  const isLast = head < line.from || head > line.to || head === (forward ? line.to : line.from);
  const drawnTable = [...drawnIn(view).tables].find((one) => one.from === table?.from);
  if (!drawnTable || !from || !isLast) {
    return false;
  }
  drawnTable.enter(from.left, forward);
  return true;
}

/** Goes to the row that is `y` down the window, when one is; says whether it was. */
export function goToRow(view, x, y) {
  return [...drawnIn(view).tables].some((table) => table.goAt(x, y));
}

function element(name, className, ...children) {
  const made = document.createElement(name);
  made.className = className;
  made.append(...children);
  return made;
}

/** A cell's text, formatted. */
const cellState = (text) =>
  EditorState.create({ doc: text, extensions: [cellLanguage, EditorState.readOnly.of(true)] });

function drawCell(cell, text, found = []) {
  const state = cellState(text);
  cell.replaceChildren(
    ...piecesOf(state, found).map(({ from, to, names }) => {
      const piece = element("span", names.join(" "), state.sliceDoc(from, to));
      piece.dataset.from = from;
      return piece;
    }),
  );
}

/** How far into the text of `cell`, drawn as text, a place on screen is. */
function offsetAt(cell, x, y) {
  const caret = document.caretRangeFromPoint(x, y);
  const piece = caret?.startContainer.parentElement?.closest("[data-from]");
  if (piece && cell.contains(piece)) {
    return Number(piece.dataset.from) + caret.startOffset;
  }
  const last = cell.lastElementChild;
  return last && x > last.getBoundingClientRect().left
    ? Number(last.dataset.from) + last.textContent.length
    : 0;
}

/** One table. `context` is null in a note that is only to be read. */
class DrawnTable {
  constructor(view, source, context) {
    this.view = view;
    this.context = context;
    this.at = null;
    this.inner = null;
    this.writing = false;
    /** What a search found in each cell, by its row and column. */
    this.found = new Map();
    this.body = element("table", "");
    this.dom = element("div", "table", this.body);
    this.dom.contentEditable = "false";
    if (context) {
      this.dom.append(
        this.plus("add-column", "table.add_column", () => this.addColumn(this.columns)),
        this.plus("add-row", "table.add_row", () => this.addRow(this.rows, 0)),
      );
      this.body.addEventListener("mousedown", (event) => this.press(event));
      this.body.addEventListener("contextmenu", (event) => {
        const cell = this.cellOf(event);
        if (cell && !this.view.state.readOnly) {
          this.goTo(event, cell);
          this.menu({ x: event.clientX, y: event.clientY });
        }
      });
    }
    this.draw(source);
  }

  plus(className, label, run) {
    const button = element("button", `add ${className}`, "+");
    button.type = "button";
    button.tabIndex = -1;
    // For the page to put the language's text again when it changes.
    button.dataset.i18nLabel = label;
    button.title = this.context.t(label);
    button.ariaLabel = button.title;
    button.addEventListener("mousedown", (event) => {
      event.preventDefault();
      if (event.button === 0) {
        run();
      }
    });
    return button;
  }

  get from() {
    return this.view.posAtDOM(this.dom);
  }

  get rows() {
    return this.body.rows.length;
  }

  get columns() {
    return this.body.rows[0].cells.length;
  }

  cell(row, column) {
    return this.body.rows[row].cells[column];
  }

  /** The row and column of the cell an event is in, or null. */
  cellOf(event) {
    const cell = event.target.closest(".cell");
    return cell && { row: cell.parentElement.rowIndex, column: cell.cellIndex };
  }

  isOpen({ row, column }) {
    return this.at?.row === row && this.at.column === column;
  }

  draw(source) {
    const { rows, sides } = read(source);
    this.source = source;
    this.found.clear();
    if (this.inner && (rows.length !== this.rows || sides.length !== this.columns)) {
      this.close();
    }
    while (this.rows > rows.length) {
      this.body.deleteRow(-1);
    }
    for (const [row, texts] of rows.entries()) {
      const line = this.body.rows[row] ?? this.body.insertRow();
      while (line.cells.length > texts.length) {
        line.deleteCell(-1);
      }
      for (const [column, text] of texts.entries()) {
        const cell = line.cells[column] ?? line.appendChild(element(row === 0 ? "th" : "td", ""));
        const isOpen = this.isOpen({ row, column });
        cell.className = `cell ${sides[column]}${isOpen ? " open" : ""}`;
        if (!isOpen) {
          drawCell(cell, text);
        }
      }
    }
  }

  /** Marks what a search finds in the cells drawn as text (FR-11). */
  mark() {
    const { state } = this.view;
    const matches = state.field(finding, false)?.matches ?? [];
    const { from } = this;
    const to = from + this.source.length;
    const now = new Map();
    for (const [index, match] of matches.entries()) {
      if (match.from >= from && match.to <= to) {
        const { row, column, offset } = locate(this.source, match.from - from);
        const key = `${row} ${column}`;
        const end = locate(this.source, match.to - from).offset;
        const name = index === currentMatch(state) ? "found current" : "found";
        now.set(key, [...(now.get(key) ?? []), { from: offset, to: end, name }]);
      }
    }
    const { rows } = read(this.source);
    for (const key of new Set([...now.keys(), ...this.found.keys()])) {
      const [row, column] = key.split(" ").map(Number);
      const isSame = JSON.stringify(now.get(key)) === JSON.stringify(this.found.get(key));
      if (!isSame && !this.isOpen({ row, column })) {
        drawCell(this.cell(row, column), rows[row][column], now.get(key));
      }
    }
    this.found = now;
  }

  /** Shows whether all of the table is in the note's selection. */
  select({ from, to }) {
    this.dom.classList.toggle(
      "selected",
      from <= this.from && to >= this.from + this.source.length,
    );
  }

  /** Opens `cell`, or none when it is null, with the selection where the note has it. */
  show(cell) {
    if (this.writing) {
      return;
    }
    if (this.inner) {
      this.context.helix.sync(this.inner);
    }
    if (!cell || !this.isOpen(cell)) {
      this.close();
    }
    if (!cell) {
      return;
    }
    const text = read(this.source).rows[cell.row][cell.column];
    const selection = { anchor: cell.anchor, head: cell.head };
    if (!this.inner) {
      this.open(cell, text, selection);
      return;
    }
    const { state } = this.inner;
    const have = state.sliceDoc();
    this.writing = true;
    this.inner.dispatch({
      // Spaces at its ends stay while it is being edited, but not in the file.
      changes: have.trim() === text ? [] : replacement(have, text),
      selection: have.trim() === text && have !== text ? undefined : selection,
    });
    this.writing = false;
  }

  open({ row, column }, text, selection) {
    const cell = this.cell(row, column);
    const { t, extensions, keys, helix } = this.context;
    const note = (run) => () => run(this.view);
    this.at = { row, column };
    cell.replaceChildren();
    cell.classList.add("open");
    this.inner = new EditorView({
      parent: cell,
      state: EditorState.create({
        doc: text,
        selection,
        extensions: [
          cellLanguage,
          helix.extensions(this.inNormal(), () => isNormal(this.view.state)),
          extensions,
          EditorView.contentAttributes.of(() => ({ "aria-label": t("table.cell") })),
          Prec.highest(
            keymap.of([
              { key: "Tab", run: () => this.step(1), shift: () => this.step(-1) },
              { key: "Enter", run: () => this.down() },
              { key: "ArrowDown", run: () => this.arrow(true) },
              { key: "ArrowUp", run: () => this.arrow(false) },
              { key: "ArrowRight", run: () => this.side(true) },
              { key: "ArrowLeft", run: () => this.side(false) },
              { key: "Escape", run: () => helix.escape() || this.leave(true) },
              { key: "ContextMenu", run: () => this.menuAtCaret() },
              { key: "Shift-F10", run: () => this.menuAtCaret() },
              { key: "Mod-a", run: () => this.selectNote() },
              { key: "Mod-Home", run: () => this.toEnd(false) },
              { key: "Mod-End", run: () => this.toEnd(true) },
              ...keys.map(({ key, run }) => ({ key, run: note(run) })),
            ]),
          ),
          EditorView.updateListener.of((update) => this.tell(update)),
        ],
      }),
    });
  }

  /** What the keys of Helix do in a cell, and not in the text of the note. */
  inNormal() {
    const line = (forward) => (view) => {
      collapse(view);
      if (!this.arrow(forward)) {
        runKey(standardKeymap, forward ? "ArrowDown" : "ArrowUp", view);
      }
    };
    const toEnd = (action) => () => {
      this.view.dispatch(CHANGES[action](this.view.state), { scrollIntoView: true });
      syncTables(this.view, true);
    };
    return {
      beyond: (forward) => this.beside(forward),
      up: line(false),
      down: line(true),
      first: toEnd("first"),
      last: toEnd("last"),
      undo: () => undo(this.view),
      redo: () => redo(this.view),
      /** The line under a cell is another row. */
      open: () => {
        const { row, column } = this.at;
        this.context.helix.go(false);
        this.addRow(row + 1, column);
      },
    };
  }

  close() {
    if (this.inner) {
      const { row, column } = this.at;
      this.inner.destroy();
      this.inner = null;
      this.at = null;
      const text = read(this.source).rows[row]?.[column];
      if (text !== undefined) {
        const cell = this.cell(row, column);
        cell.classList.remove("open");
        drawCell(cell, text);
        this.found.delete(`${row} ${column}`);
      }
    }
  }

  /** Writes to the note what changed in the open cell. */
  tell({ state, docChanged, selectionSet, transactions }) {
    if (this.writing || !(docChanged || selectionSet)) {
      return;
    }
    const { row, column } = this.at;
    const text = state.sliceDoc();
    const blank = text.length - text.trimStart().length;
    const { anchor, head } = state.selection.main;
    const event = ["input.type", "delete"].find((name) =>
      transactions.some((transaction) => transaction.isUserEvent(name)),
    );
    const cell = {
      row,
      column,
      anchor: Math.max(0, anchor - blank),
      head: Math.max(0, head - blank),
    };
    const source = docChanged ? write(this.source, row, column, text) : this.source;
    this.writing = true;
    this.dispatch(source, cell, docChanged ? (event ?? "input") : "select");
    this.writing = false;
  }

  dispatch(source, cell, userEvent) {
    const { state } = this.view;
    this.view.dispatch(change(state, tableAt(state, this.from), source, cell, userEvent), {
      scrollIntoView: true,
    });
  }

  /** Makes the table `source`, or takes it out when null, and goes to a cell of it. */
  edit(source, { row, column, anchor, head = 0 }) {
    if (source === null) {
      this.view.dispatch(without(tableAt(this.view.state, this.from)));
    } else {
      const whole = reach(source, row, column);
      const event = whole === this.source ? "select" : "input.table";
      this.dispatch(whole, { row, column, anchor, head }, event);
    }
    syncTables(this.view, true);
  }

  go(row, column, head, anchor = head) {
    this.edit(this.source, { row, column, anchor, head });
    return true;
  }

  leave(forward) {
    const { state } = this.view;
    this.view.dispatch(leave(state, tableAt(state, this.from), forward), { scrollIntoView: true });
    syncTables(this.view, true);
    return true;
  }

  addRow(row, column) {
    this.edit(insertRow(this.source, row), { row, column });
  }

  addColumn(column, row = 0) {
    this.edit(insertColumn(this.source, column), { row, column });
  }

  lengthOf(row, column) {
    return read(this.source).rows[row][column].length;
  }

  /** Tab: the next cell or the one before, and a new row after the last (FR-16). */
  step(by) {
    const place = this.at.row * this.columns + this.at.column + by;
    const row = Math.floor(place / this.columns);
    if (row === this.rows) {
      this.addRow(row, 0);
    } else if (place >= 0) {
      const column = place % this.columns;
      this.go(row, column, this.lengthOf(row, column), 0);
    }
    return true;
  }

  down() {
    const { row, column } = this.at;
    return row + 1 < this.rows
      ? this.go(row + 1, column, this.lengthOf(row + 1, column))
      : this.leave(true);
  }

  /** Up or down inside a cell of several lines, then to the next row. */
  arrow(forward) {
    const { main } = this.inner.state.selection;
    const moved = this.inner.moveVertically(main, forward);
    const now = this.inner.coordsAtPos(main.head);
    const then = this.inner.coordsAtPos(moved.head);
    if (!main.empty || !now || !then || Math.abs(then.top - now.top) > (now.bottom - now.top) / 2) {
      return false;
    }
    const row = this.at.row + (forward ? 1 : -1);
    return row < 0 || row >= this.rows
      ? this.leave(forward)
      : this.goUnder(row, this.at.column, now.left, forward);
  }

  /** Goes to a cell from over or under it, at `x` on screen. */
  goUnder(row, column, x, forward) {
    const cell = this.cell(row, column);
    const range = document.createRange();
    range.selectNodeContents(cell);
    const line = [...range.getClientRects()].at(forward ? 0 : -1);
    return this.go(row, column, line ? offsetAt(cell, x, (line.top + line.bottom) / 2) : 0);
  }

  columnAt(x) {
    const cells = [...this.body.rows[0].cells];
    const over = cells.findIndex((cell) => x < cell.getBoundingClientRect().right);
    return over < 0 ? cells.length - 1 : over;
  }

  enter(x, forward) {
    this.goUnder(forward ? 0 : this.rows - 1, this.columnAt(x), x, forward);
  }

  goAt(x, y) {
    const row = [...this.body.rows].findIndex((line) => {
      const { top, bottom } = line.getBoundingClientRect();
      return top <= y && y < bottom;
    });
    return row >= 0 && this.goUnder(row, this.columnAt(x), x, true);
  }

  /** Left and right go on to the cell beside at the ends of the text. */
  side(forward) {
    const { doc, selection } = this.inner.state;
    const { main } = selection;
    if (!main.empty || main.head !== (forward ? doc.length : 0)) {
      return false;
    }
    return this.beside(forward);
  }

  beside(forward) {
    const place = this.at.row * this.columns + this.at.column + (forward ? 1 : -1);
    if (place < 0 || place >= this.rows * this.columns) {
      return this.leave(forward);
    }
    const row = Math.floor(place / this.columns);
    const column = place % this.columns;
    return this.go(row, column, forward ? 0 : this.lengthOf(row, column));
  }

  /** Ctrl+A takes the cell, and when it has it already, the note. */
  selectNote() {
    const { doc, selection } = this.inner.state;
    const { main } = selection;
    if (main.to - main.from < doc.length) {
      return false;
    }
    const { view } = this;
    view.dispatch({
      selection: { anchor: 0, head: view.state.doc.length },
      userEvent: "select",
    });
    syncTables(view, true);
    return true;
  }

  /** Ctrl+Home and Ctrl+End are the note's, from a cell too. */
  toEnd(forward) {
    const anchor = forward ? this.view.state.doc.length : 0;
    this.view.dispatch({ selection: { anchor }, userEvent: "select", scrollIntoView: true });
    syncTables(this.view, true);
    return true;
  }

  /** Goes to `cell`, where the pointer is, unless it is open already. */
  goTo({ clientX, clientY }, { row, column }) {
    if (!this.isOpen({ row, column })) {
      this.go(row, column, offsetAt(this.cell(row, column), clientX, clientY));
    }
  }

  press(event) {
    const cell = this.cellOf(event);
    if (!cell || this.isOpen(cell)) {
      return;
    }
    event.preventDefault();
    if (event.button !== 0) {
      return;
    }
    if (event.ctrlKey) {
      const { row, column } = cell;
      const offset = offsetAt(this.cell(row, column), event.clientX, event.clientY);
      const address = linkAt(cellState(read(this.source).rows[row][column]), offset);
      if (address !== null) {
        this.context.openLink(address);
        return;
      }
    }
    this.goTo(event, cell);
    this.drag();
  }

  /** Selects in the cell just opened while the button is held. */
  drag() {
    const { inner } = this;
    const { anchor } = inner.state.selection.main;
    const move = (event) => {
      if (event.buttons !== 1 || this.inner !== inner) {
        window.removeEventListener("pointermove", move);
        return;
      }
      const head = inner.posAtCoords({ x: event.clientX, y: event.clientY }, false);
      inner.dispatch({ selection: { anchor, head }, userEvent: "select" });
    };
    window.addEventListener("pointermove", move);
  }

  menuAtCaret() {
    const caret = this.inner.coordsAtPos(this.inner.state.selection.main.head);
    this.menu({ x: caret.left, y: caret.bottom + 4 });
    return true;
  }

  /** What can be done from the open cell (FR-18). */
  menu(place) {
    const { t, menu } = this.context;
    const { row, column } = this.at;
    const { source } = this;
    const sides = (side) => this.edit(align(source, column, side), { row, column });
    const run = {
      row_above: () => this.addRow(row, column),
      row_below: () => this.addRow(row + 1, column),
      column_left: () => this.addColumn(column, row),
      column_right: () => this.addColumn(column + 1, row),
      align: () => menu.show(alignMenuOf(t, read(source).sides[column]), place, sides),
      delete_row: () =>
        this.edit(removeRow(source, row), { row: Math.min(row, this.rows - 2), column }),
      delete_column: () =>
        this.edit(removeColumn(source, column), {
          row,
          column: Math.min(column, this.columns - 2),
        }),
    };
    menu.show(tableMenuOf(t), place, (action) => run[action]());
  }
}

/** A table, for the library. */
class TableWidget extends WidgetType {
  constructor(source, context) {
    super();
    this.source = source;
    this.context = context;
  }

  eq(other) {
    return other.source === this.source;
  }

  toDOM(view) {
    const table = new DrawnTable(view, this.source, this.context);
    table.dom.notebookTable = table;
    drawnIn(view).tables.add(table);
    return table.dom;
  }

  updateDOM(dom, view) {
    const table = dom.notebookTable;
    if (table?.view !== view) {
      return false;
    }
    table.draw(this.source);
    return true;
  }

  destroy(dom) {
    const table = dom.notebookTable;
    drawnIn(table.view).tables.delete(table);
    table.close();
  }

  get estimatedHeight() {
    return this.source.split("\n").length * ROW;
  }

  ignoreEvent() {
    return true;
  }
}

/**
 * Draws the tables of a note.
 * @param {{ t: (key: string) => string, menu: import("./menu.js").Menu,
 *   openLink: (address: string) => void, extensions: unknown,
 *   helix: import("./helix.js").Helix,
 *   keys: { key: string, run: (view: EditorView) => boolean }[] } | null} context what
 *   an open cell is made with, and the note's own keys that work in it too;
 *   null in a note that is only to be read
 */
export function drawnTables(context) {
  return [
    EditorView.decorations.compute([tables], (state) =>
      Decoration.set(
        state
          .field(tables)
          .filter(({ draft }) => !draft)
          .map(({ from, to }) =>
            Decoration.replace({
              widget: new TableWidget(state.sliceDoc(from, to), context),
              block: true,
            }).range(from, to),
          ),
      ),
    ),
    // Told before the page changes, when the focus is still where it was.
    ViewPlugin.define((view) => ({
      update: () => {
        drawnIn(view).focus = hasFocus(view);
      },
    })),
    EditorView.updateListener.of(({ view }) => {
      if (context) {
        syncTables(view, drawnIn(view).focus);
      }
    }),
  ];
}
