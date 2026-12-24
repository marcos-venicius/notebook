import assert from "node:assert/strict";
import { test } from "node:test";

import { EditorState, history, redo, undo } from "../vendor/codemirror.js";
import { noteLanguage } from "./note.js";
import { note, shown } from "./support.test.js";
import {
  align,
  cellPlaces,
  change,
  endDraft,
  eraseBeside,
  insertColumn,
  insertRow,
  leave,
  locate,
  newTable,
  openCell,
  placeOf,
  reach,
  read,
  removeColumn,
  removeRow,
  tableAt,
  tableRules,
  tables,
  without,
  write,
} from "./table.js";

const lines = (...all) => all.join("\n");
const T = lines("| a | b |", "|---|---|", "| 1 | 2 |");

/** A note with tables, its caret or selection where the `¦` are. */
function withTables(text) {
  const [before, inside, after] = text.split("¦");
  const state = note("|", tableRules);
  const doc = before + (inside ?? "") + (after ?? "");
  const anchor = inside === undefined ? 0 : before.length;
  const head = after === undefined ? anchor : anchor + inside.length;
  return state.update({ changes: { from: 0, insert: doc }, selection: { anchor, head } }).state;
}

const marked = (state) => {
  const { anchor, head } = state.selection.main;
  const [from, to] = [Math.min(anchor, head), Math.max(anchor, head)];
  const text = state.sliceDoc();
  return `${text.slice(0, from)}¦${from === to ? "" : `${text.slice(from, to)}¦`}${text.slice(to)}`;
};

const type = (state, text, userEvent = "input.type") => {
  const { head } = state.selection.main;
  const spec = {
    changes: { from: head, insert: text },
    selection: { anchor: head + text.length },
    userEvent,
  };
  return state.update(spec).state;
};

test("reads the cells and the side of each column", () => {
  const cases = [
    [
      T,
      [
        ["a", "b"],
        ["1", "2"],
      ],
      ["left", "left"],
    ],
    [
      lines("a|b", ":-|:-:", "1|2"),
      [
        ["a", "b"],
        ["1", "2"],
      ],
      ["left", "center"],
    ],
    [lines("  |a |  b|  ", "|-:|-|"), [["a", "b"]], ["right", "left"]],
    [lines("| a |", "|---|", "solto", "|"), [["a"], ["solto"], [""]], ["left"]],
    [lines("| a \\| b |", "|---|", "| \\\\|"), [["a | b"], ["\\\\"]], ["left"]],
    [
      lines("|a b||", "|-|:-:|", "|  |\t|"),
      [
        ["a b", ""],
        ["", ""],
      ],
      ["left", "center"],
    ],
    [
      lines("| a |", "| --: |", "| 1 | 2 | 3 |", "| 4 |"),
      [
        ["a", "", ""],
        ["1", "2", "3"],
        ["4", "", ""],
      ],
      ["right", "left", "left"],
    ],
  ];
  for (const [source, rows, sides] of cases) {
    assert.deepEqual(read(source), { rows, sides }, source);
  }
});

test("finds the cell a place is in", () => {
  const cell = (row, column, offset) => ({ row, column, offset });
  const cases = [
    [T, 0, cell(0, 0, 0)],
    [T, 2, cell(0, 0, 0)],
    [T, 3, cell(0, 0, 1)],
    [T, 4, cell(0, 0, 1)],
    [T, 5, cell(0, 1, 0)],
    [T, 9, cell(0, 1, 1)],
    [T, 10, cell(0, 0, 0)],
    [T, 12, cell(0, 0, 0)],
    [T, 16, cell(0, 1, 0)],
    [T, 19, cell(0, 1, 0)],
    [T, 20, cell(1, 0, 0)],
    [T, 23, cell(1, 0, 1)],
    [T, 29, cell(1, 1, 1)],
    [lines("| a\\|bc |", "|---|"), 2, cell(0, 0, 0)],
    [lines("| a\\|bc |", "|---|"), 5, cell(0, 0, 2)],
    [lines("| a\\|bc |", "|---|"), 7, cell(0, 0, 4)],
    [lines("| a |", "|---|", "|"), 12, cell(1, 0, 0)],
    [lines("| a |", "|---|", "|"), 13, cell(1, 0, 0)],
    [lines("||", "|-|"), 1, cell(0, 0, 0)],
  ];
  for (const [source, at, found] of cases) {
    assert.deepEqual(locate(source, at), found, `${source} ${at}`);
  }
});

