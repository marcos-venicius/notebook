import assert from "node:assert/strict";
import { test } from "node:test";
import { actionOf, keyOf } from "./shortcuts.js";

/** What pressing `combo` ("Ctrl+Shift+Tab") asks for. */
function press(combo) {
  const parts = combo.split("+");
  return actionOf({
    key: parts.at(-1),
    ctrlKey: parts.includes("Ctrl"),
    shiftKey: parts.includes("Shift"),
    altKey: parts.includes("Alt"),
    metaKey: parts.includes("Meta"),
  });
}

test("the shortcuts of tabs and saving", () => {
  assert.equal(press("Ctrl+n"), "new");
  assert.equal(press("Ctrl+t"), "new");
  assert.equal(press("Ctrl+s"), "save");
  assert.equal(press("Ctrl+w"), "close");
  assert.equal(press("Ctrl+Tab"), "next");
  assert.equal(press("Ctrl+Shift+Tab"), "previous");
});

test("the shortcuts of the manager and of opening a note", () => {
  assert.equal(press("Ctrl+ "), "open");
  assert.equal(press("Ctrl+Shift+E"), "manager");
  assert.equal(press("Ctrl+e"), undefined);
});

test("Caps Lock changes nothing", () => {
  assert.equal(press("Ctrl+S"), "save");
});

test("other keys are not shortcuts", () => {
  for (const combo of [
    "s",
    "Tab",
    "Shift+Tab",
    "Ctrl+b",
    "Ctrl+Shift+S",
    "Ctrl+Alt+s",
    "Ctrl+Meta+s",
    "Ctrl+constructor",
  ]) {
    assert.equal(press(combo), undefined, combo);
  }
});

test("WebKitGTK does not name Tab with Shift", () => {
  const event = { key: "Unidentified", code: "Tab", ctrlKey: true, shiftKey: true };
  assert.equal(actionOf(event), "previous");
  assert.equal(keyOf(event), "Tab");
  assert.equal(keyOf({ key: "Unidentified", code: "" }), "Unidentified");
  assert.equal(keyOf({ key: "q", code: "KeyA" }), "q");
});
