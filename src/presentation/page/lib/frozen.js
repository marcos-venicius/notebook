// A note that changed on another computer (FR-79): it cannot be edited until
// what is in Drive takes its place.

import { EditorState, StateEffect, StateField } from "../vendor/codemirror.js";

/** Says whether the note is frozen. */
export const setFrozen = StateEffect.define();

/** Whether the note is frozen, which its keys and commands take as only to be read. */
export const frozen = StateField.define({
  create: () => false,
  update: (is, { effects }) =>
    effects.reduce((now, effect) => (effect.is(setFrozen) ? effect.value : now), is),
  provide: (field) => EditorState.readOnly.from(field),
});

/**
 * Whether `transaction` is not to be: it changes a frozen note. The text that
 * comes to take its place says, in the same transaction, that it no longer is.
 * @param {import("../vendor/codemirror.js").Transaction} transaction
 */
export const isRefused = ({ startState, docChanged, state }) =>
  docChanged && startState.field(frozen) && state.field(frozen);