test("places the caret in a cell", () => {
  assert.equal(placeOf(T, { row: 0, column: 0, offset: 0 }), 2);
  assert.equal(placeOf(T, { row: 0, column: 1, offset: 1 }), 7);
  assert.equal(placeOf(T, { row: 1, column: 0, offset: 0 }), 22);
  assert.equal(placeOf(T, { row: 1, column: 1, offset: 9 }), 27);
  const piped = lines("| a\\|bc |", "|---|", "|  |");
  assert.equal(placeOf(piped, { row: 0, column: 0, offset: 1 }), 3);
  assert.equal(placeOf(piped, { row: 0, column: 0, offset: 2 }), 5);
  assert.equal(placeOf(piped, { row: 1, column: 0, offset: 0 }), 18);
});

test("writes a cell and leaves the rest as it was", () => {
  const cases = [
    [T, 1, 1, "x", lines("| a | b |", "|---|---|", "| 1 | x |")],
    [T, 0, 0, " x  y ", lines("| x  y | b |", "|---|---|", "| 1 | 2 |")],
    [T, 1, 0, "", lines("| a | b |", "|---|---|", "|  | 2 |")],
    [T, 1, 0, "x|y\n z", lines("| a | b |", "|---|---|", "| x\\|y z | 2 |")],
    [T, 1, 0, "x \n \n  z", lines("| a | b |", "|---|---|", "| x z | 2 |")],
    [lines("|a|", "|-|"), 0, 0, "", lines("|  |", "|-|")],
    [lines("| a | b", "-|-"), 0, 0, "c", lines("| c | b |", "-|-")],
    [lines("a | b |", "-|-"), 0, 0, "c", lines("| c | b |", "-|-")],
    [lines("a |\\|", "-|-"), 0, 0, "c", lines("| c |\\| |", "-|-")],
    [T, 1, 0, "x\\|y", lines("| a | b |", "|---|---|", "| x\\|y | 2 |")],
    [lines("| a    |", "|---|"), 0, 0, "bc", lines("| bc    |", "|---|")],
    [lines("|a|", "|-|"), 0, 0, "b\\", lines("|b\\ |", "|-|")],
    [lines("|a|", "|-|"), 0, 0, "b", lines("|b|", "|-|")],
    [lines("| a |", "|-|"), 0, 0, "b\\", lines("| b\\ |", "|-|")],
    [lines("||", "|-|"), 0, 0, "b", lines("| b |", "|-|")],
    [lines("a | b", "--|--"), 0, 0, "", lines("|  | b |", "--|--")],
    [lines("  a|b\\|", "--|--"), 0, 1, "c", lines("  | a|c |", "--|--")],
    [lines("| a |", "|-|", "solto"), 1, 0, "b", lines("| a |", "|-|", "| b |")],
    [lines("| a | b |", "|-|-|", "| 1 |"), 1, 1, "x", lines("| a | b |", "|-|-|", "| 1 | x |")],
    [
      lines("| a |", "|-|", "| 1 | 2 | 3 |"),
      0,
      2,
      "x",
      lines("| a |  | x |", "|-| --- | --- |", "| 1 | 2 | 3 |"),
    ],
  ];
  for (const [source, row, column, text, wanted] of cases) {
    assert.equal(write(source, row, column, text), wanted, `${source} ${text}`);
  }
});

