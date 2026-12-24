// Finding text in a note (FR-11): every match, which one is current and where
// the next is. The current match is the one the selection holds, so nothing
// else keeps it.

import { StateEffect, StateField } from "../vendor/codemirror.js";
import { folded } from "./search.js";
import { cellPlaces, tables } from "./table.js";

/** The search is now for this text; empty for none. */
export const search = StateEffect.define();

/** The stretches of the note a match must be whole in: each cell, and what is between tables. */
function stretches(state) {
  const all = [];
  let from = 0;
  for (const table of state.field(tables).filter(({ draft }) => !draft)) {
    const cells = cellPlaces(state.sliceDoc(table.from, table.to));
    all.push(
      { from, to: table.from },
      ...cells.map((cell) => ({ from: table.from + cell.from, to: table.from + cell.to })),
    );
    from = table.to;
  }
  return [...all, { from, to: state.doc.length }];
}

function matchesOf(state, query) {
  const wanted = folded(query).letters;
  if (wanted === "") {
    return [];
  }
  return stretches(state).flatMap((stretch) => {
    const { letters, from } = folded(state.sliceDoc(stretch.from, stretch.to));
    const found = [];
    let at = letters.indexOf(wanted);
    while (at >= 0) {
      const end = at + wanted.length;
      found.push({ from: stretch.from + from[at], to: stretch.from + from[end] });
      at = letters.indexOf(wanted, end);
    }
    return found;
  });
}

/** What is looked for in a note, and every place it is in. */
export const finding = StateField.define({
  create: () => ({ query: "", matches: [] }),
  update(before, { state, startState, docChanged, effects }) {
    const query = effects.findLast((effect) => effect.is(search))?.value ?? before.query;
    const same =
      query === before.query && !docChanged && state.field(tables) === startState.field(tables);
    return same ? before : { query, matches: matchesOf(state, query) };
  },
});

/** Which match the selection holds, counted from 0, or -1. */
export function currentMatch(state) {
  const { from, to } = state.selection.main;
  return state.field(finding).matches.findIndex((match) => match.from === from && match.to === to);
}

/** The first match from `pos` on, going round; undefined when there is none. */
export function matchFrom(state, pos) {
  const { matches } = state.field(finding);
  return matches.find(({ from }) => from >= pos) ?? matches[0];
}

/** The match after the selection, or before it, going round; undefined when there is none. */
export function nextMatch(state, forward) {
  const { from, to } = state.selection.main;
  if (forward) {
    return matchFrom(state, to);
  }
  const { matches } = state.field(finding);
  return matches.findLast((match) => match.to <= from) ?? matches.at(-1);
}

/** What opening the search looks for: the text selected, when it is in one line. */
export function selectedText(state) {
  const { from, to } = state.selection.main;
  const text = state.sliceDoc(from, to);
  return text.includes("\n") ? "" : text;
}

/**
 * How many matches there are, and which is the current one.
 * @param {(key: string, values?: object) => string} t
 */
export function countOf(t, state) {
  const { query, matches } = state.field(finding);
  const at = currentMatch(state) + 1;
  const count = matches.length;
  if (query === "") {
    return "";
  }
  if (count === 0) {
    return t("find.none");
  }
  if (at > 0) {
    return t("find.at", { at, count });
  }
  return count === 1 ? t("find.one") : t("find.count", { count });
}
