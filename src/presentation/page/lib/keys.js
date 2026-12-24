// What the editor's own keys do, each as a function from a state to the change
// it makes, or null when the key means nothing there.

import { breakCode, eraseCode, indentCode, outdentCode } from "./code.js";
import { toggle, toggleLink } from "./format.js";
import { indentItems, leaveList, leaveQuote, outdentItems } from "./lists.js";

/** The formats, by their shortcut in ../shortcuts.json. They work in a table's cell too. */
export const FORMATS = {
  bold: (state) => toggle(state, "bold"),
  italic: (state) => toggle(state, "italic"),
  underline: (state) => toggle(state, "underline"),
  link: toggleLink,
  code: (state) => toggle(state, "code"),
};

export const KEYS = [
  { key: "Tab", change: (state) => indentCode(state) ?? indentItems(state) },
  { key: "Shift-Tab", change: (state) => outdentCode(state) ?? outdentItems(state) },
  {
    key: "Enter",
    change: (state) => breakCode(state) ?? leaveList(state) ?? leaveQuote(state),
    pass: true,
  },
  { key: "Backspace", change: (state) => eraseCode(state, false), pass: true },
  { key: "Delete", change: (state) => eraseCode(state, true), pass: true },
];