test("gives a row the cell it had not", () => {
  assert.equal(reach(T, 1, 1), T);
  assert.equal(reach(T, 0, 1), T);
  const wide = lines("| a |", "|-|", "| 1 | 2 |");
  assert.equal(reach(wide, 1, 1), wide);
  const short = lines("a | b | c", "--|--|--", "1", "|");
  assert.equal(reach(short, 1, 0), short);
  assert.equal(reach(short, 1, 2), lines("a | b | c", "--|--|--", "| 1 |  |  |", "|"));
  assert.equal(reach(short, 2, 0), lines("a | b | c", "--|--|--", "1", "|  |"));
});

test("adds a row", () => {
  assert.equal(insertRow(T, 1), lines("| a | b |", "|---|---|", "|  |  |", "| 1 | 2 |"));
  assert.equal(insertRow(T, 2), lines(T, "|  |  |"));
  assert.equal(insertRow(T, 0), lines("|  |  |", "|---|---|", "| a | b |", "| 1 | 2 |"));
  assert.equal(insertRow(lines("  | a |", "  |-|"), 1), lines("  | a |", "  |-|", "  |  |"));
});

test("takes a row out", () => {
  const three = lines(T, "| 3 | 4 |");
  assert.equal(removeRow(three, 1), lines("| a | b |", "|---|---|", "| 3 | 4 |"));
  assert.equal(removeRow(three, 2), T);
  assert.equal(removeRow(three, 0), lines("| 1 | 2 |", "|---|---|", "| 3 | 4 |"));
  assert.equal(removeRow(lines("| a |", "|---|"), 0), null);
  assert.equal(removeRow(lines("| a | b |", "|-|-|", "1"), 0), lines("| 1 |  |", "|-|-|"));
  assert.equal(removeRow(lines("| a |", "|-|", "| 1 | 2 |"), 0), lines("| 1 | 2 |", "|-| --- |"));
});

test("adds a column", () => {
  assert.equal(insertColumn(T, 0), lines("|  | a | b |", "| --- |---|---|", "|  | 1 | 2 |"));
  assert.equal(insertColumn(T, 1), lines("| a |  | b |", "|---| --- |---|", "| 1 |  | 2 |"));
  assert.equal(insertColumn(T, 2), lines("| a | b |  |", "|---|---| --- |", "| 1 | 2 |  |"));
  const uneven = lines("a | b", "--|--", "1", "| 1 | 2 | 3 |");
  assert.equal(
    insertColumn(uneven, 2),
    lines("| a | b |  |", "| --|-- | --- |", "1", "| 1 | 2 |  | 3 |"),
  );
  assert.equal(
    insertColumn(uneven, 3),
    lines("| a | b |  |  |", "| --|-- | --- | --- |", "1", "| 1 | 2 | 3 |  |"),
  );
});

test("takes a column out", () => {
  assert.equal(removeColumn(T, 0), lines("| b |", "|---|", "| 2 |"));
  assert.equal(removeColumn(T, 1), lines("| a |", "|---|", "| 1 |"));
  assert.equal(removeColumn(lines("| a |", "|-|", "| 1 |"), 0), null);
  assert.equal(
    removeColumn(lines("a | b", "--|--", "1", "|"), 0),
    lines("| b |", "|-- |", "|  |", "|"),
  );
  assert.equal(removeColumn(lines("a | b", "--|--", "1"), 1), lines("| a |", "| --|", "1"));
  assert.equal(
    removeColumn(lines("| a |", "|-|", "| 1 | 2 |"), 0),
    lines("|  |", "| --- |", "| 2 |"),
  );
});

test("sets the side of a column", () => {
  const dashes = (source) => source.split("\n")[1];
  assert.equal(dashes(align(T, 0, "center")), "|:---:|---|");
  assert.equal(dashes(align(T, 1, "right")), "|---|---:|");
  assert.equal(dashes(align(align(T, 1, "right"), 1, "left")), "|---|---|");
  assert.equal(
    align(lines("| a |", "|-|", "| 1 | 2 |"), 1, "right"),
    lines("| a |  |", "|-| ---: |", "| 1 | 2 |"),
  );
});

