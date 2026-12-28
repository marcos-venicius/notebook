// What the editor's tests share: notes written with their caret in them.
// Named as a test so that it stays out of the binary; it has none.

import { EditorState } from "../vendor/codemirror.js";
import { noteLanguage } from "./note.js";

/** A state from text where `|` is the caret, or two of them the selection. */
export function note(text, extensions = []) {
  const [before, inside, after] = text.split("|");
  const doc = before + inside + (after ?? "");
  const anchor = before.length;
  const head = after === undefined ? anchor : anchor + inside.length;
  return EditorState.create({
    doc,
    selection: { anchor, head },
    extensions: [EditorState.lineSeparator.of("\n"), noteLanguage, extensions],
  });
}

/** The state back as text, its caret or selection marked with `|`. */
export function shown(state) {
  const { from, to, empty } = state.selection.main;
  const text = state.sliceDoc();
  const middle = empty ? "" : `${text.slice(from, to)}|`;
  return `${text.slice(0, from)}|${middle}${text.slice(to)}`;
}

/** What `change` makes of `text`, or null when it does nothing. */
export function after(text, change, extensions) {
  const state = note(text, extensions);
  const spec = change(state);
  return spec && shown(state.update(spec).state);
}

/**
 * The editor reads a note little by little, each time for so long. Gives what
 * has the time of one of the next readings end after some steps of it.
 * @param {import("node:test").TestContext} t
 * @returns {(steps: number) => void}
 */
export function readingClock(t) {
  let clock = 0;
  let left = 0;
  t.mock.method(Date, "now", () => {
    left -= 1;
    clock += left === 0 ? 1000 : 0;
    return clock;
  });
  return (steps) => {
    // The first look at the clock is where the reading starts.
    left = steps + 1;
  };
}
