import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { actionOf, editorKeys, keyOf, keysOf } from "./shortcuts.js";

const shortcuts = JSON.parse(readFileSync(new URL("../shortcuts.json", import.meta.url)));

/** What pressing `key` with `held` ("Ctrl Shift") asks for. */
function press(held, key) {
  return actionOf(shortcuts, {
    key,
    ctrlKey: held.includes("Ctrl"),
    shiftKey: held.includes("Shift"),
    altKey: held.includes("Alt"),
    metaKey: held.includes("Meta"),
  });
}

test("each key press has its action", () => {
  const cases = [
    ["Ctrl", "n", "new"],
    ["Ctrl", "t", "new"],
    ["Ctrl", "s", "save"],
    ["Ctrl", "w", "close"],
    ["Ctrl", "Tab", "next"],
    ["Ctrl Shift", "Tab", "previous"],
    ["Ctrl", " ", "open"],
    ["Ctrl Shift", "E", "manager"],
    ["Alt", "e", "manager_focus"],
    ["Alt", "l", "reveal"],
    ["Ctrl", "f", "find"],
    ["Ctrl", "q", "quit"],
    ["Ctrl", ",", "settings"],
    ["", "F1", "help"],
  ];
  for (const [held, key, action] of cases) {
    assert.equal(press(held, key), action, `${held} ${key}`);
  }
});

test("a sign is the same with Shift, which some keyboards need for it", () => {
  assert.equal(press("Ctrl", "+"), "zoom_in");
  assert.equal(press("Ctrl Shift", "+"), "zoom_in");
  assert.equal(press("Ctrl", "="), "zoom_in");
  assert.equal(press("Ctrl", "-"), "zoom_out");
  assert.equal(press("Ctrl", "0"), "zoom_reset");
});

test("Caps Lock changes nothing", () => {
  assert.equal(press("Ctrl", "S"), "save");
});

test("other keys are not shortcuts", () => {
  const others = [
    ["", "s"],
    ["", "Tab"],
    ["", "+"],
    ["Shift", "Tab"],
    ["Shift", "F1"],
    ["Ctrl", "e"],
    ["Ctrl Shift", " "],
    ["Ctrl Shift", "S"],
    ["Ctrl Alt", "s"],
    ["Ctrl Meta", "s"],
  ];
  for (const [held, key] of others) {
    assert.equal(press(held, key), undefined, `${held} ${key}`);
  }
});

test("the note's own shortcuts are left to it", () => {
  assert.equal(press("Ctrl", "b"), undefined);
  assert.equal(press("Ctrl", "z"), undefined);
});

test("WebKitGTK does not name Tab with Shift", () => {
  const event = { key: "Unidentified", code: "Tab", ctrlKey: true, shiftKey: true };
  assert.equal(actionOf(shortcuts, event), "previous");
  assert.equal(keyOf(event), "Tab");
  assert.equal(keyOf({ key: "Unidentified", code: "" }), "Unidentified");
  assert.equal(keyOf({ key: "q", code: "KeyA" }), "q");
});

test("the keys of an action", () => {
  assert.deepEqual(keysOf(shortcuts, "redo"), ["Ctrl+Shift+Z", "Ctrl+Y"]);
  assert.deepEqual(editorKeys(shortcuts, "redo"), ["Mod-Shift-z", "Mod-y"]);
  assert.deepEqual(editorKeys(shortcuts, "underline"), ["Alt-u"]);
  assert.deepEqual(editorKeys(shortcuts, "task"), ["Mod-Enter"]);
});