test("a new table has a header and an empty row", () => {
  assert.equal(newTable(), lines("|  |  |", "| --- | --- |", "|  |  |"));
});

const placed = (state) => state.field(tables).map(({ from, to }) => state.sliceDoc(from, to));

test("finds the tables of a note, but those in quotes, lists and code", () => {
  const found = placed(withTables(`um\n${T}\n\n  | x |\n  |---|\n# fim\n`));
  assert.deepEqual(found, [T, lines("  | x |", "  |---|")]);
  for (const text of ["> | a |\n> |---|", "- | a |\n  |---|", "```\n| a |\n|---|\n```", "| a |"]) {
    assert.deepEqual(placed(withTables(text)), [], text);
  }
  const opened = EditorState.create({ doc: T, extensions: [tableRules] });
  assert.deepEqual(opened.field(tables), []);
  assert.deepEqual(note(`${T.replaceAll("|", "¦")}|`, [tableRules]).field(tables), []);
});

test("a table there from the start is not a draft", () => {
  const { doc } = withTables(T);
  const state = note("|", [tableRules]).update({ changes: { from: 0, insert: doc } }).state;
  assert.deepEqual(state.field(tables), [{ from: 0, to: T.length, draft: false }]);
  assert.equal(tableAt(state, 0).to, T.length);
  assert.equal(tableAt(state, T.length).from, 0);
  assert.equal(tableAt(type(withTables(`${T}\n\n¦`), "x"), T.length + 1), null);
});

test("knows the open cell from the selection", () => {
  const open = (text) => {
    const cell = openCell(withTables(text));
    return cell && [cell.row, cell.column, cell.anchor, cell.head];
  };
  assert.deepEqual(open(T.replace("1", "1¦")), [1, 0, 1, 1]);
  assert.deepEqual(open(`x\n${T.replace("b", "¦b¦")}`), [0, 1, 0, 1]);
  assert.equal(open(T.replace("a | b", "¦a | b¦")), null);
  assert.equal(open(T.replace("a", "¦a").replace("1", "1¦")), null);
  assert.equal(open(`x¦\n${T}`), null);
  assert.equal(open(`¦x\n${T.replace("a", "a¦")}`), null);
  assert.equal(open(`${T.replace("2", "¦2")}\n\n¦`), null);
  assert.deepEqual(open("¦a¦ | b\n--|--"), [0, 0, 0, 1]);
  assert.deepEqual(open("a | b\n--|--\n1 | ¦2¦"), [1, 1, 0, 1]);
  const last = withTables("a | b\n--|--\n1 | 2").update({ selection: { anchor: 17, head: 16 } });
  assert.equal(openCell(last.state).anchor, 1);
  const backwards = withTables(T).update({ selection: { anchor: 3, head: 2 } }).state;
  assert.equal(openCell(backwards).anchor, 1);
  assert.equal(openCell(backwards).head, 0);
  assert.deepEqual(openCell(backwards).table, { from: 0, to: T.length, draft: false });
  const after = withTables(`${T.replace("2", "¦2")}\n\nfim`);
  assert.equal(
    openCell(after.update({ selection: { anchor: T.length + 2, head: 2 } }).state),
    null,
  );
});

