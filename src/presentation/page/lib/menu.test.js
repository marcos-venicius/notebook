import assert from "node:assert/strict";
import { test } from "node:test";
import { menuOf, placed } from "./menu.js";

const t = (key) => key;
const offered = (entry) =>
  menuOf(t, entry).map((group) =>
    group.map(({ label, action, keys }) => `${label} ${action} ${keys}`),
  );

test("on a note", () => {
  assert.deepEqual(offered({ folder: false }), [
    ["manager.open open Enter", "manager.rename rename F2"],
    ["manager.delete delete Delete"],
  ]);
});

test("on a folder", () => {
  assert.deepEqual(offered({ folder: true }), [
    ["manager.new_note_here new_note ", "manager.new_folder_here new_folder "],
    ["manager.rename rename F2"],
    ["manager.delete delete Delete"],
  ]);
});

test("on the empty area", () => {
  assert.deepEqual(offered(null), [
    ["manager.new_note new_note ", "manager.new_folder new_folder "],
  ]);
});

test("a menu stays in the window", () => {
  assert.equal(placed(10, 50, 100), 10);
  assert.equal(placed(50, 50, 100), 50);
  assert.equal(placed(51, 50, 100), 1);
  assert.equal(placed(30, 90, 100), 0);
});
