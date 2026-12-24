// Whether a note is in NORMAL (FR-46), kept in its state, since how it looks
// depends on it. Without the keys of Helix it never is.

import { StateEffect, StateField } from "../vendor/codemirror.js";

/** Goes to NORMAL, or leaves it. */
export const setNormal = StateEffect.define();

export const normal = StateField.define({
  create: () => false,
  update: (before, { effects }) =>
    effects.reduce((now, effect) => (effect.is(setNormal) ? effect.value : now), before),
});

export const isNormal = (state) => state.field(normal, false) === true;