test("changes a table with the selection in a cell", () => {
  const state = withTables(`x\n${T}\n¦`);
  const [table] = state.field(tables);
  const next = state.update(
    change(state, table, write(T, 1, 0, "oi"), { row: 1, column: 0, anchor: 0, head: 2 }),
  ).state;
  assert.equal(marked(next), `x\n${T.replace("1", "¦oi¦")}\n`);
  const part = change(state, table, write(T, 1, 0, "oi"), {
    row: 1,
    column: 0,
    anchor: 1,
    head: 2,
  });
  assert.equal(marked(state.update(part).state), `x\n${T.replace("1", "o¦i¦")}\n`);
  assert.equal(without(table).userEvent, "delete");
  const only = change(state, table, T, { row: 0, column: 1, head: 1 }, "select");
  assert.deepEqual(only.changes, []);
  assert.equal(only.userEvent, "select");
  assert.equal(marked(state.update(only).state), `x\n${T.replace("b", "b¦")}\n`);
  assert.equal(change(state, table, T, { row: 0, column: 0, head: 0 }).userEvent, "input");
  const shorter = change(state, table, write(T, 1, 0, ""), { row: 1, column: 0, head: 0 });
  assert.equal(state.update(shorter).state.sliceDoc(), `x\n${T.replace("1", "")}\n`);
  assert.equal(marked(state.update(without(table)).state), "x\n¦\n");
});

test("an edit of a table is not undone by the rules beside it", () => {
  const state = withTables(`${T.replace("2", "2¦")}\nx: y\n`);
  const [table] = state.field(tables);
  const source = state.sliceDoc(table.from, table.to);
  const more = change(state, table, insertRow(source, 3), { row: 3, column: 0, head: 0 });
  assert.equal(state.update(more).state.sliceDoc(), `${T}\nx: y\n|  |  |\n`);
  const last = withTables(`${T}\n\nfim`);
  const added = change(last, last.field(tables)[0], insertRow(T, 2), {
    row: 2,
    column: 0,
    head: 0,
  });
  assert.equal(last.update(added).state.sliceDoc(), `${T}\n|  |  |\n\nfim`);
});

test("leaves a table, making a line when there is none", () => {
  const out = (text, forward) => {
    const state = withTables(text);
    return marked(state.update(leave(state, state.field(tables)[0], forward)).state);
  };
  assert.equal(out(`um\n${T}\n\nfim`, true), `um\n${T}\n¦\nfim`);
  assert.equal(out(`um\n${T}\n\nfim`, false), `um¦\n${T}\n\nfim`);
  assert.equal(out(T, true), `${T}\n¦`);
  assert.equal(out(T, false), `¦\n${T}`);
  const state = withTables(T);
  const [table] = state.field(tables);
  assert.equal(leave(state, table, true).userEvent, "input");
  const wide = withTables(`${T}\n`);
  assert.equal(leave(wide, wide.field(tables)[0], true).userEvent, "select");
});

test("a table typed by hand is text until the caret leaves it", () => {
  let state = withTables("¦");
  const start = lines("| a | b |", "|---|---|");
  for (const char of start) {
    state = type(state, char);
  }
  assert.deepEqual(state.field(tables), [{ from: 0, to: start.length, draft: true }]);
  assert.equal(tableAt(state, 0), null);
  assert.equal(openCell(state), null);
  const moved = state.update({ selection: { anchor: 0 }, userEvent: "select" }).state;
  assert.equal(moved.field(tables)[0].draft, true);
  assert.equal(type(state, "\n").field(tables)[0].draft, false);
  const above = type(withTables("¦"), `um\n${T}`, "input.paste");
  assert.equal(above.field(tables)[0].draft, true);
  assert.equal(above.update({ selection: { anchor: 0 } }).state.field(tables)[0].draft, false);
  const again = above.update({ selection: { anchor: 0 } }).state;
  assert.equal(again.update({ selection: { anchor: 9 } }).state.field(tables)[0].draft, false);
  assert.equal(type(withTables("¦"), T, "input.table").field(tables)[0].draft, false);
  assert.equal(type(withTables("¦"), T, "move").field(tables)[0].draft, false);
  const made = { changes: { from: 2, insert: "x" }, userEvent: "input.table" };
  assert.equal(state.update(made).state.field(tables)[0].draft, false);
  assert.equal(type(withTables(T.replace("1", "1¦")), "2").field(tables)[0].draft, false);
  // Another table stays as it is.
  const two = type(withTables(`${T}\n\n¦\n\n${T}`), T);
  assert.deepEqual(
    two.field(tables).map(({ draft }) => draft),
    [false, true, false],
  );
});

