// What the editor's own keys do, each as a function from a state to the change
// it makes, or null when the key means nothing there.

import { toggle, toggleLink } from "./format.js";
import { indentItems, leaveList, leaveQuote, outdentItems } from "./lists.js";

/** The formats, by their shortcut in ../shortcuts.json. They work in a table's cell too. */
export const FORMATS = {
  bold: (state) => toggle(state, "bold"),
  italic: (state) => toggle(state, "italic"),
  underline: (state) => toggle(state, "underline"),
  link: toggleLink,
};

export const KEYS = [
  { key: "Tab", change: indentItems },
  { key: "Shift-Tab", change: outdentItems },
  { key: "Enter", change: (state) => leaveList(state) ?? leaveQuote(state), pass: true },
];
