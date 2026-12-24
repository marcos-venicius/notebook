import assert from "node:assert/strict";
import { test } from "node:test";
import { alignMenuOf, besideLine, menuOf, placed, tableMenuOf, tabMenuOf } from "./menu.js";

const t = (key) => key;
const offered = (entry) =>
  menuOf(t, entry).map((group) =>
    group.map(({ label, action, keys }) => `${label} ${action} ${keys}`),
  );

test("on a note", () => {
  assert.deepEqual(offered({ folder: false }), [
    ["manager.open open Enter", "manager.rename rename F2", "private.lock lock Alt+L"],
    ["manager.delete delete Delete"],
  ]);
});

test("on a locked note, and on a tab", () => {
  const unlock = { label: "private.unlock", action: "lock", keys: "Alt+L" };
  assert.deepEqual(menuOf(t, { folder: false, locked: true })[0][2], unlock);
  assert.deepEqual(tabMenuOf(t, { locked: true }), [[unlock]]);
  assert.deepEqual(tabMenuOf(t, { locked: false }), [[{ ...unlock, label: "private.lock" }]]);
});

test("on a folder", () => {
  assert.deepEqual(offered({ folder: true }), [
    ["manager.new_note_here new_note a", "manager.new_folder_here new_folder d"],
    ["manager.rename rename F2"],
    ["manager.delete delete Delete"],
  ]);
});

test("on the empty area", () => {
  assert.deepEqual(offered(null), [
    ["manager.new_note new_note a", "manager.new_folder new_folder d"],
  ]);
});

test("a menu stays in the window", () => {
  assert.equal(placed(10, 50, 100), 10);
  assert.equal(placed(50, 50, 100), 50);
  assert.equal(placed(51, 50, 100), 1);
  assert.equal(placed(30, 90, 100), 0);
});

test("on a cell of a table", () => {
  const all = tableMenuOf(t).map((group) => group.map(({ label, action }) => `${label} ${action}`));
  assert.deepEqual(all, [
    [
      "table.row_above row_above",
      "table.row_below row_below",
      "table.column_left column_left",
      "table.column_right column_right",
    ],
    ["table.align align"],
    ["table.delete_row delete_row", "table.delete_column delete_column"],
  ]);
  assert.ok(tableMenuOf(t).every((group) => group.every(({ keys }) => keys === "")));
});

test("the sides of a column, with its own marked", () => {
  const sides = (side) =>
    alignMenuOf(t, side).map((group) =>
      group.map(({ label, action, keys }) => `${label} ${action} ${keys}`),
    );
  assert.deepEqual(sides("center"), [
    ["table.left left ", "table.center center ✓", "table.right right "],
  ]);
});

test("the menu of blocks goes under the line, or over it", () => {
  const line = { top: 40, bottom: 60 };
  assert.equal(besideLine(line, 34, 100), 66);
  assert.equal(besideLine(line, 35, 100), 0);
  assert.equal(besideLine(line, 30, 90), 4);
});