test("a selection that does not change the tables keeps them", () => {
  const state = withTables(`${T}\n\n¦x`);
  const next = state.update({ selection: { anchor: 0 } }).state;
  assert.equal(next.field(tables), state.field(tables));
});

test("Enter at the end of a table being typed starts its next row", () => {
  const typed = type(withTables("¦"), T);
  const next = typed.update(endDraft(typed)).state;
  assert.equal(marked(next), `${T}\n| ¦ |  |`);
  assert.equal(next.field(tables)[0].draft, false);
  assert.equal(endDraft(withTables(`${T}¦`)), null);
  const inside = typed.update({ selection: { anchor: 3 } }).state;
  assert.equal(endDraft(inside), null);
  assert.equal(endDraft(typed.update({ selection: { anchor: 0, head: T.length } }).state), null);
});

test("Backspace and Delete beside a table go to it", () => {
  const press = (text, forward) => {
    const state = withTables(text);
    const spec = eraseBeside(state, forward);
    return spec && marked(state.update(spec).state);
  };
  assert.equal(press(`${T}\n¦`, false), `${T}¦\n`);
  assert.equal(press(`${T}\n¦# x`, false), `${T}¦\n# x`);
  assert.equal(press(`${T}\n\n¦x`, false), `${T}\n¦\nx`);
  assert.equal(press(`${T}\n\n¦`, false), null);
  assert.equal(press(`${T}\n\n\n¦x`, false), null);
  assert.equal(press(`${T}\n\nx¦`, false), null);
  assert.equal(press(`${T}\n#¦ x`, false), null);
  assert.equal(press(`${T}\n# y\n¦x`, false), null);
  assert.equal(press(`${T}\n\n¦x¦`, false), null);
  assert.equal(press("¦x", false), null);
  assert.equal(press("\n¦x", false), null);
  assert.equal(press(`x¦\n${T}`, true), `x\n¦${T}`);
  assert.equal(press(`¦x\n${T}`, true), null);
  assert.equal(press(`¦\n${T}`, true), null);
  assert.equal(press(`x¦\n\n${T}`, true), null);
  assert.equal(press(`¦x¦\n${T}`, true), null);
  assert.equal(press("x¦", true), null);
  const spec = eraseBeside(withTables(`${T}\n¦`), false);
  assert.equal(spec.userEvent, "select");
});

test("what is typed or joined beside a table stays out of it", () => {
  assert.equal(marked(type(withTables(`${T}\n¦`), "x")), `${T}\n\nx¦`);
  assert.equal(marked(type(withTables(`${T}\n¦\nfim`), "x")), `${T}\n\nx¦\nfim`);
  assert.equal(marked(type(withTables(`${T}\n¦`), "# x")), `${T}\n# x¦`);
  assert.equal(marked(type(withTables(`${T}\n\n¦`), "x")), `${T}\n\nx¦`);
  assert.equal(marked(type(withTables(`um¦\n${T}`), "x")), `umx¦\n${T}`);
  assert.equal(marked(type(withTables(`${T}\n¦`), "x", "input.paste")), `${T}\n\nx¦`);
  assert.equal(marked(type(withTables(`${T}\n¦`), "x", "other")), `${T}\nx¦`);
  assert.equal(marked(type(withTables(`${T}¦`), "x")), `${T}\n\nx¦`);
  assert.equal(marked(type(withTables(`${T}\n¦\n\n${T}`), "# x")), `${T}\n# x¦\n\n${T}`);
  assert.equal(marked(type(withTables(`${T}\n¦\n\n${T}`), "x")), `${T}\n\nx¦\n\n${T}`);
  const erase = (text, from, to, userEvent = "delete") =>
    withTables(text).update({ changes: { from, to }, userEvent }).state.sliceDoc();
  const end = T.length;
  assert.equal(erase(`${T}\n\nfim`, end, end + 1), `${T}\n\nfim`);
  assert.equal(erase(`${T}\n\nfim`, end, end + 2), `${T}\n\nfim`);
  assert.equal(erase(`${T}\n\nfim`, end, end + 5), T);
  assert.equal(erase(`um\n${T}`, 2, 3), `um\n${T}`);
  assert.equal(erase(`um\n${T}`, 0, 3), T);
  assert.equal(erase(`um\n${T}`, 2, 3, "other"), `um${T}`);
  assert.equal(erase(`${T}\n\nfim`, end, end + 1, "move.drop"), `${T}\n\nfim`);
  // Changes to the table itself, or taking all of it, are left alone.
  assert.equal(erase(`um\n${T}\nfim: x`, 2, 6), `um | b |\n${T.slice(10)}\nfim: x`);
  assert.equal(erase(`um\n${T}`, 0, 3 + end), "");
  // A draft is text.
  const draft = type(withTables("¦"), T);
  assert.equal(type(draft, " x").sliceDoc(), `${T} x`);
});

