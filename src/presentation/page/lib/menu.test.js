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
    ["manager.open open Enter", "manager.rename rename F2", "private.lock lock "],
    ["manager.delete delete Delete"],
  ]);
});

test("on a private note", () => {
  const unlock = { label: "private.unlock", action: "lock", keys: "" };
  assert.deepEqual(menuOf(t, { folder: false, locked: true })[0][2], unlock);
});

/** A tab in the notes folder, but for what `other` says. */
const tab = (other = {}) => ({
  path: "a.md",
  folder: "",
  locked: false,
  modified: false,
  ...other,
});
const greyed = (list, index) =>
  tabMenuOf(t, list, index, "Ctrl+W")
    .flat()
    .filter(({ disabled }) => disabled)
    .map(({ action }) => action);

test("on a tab", () => {
  const list = [tab(), tab({ locked: true }), tab()];
  const item = (action, keys = "") => ({
    label: `tabs.menu.${action}`,
    action,
    keys,
    disabled: false,
  });
  const lock = { label: "private.unlock", action: "lock", keys: "", disabled: false };
  assert.deepEqual(tabMenuOf(t, list, 1, "Ctrl+W"), [
    [item("this", "Ctrl+W"), item("others"), item("right"), item("left"), item("all")],
    [lock],
  ]);
  assert.equal(tabMenuOf(t, list, 0, "Ctrl+W")[1][0].label, "private.lock");
});

test("on a tab, what would do nothing is greyed", () => {
  const list = [tab(), tab(), tab({ path: null })];
  assert.deepEqual(greyed(list, 0), ["left"]);
  assert.deepEqual(greyed(list, 1), []);
  assert.deepEqual(greyed(list, 2), ["right", "lock"]);
  assert.deepEqual(greyed([tab()], 0), ["others", "right", "left"]);
});

test("the only tab closes unless it is a new note with nothing in it", () => {
  const only = (other) => greyed([tab({ path: null, ...other })], 0);
  assert.deepEqual(only({}), ["this", "others", "right", "left", "all", "lock"]);
  const closes = ["others", "right", "left", "lock"];
  assert.deepEqual(only({ modified: true }), closes);
  assert.deepEqual(only({ folder: "~/Documents" }), closes);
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
