// What the editor's own keys do, each as a function from a state to the change
// it makes, or null when the key means nothing there.

import { toggle, toggleLink } from "./format.js";
import { indentItems, leaveList, leaveQuote, outdentItems } from "./lists.js";

/** The formats, which work in a table's cell too. */
export const FORMATS = [
  { key: "Mod-b", change: (state) => toggle(state, "bold") },
  { key: "Mod-i", change: (state) => toggle(state, "italic") },
  { key: "Alt-u", change: (state) => toggle(state, "underline") },
  { key: "Mod-k", change: toggleLink },
];

export const KEYS = [
  ...FORMATS,
  { key: "Tab", change: indentItems },
  { key: "Shift-Tab", change: outdentItems },
  { key: "Enter", change: (state) => leaveList(state) ?? leaveQuote(state), pass: true },
];