test("two tables are kept apart at once, and undone together", () => {
  const state = EditorState.create({
    doc: `${T}\n\nx\n\n${T}`,
    extensions: [noteLanguage, tableRules, history()],
  });
  const joined = state.update({
    changes: [
      { from: T.length, to: T.length + 1 },
      { from: T.length + 3, to: T.length + 5 },
    ],
    userEvent: "delete",
  }).state;
  assert.equal(joined.sliceDoc(), `${T}\n\nx\n${T}`);
  let last = joined;
  const run = (command) => command({ state: last, dispatch: (tr) => (last = tr.state) });
  run(undo);
  assert.equal(last.sliceDoc(), state.sliceDoc());
  run(redo);
  assert.equal(last.sliceDoc(), joined.sliceDoc());
});

test("a selection takes whole tables, unless it is in one cell", () => {
  const select = (text, anchor, head) =>
    marked(withTables(text).update({ selection: { anchor, head } }).state);
  const doc = `um\n${T}\n\nfim`;
  const from = 3;
  const to = 3 + T.length;
  assert.equal(select(doc, 0, 10), `¦um\n${T}¦\n\nfim`);
  assert.equal(select(doc, to + 3, 10), `um\n¦${T}\n\nf¦im`);
  assert.equal(select(doc, 10, 0), `¦um\n${T}¦\n\nfim`);
  assert.equal(select(doc, 10, to + 3), `um\n¦${T}\n\nf¦im`);
  assert.equal(select(doc, 5, 9), `um\n¦${T}¦\n\nfim`);
  assert.equal(select(doc, 9, 5), `um\n¦${T}¦\n\nfim`);
  assert.equal(select(doc, 5, 6), `um\n${T.replace("a", "¦a¦")}\n\nfim`);
  assert.equal(select(doc, 0, 2), `¦um¦\n${T}\n\nfim`);
  assert.equal(select(doc, 7, 7), `um\n${T.replace(" | b", " ¦| b")}\n\nfim`);
  const state = withTables(doc);
  const whole = state.update({ selection: { anchor: 0, head: 10 } }).state.selection.main;
  assert.deepEqual([whole.anchor, whole.head], [0, to]);
  const back = state.update({ selection: { anchor: to + 3, head: 10 } }).state.selection.main;
  assert.deepEqual([back.anchor, back.head], [to + 3, from]);
  assert.equal(shown(state.update({ selection: { anchor: 0 } }).state)[0], "|");
});

test("where the text of each cell is", () => {
  const source = "| ab | c\n|---|---|\n|  | d |";
  assert.deepEqual(
    cellPlaces(source).map(({ from, to }) => [from, source.slice(from, to)]),
    [
      [2, "ab"],
      [7, "c"],
      [21, ""],
      [24, "d"],
    ],
  );
});
